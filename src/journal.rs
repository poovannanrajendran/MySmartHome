use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::simulator::{STEP_COUNT, readings, report};

const HEADER: &str = "mysmarthome simulator v1\n";

/// Report the committed simulator journal and reconstruct its session.
pub fn show(directory: &Path) -> io::Result<String> {
    read_steps(directory).map(report)
}

/// Commit up to the requested number of scenario steps.
pub fn advance(directory: &Path, count: usize) -> io::Result<String> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)?;
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(directory.join("writer.lock"))?;
    lock.lock()?;

    let previous = read_steps(directory)?;
    let next = previous.saturating_add(count).min(STEP_COUNT);
    if next != previous {
        commit(directory, next)?;
    }
    Ok(report(next))
}

fn read_steps(directory: &Path) -> io::Result<usize> {
    let file = match File::open(directory.join("events.v1")) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error),
    };
    let max_length = HEADER.len() + readings(STEP_COUNT).len();
    let mut saved = Vec::new();
    file.take(max_length as u64 + 1).read_to_end(&mut saved)?;
    (1..=STEP_COUNT)
        .find(|steps| saved == format!("{HEADER}{}", readings(*steps)).as_bytes())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid simulator journal"))
}

fn commit(directory: &Path, steps: usize) -> io::Result<()> {
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?;
    let temporary = directory.join(format!(
        ".events-{}-{}",
        std::process::id(),
        time.as_nanos()
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)?;
    let result = (|| {
        write!(file, "{HEADER}{}", readings(steps))?;
        file.sync_all()?;
        fs::rename(&temporary, directory.join("events.v1"))?;
        File::open(directory)?.sync_all()
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}
