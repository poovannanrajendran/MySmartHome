//! Socket-only observation repository. All observations here are explicitly supplied.
use std::{env, io, path::Path, time::Duration};

use postgres::{Client, Config, NoTls};

fn error(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}

fn connect() -> io::Result<Client> {
    let socket = env::var("PGHOST").map_err(error)?;
    if !Path::new(&socket).is_absolute() {
        return Err(error("PGHOST must be an absolute Unix socket directory"));
    }
    let user = env::var("PGUSER").map_err(error)?;
    let db = env::var("PGDATABASE").map_err(error)?;
    let port = env::var("PGPORT")
        .unwrap_or_else(|_| "5432".into())
        .parse::<u16>()
        .map_err(error)?;
    Config::new()
        .host(&socket)
        .port(port)
        .user(&user)
        .dbname(&db)
        .connect_timeout(Duration::from_secs(5))
        .connect(NoTls)
        .map_err(error)
}

pub fn ingest(
    device: &str,
    source: &str,
    id: &str,
    observed: &str,
    state: &str,
    power: Option<i32>,
) -> io::Result<String> {
    if !valid_timestamp(observed) {
        return Err(error(
            "timestamp must be UTC RFC3339 with seconds and optional six-digit fractional seconds",
        ));
    }
    let mut client = connect()?;
    let mut tx = client.transaction().map_err(error)?;
    let inserted = tx.execute("INSERT INTO mysmarthome.observations (device_id, source, observation_id, observed_at, state, power_w) VALUES ($1::text::uuid, $2, $3, $4::text::timestamptz, $5, $6) ON CONFLICT (device_id, source, observation_id) DO NOTHING", &[&device, &source, &id, &observed, &state, &power]).map_err(error)?;
    if inserted == 0 {
        let row = tx.query_one("SELECT observed_at = $4::text::timestamptz AND state = $5 AND power_w IS NOT DISTINCT FROM $6 FROM mysmarthome.observations WHERE device_id = $1::text::uuid AND source = $2 AND observation_id = $3", &[&device, &source, &id, &observed, &state, &power]).map_err(error)?;
        if !row.get::<_, bool>(0) {
            return Err(error("conflicting observation identity"));
        }
    }
    tx.commit().map_err(error)?;
    Ok(if inserted == 1 {
        "inserted\n"
    } else {
        "duplicate\n"
    }
    .into())
}

pub fn list(device: &str, source: &str) -> io::Result<String> {
    let mut client = connect()?;
    let rows = client.query("SELECT observation_id, to_char(observed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'), state, power_w FROM mysmarthome.observations WHERE device_id = $1::text::uuid AND source = $2 ORDER BY observed_at, observation_id COLLATE \"C\"", &[&device, &source]).map_err(error)?;
    let mut output = String::new();
    for row in rows {
        let id: String = row.get(0);
        let time: String = row.get(1);
        let state: String = row.get(2);
        let power: Option<i32> = row.get(3);
        output.push_str(&format!(
            "{id}|{time}|{state}|{}\n",
            power.map_or_else(|| "missing".into(), |p| p.to_string())
        ));
    }
    Ok(output)
}

fn valid_timestamp(value: &str) -> bool {
    let b = value.as_bytes();
    if b.len() != 20 && b.len() != 27 {
        return false;
    }
    for (i, c) in b.iter().enumerate() {
        let expected = match i {
            4 | 7 => Some(b'-'),
            10 => Some(b'T'),
            13 | 16 => Some(b':'),
            19 if b.len() == 27 => Some(b'.'),
            19 | 26 => Some(b'Z'),
            _ => None,
        };
        if let Some(expected) = expected {
            if *c != expected {
                return false;
            }
        } else if !c.is_ascii_digit() {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::valid_timestamp;
    #[test]
    fn timestamp_requires_explicit_utc_and_stable_precision() {
        assert!(valid_timestamp("2026-01-01T00:00:00Z"));
        assert!(valid_timestamp("2026-01-01T00:00:00.123456Z"));
        for invalid in [
            "now",
            "2026-01-01 00:00:00",
            "2026-01-01T00:00:00",
            "2026-01-01T00:00:00+00:00",
            "2026-01-01T00:00:00.1Z",
        ] {
            assert!(!valid_timestamp(invalid));
        }
    }
}
