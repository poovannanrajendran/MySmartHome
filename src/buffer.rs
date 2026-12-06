//! Durable, private local queue for explicitly supplied observations.
use crate::storage;
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::Path,
};
const HEADER: &str = "mysmarthome observations v1\n";
const MAX_BYTES: usize = 1_048_576;
const MAX_ITEMS: usize = 1000;
fn err(message: &str) -> io::Error {
    io::Error::other(message)
}

fn check_file(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && meta.mode() & 0o777 == 0o600 => Ok(true),
        Ok(_) => Err(err("buffer file must be private and regular")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

struct Queue {
    _lock: File,
    items: Vec<String>,
}
impl Queue {
    fn open(dir: &Path) -> io::Result<Self> {
        if !dir.exists() {
            match DirBuilder::new().mode(0o700).create(dir) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
            File::open(
                dir.parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or(Path::new(".")),
            )?
            .sync_all()?;
        }
        let meta = fs::symlink_metadata(dir)?;
        if !meta.is_dir() || meta.mode() & 0o777 != 0o700 {
            return Err(err("buffer directory must be private"));
        }
        let lock_path = dir.join("buffer.lock");
        check_file(&lock_path)?;
        let lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(&lock_path)?;
        lock.lock()?;
        let path = dir.join("observations.v1");
        let exists = check_file(&path)?;
        let items = if exists {
            let file = File::open(&path)?;

            let mut data = String::new();
            file.take(MAX_BYTES as u64 + 1).read_to_string(&mut data)?;
            if data.len() > MAX_BYTES || !data.starts_with(HEADER) || !data.ends_with('\n') {
                return Err(err("invalid observation buffer"));
            }
            let items: Vec<String> = data[HEADER.len()..].lines().map(str::to_owned).collect();
            if items.len() > MAX_ITEMS {
                return Err(err("invalid observation buffer"));
            }
            for item in &items {
                parse(item)?;
            }
            items
        } else {
            Vec::new()
        };
        Ok(Self { _lock: lock, items })
    }
    fn commit(&self, dir: &Path) -> io::Result<()> {
        let mut data = HEADER.to_owned();
        for item in &self.items {
            data.push_str(item);
            data.push('\n');
        }
        if self.items.len() > MAX_ITEMS || data.len() > MAX_BYTES {
            return Err(err("observation buffer full"));
        }
        // One scratch file under the lock; a crash leaves at most one recoverable scratch file.
        let scratch = dir.join(".observations.tmp");
        match fs::remove_file(&scratch) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&scratch)?;
        file.write_all(data.as_bytes())?;
        file.sync_all()?;
        fs::rename(&scratch, dir.join("observations.v1"))?;
        File::open(dir)?.sync_all()
    }
}
fn hex(s: &str) -> String {
    s.as_bytes().iter().map(|b| format!("{b:02x}")).collect()
}
fn unhex(s: &str) -> io::Result<String> {
    if !s.len().is_multiple_of(2)
        || !s
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(err("invalid observation buffer"));
    }
    let bytes = (0..s.len())
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&s[i..i + 2], 16).map_err(|_| err("invalid observation buffer"))
        })
        .collect::<io::Result<Vec<_>>>()?;
    String::from_utf8(bytes).map_err(|_| err("invalid observation buffer"))
}
fn parse(line: &str) -> io::Result<(String, String, String, String, String, Option<i32>)> {
    let fields = line.split('|').map(unhex).collect::<io::Result<Vec<_>>>()?;
    if fields.len() != 6 {
        return Err(err("invalid observation buffer"));
    }
    let power = if fields[5] == "missing" {
        None
    } else {
        Some(
            fields[5]
                .parse::<i32>()
                .map_err(|_| err("invalid observation buffer"))?,
        )
    };
    validate(
        &fields[0], &fields[1], &fields[2], &fields[3], &fields[4], power,
    )?;
    Ok((
        fields[0].clone(),
        fields[1].clone(),
        fields[2].clone(),
        fields[3].clone(),
        fields[4].clone(),
        power,
    ))
}
fn validate(
    device: &str,
    source: &str,
    id: &str,
    time: &str,
    state: &str,
    power: Option<i32>,
) -> io::Result<()> {
    let uuid = device.as_bytes();
    let valid_uuid = uuid.len() == 36
        && uuid.iter().enumerate().all(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                *b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        });
    if !valid_uuid
        || !matches!(source, "simulator" | "tuya_local")
        || id.is_empty()
        || id.chars().count() > 128
        || id.contains('\0')
        || !storage::valid_timestamp(time)
        || !matches!(state, "waiting" | "charging" | "offline")
        || power.is_some_and(|p| p < 0)
        || (state == "offline" && power.is_some())
    {
        return Err(err("invalid observation"));
    }
    Ok(())
}
pub fn enqueue(
    dir: &Path,
    device: &str,
    source: &str,
    id: &str,
    time: &str,
    state: &str,
    power: Option<i32>,
) -> io::Result<String> {
    validate(device, source, id, time, state, power)?;
    let mut queue = Queue::open(dir)?;
    let power = power.map_or_else(|| "missing".to_owned(), |p| p.to_string());
    let device = device.to_ascii_lowercase();
    let time = if time.len() == 20 {
        format!("{}.000000Z", &time[..19])
    } else {
        time.to_owned()
    };
    queue.items.push(
        [&device, source, id, &time, state, &power]
            .iter()
            .map(|s| hex(s))
            .collect::<Vec<_>>()
            .join("|"),
    );
    queue.commit(dir)?;
    Ok("buffered\n".into())
}
pub fn replay(dir: &Path) -> io::Result<String> {
    let mut count = 0;
    while count < MAX_ITEMS {
        if !replay_one(dir)? {
            break;
        }
        count += 1;
    }
    Ok(format!("replayed={count}\n"))
}

/// Commit one FIFO item without holding the queue lock during network I/O.
pub fn replay_one(dir: &Path) -> io::Result<bool> {
    // Serialise consumers separately, so a slow database never blocks producers.
    drop(Queue::open(dir)?);
    let consumer_path = dir.join("consumer.lock");
    check_file(&consumer_path)?;
    let consumer = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(consumer_path)?;
    consumer.lock()?;
    let item = {
        let queue = Queue::open(dir)?;
        queue.items.first().cloned()
    };
    let Some(item) = item else { return Ok(false) };
    let (device, source, id, time, state, power) = parse(&item)?;
    storage::ingest(&device, &source, &id, &time, &state, power).map_err(|e| {
        if e.to_string() == "conflicting observation identity" {
            err("observation replay conflict; pending items retained")
        } else {
            err("observation replay failed; pending items retained")
        }
    })?;
    let mut queue = Queue::open(dir)?;
    if queue.items.first() == Some(&item) {
        queue.items.remove(0);
        queue.commit(dir)?;
    }
    Ok(true)
}

/// Return the number of pending records without exposing their contents.
pub fn pending_count(dir: &Path) -> io::Result<usize> {
    Ok(Queue::open(dir)?.items.len())
}
