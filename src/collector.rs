//! Headless adapter for already-normalised observations; no device access.
use crate::buffer;
use std::{
    io::{self, BufRead, Read, Write},
    path::Path,
    sync::mpsc,
    thread,
    time::Duration,
};

const MAX_LINE: u64 = 4096;

/// Read bounded TSV records, acknowledging only after durable enqueue.
pub fn collect(dir: &Path, input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    thread::scope(|scope| {
        let (tx, rx) = mpsc::channel();
        let worker = scope.spawn(move || {
            let mut delay = 100_u64;
            let mut attempt = 0_u64;
            let mut status = "idle";
            loop {
                if rx.try_recv().is_ok() {
                    break;
                }
                let failed = match buffer::replay_one(dir) {
                    Ok(true) => {
                        delay = 100;
                        status = "delivered";
                        continue;
                    }
                    Ok(false) => {
                        delay = 100;
                        false
                    }
                    Err(e) => {
                        status = if e.to_string().contains("conflict") {
                            "conflict"
                        } else {
                            "retrying"
                        };
                        true
                    }
                };
                // Per-process jitter is bounded along with the delay.
                attempt = attempt.wrapping_add(1);
                let jitter =
                    (attempt.wrapping_mul(37) + u64::from(std::process::id())) % (delay / 4 + 1);
                match rx.recv_timeout(Duration::from_millis((delay + jitter).min(2000))) {
                    Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) if failed => delay = (delay * 2).min(2000),
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
            }
            status
        });
        let result = read_records(dir, input, &mut output);
        let _ = tx.send(());
        let status = worker.join().map_err(|_| {
            io::Error::other("collector retry worker failed; pending items retained")
        })?;
        result?;
        writeln!(
            output,
            "pending={} retry_status={status}",
            buffer::pending_count(dir)?
        )?;
        output.flush()
    })
}

fn read_records(dir: &Path, mut input: impl BufRead, output: &mut impl Write) -> io::Result<()> {
    loop {
        let mut bytes = Vec::new();
        let n = (&mut input)
            .take(MAX_LINE + 1)
            .read_until(b'\n', &mut bytes)?;
        if n == 0 {
            return Ok(());
        }
        if bytes.len() as u64 > MAX_LINE || bytes.last() != Some(&b'\n') {
            return Err(io::Error::other("invalid collector record"));
        }
        bytes.pop();
        let line = std::str::from_utf8(&bytes)
            .map_err(|_| io::Error::other("invalid collector record"))?;
        let fields: Vec<_> = line.split('\t').collect();
        if fields.len() != 6 && fields.len() != 8 {
            return Err(io::Error::other("invalid collector record"));
        }
        let power = if fields[5] == "missing" {
            None
        } else {
            Some(
                fields[5]
                    .parse::<i32>()
                    .map_err(|_| io::Error::other("invalid collector record"))?,
            )
        };
        let counter = if fields.len() == 8 && fields[6] != "missing" {
            Some(
                fields[6]
                    .parse::<i64>()
                    .map_err(|_| io::Error::other("invalid collector record"))?,
            )
        } else {
            None
        };
        let reset = if fields.len() == 8 {
            fields[7]
                .parse::<bool>()
                .map_err(|_| io::Error::other("invalid collector record"))?
        } else {
            false
        };
        buffer::enqueue(
            dir,
            crate::buffer::Observation {
                device: fields[0].to_owned(),
                source: fields[1].to_owned(),
                id: fields[2].to_owned(),
                time: fields[3].to_owned(),
                state: fields[4].to_owned(),
                power,
                counter: crate::storage::CounterReading {
                    counter_mwh: counter,
                    reset_verified: reset,
                },
            },
        )?;
        output.write_all(b"buffered\n")?;
        output.flush()?;
    }
}
