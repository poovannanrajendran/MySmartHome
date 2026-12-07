//! Socket-only observation repository. All observations here are explicitly supplied.
use std::{env, io, path::Path, time::Duration};

use crate::energy_counter::{CounterCheckpoint, PreciseEnergyCounter, Quality};
use postgres::{Client, Config, GenericClient, NoTls};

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

/// Check that the configured PostgreSQL dependency accepts a query.
pub fn ready() -> io::Result<()> {
    let mut client = connect()?;
    client
        .batch_execute("SET statement_timeout = '5s'; SET lock_timeout = '5s'")
        .map_err(error)?;
    client
        .query(
            "SELECT device_id FROM mysmarthome.observations LIMIT 0",
            &[],
        )
        .map_err(error)?;
    Ok(())
}

pub fn ingest(
    device: &str,
    source: &str,
    id: &str,
    observed: &str,
    state: &str,
    power: Option<i32>,
    counter: CounterReading,
) -> io::Result<String> {
    let CounterReading {
        counter_mwh,
        reset_verified,
    } = counter;
    if counter_mwh.is_some_and(|value| value < 0) || (reset_verified && counter_mwh.is_none()) {
        return Err(error("invalid counter observation"));
    }
    if !valid_timestamp(observed) {
        return Err(error(
            "timestamp must be UTC RFC3339 with seconds and optional six-digit fractional seconds",
        ));
    }
    let mut client = connect()?;
    let mut tx = client.transaction().map_err(error)?;
    tx.batch_execute("SET LOCAL statement_timeout = '5s'; SET LOCAL lock_timeout = '5s'")
        .map_err(error)?;
    let inserted = tx.execute("INSERT INTO mysmarthome.observations (device_id, source, observation_id, observed_at, state, power_w, counter_mwh, reset_verified) VALUES ($1::text::uuid, $2, $3, $4::text::timestamptz, $5, $6, $7, $8) ON CONFLICT (device_id, source, observation_id) DO NOTHING", &[&device, &source, &id, &observed, &state, &power, &counter_mwh, &reset_verified]).map_err(error)?;
    if inserted == 0 {
        let row = tx.query_one("SELECT observed_at = $4::text::timestamptz AND state = $5 AND power_w IS NOT DISTINCT FROM $6 AND counter_mwh IS NOT DISTINCT FROM $7 AND reset_verified = $8 FROM mysmarthome.observations WHERE device_id = $1::text::uuid AND source = $2 AND observation_id = $3", &[&device, &source, &id, &observed, &state, &power, &counter_mwh, &reset_verified]).map_err(error)?;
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CounterReading {
    pub counter_mwh: Option<i64>,
    pub reset_verified: bool,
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

/// Return one bounded observation-history page after an optional (time, id) cursor.
pub fn history_page(
    device: &str,
    source: &str,
    limit: usize,
    cursor: Option<(&str, &str)>,
) -> io::Result<HistoryPage> {
    history_page_filtered(device, source, limit, cursor, None, None)
}

pub fn history_page_filtered(
    device: &str,
    source: &str,
    limit: usize,
    cursor: Option<(&str, &str)>,
    from: Option<&str>,
    to: Option<&str>,
) -> io::Result<HistoryPage> {
    if !(1..=1000).contains(&limit) {
        return Err(error("history limit must be 1..=1000"));
    }
    let cursor_id = if let Some((time, id)) = cursor {
        if !valid_timestamp(time) || id.is_empty() || id.len() > 1536 {
            return Err(error("invalid history cursor"));
        }
        let decoded = decode_id(id).ok_or_else(|| error("invalid history cursor"))?;
        if decoded.is_empty() || decoded.chars().count() > 128 || decoded.contains('\0') {
            return Err(error("invalid history cursor"));
        }
        Some(decoded)
    } else {
        None
    };
    let cursor_time = cursor.map(|(time, _)| time);
    let page_size = i64::try_from(limit + 1).map_err(error)?;
    let mut client = connect()?;
    let mut tx = client.transaction().map_err(error)?;
    tx.batch_execute("SET LOCAL statement_timeout = '5s'; SET LOCAL lock_timeout = '5s'")
        .map_err(error)?;
    let rows = if from.is_none() && to.is_none() {
        match cursor_time {
        Some(time) => tx.query(
            "SELECT observation_id, to_char(observed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'), state, power_w FROM mysmarthome.observations WHERE device_id = $1::text::uuid AND source = $2 AND (observed_at, observation_id COLLATE \"C\") > ($4::text::timestamptz, $5::text COLLATE \"C\") ORDER BY observed_at, observation_id COLLATE \"C\" LIMIT $3",
            &[&device, &source, &page_size, &time, &cursor_id],
        ),
        None => tx.query(
            "SELECT observation_id, to_char(observed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'), state, power_w FROM mysmarthome.observations WHERE device_id = $1::text::uuid AND source = $2 ORDER BY observed_at, observation_id COLLATE \"C\" LIMIT $3",
            &[&device, &source, &page_size],
        ),
    }
        .map_err(error)?
    } else {
        tx.query(
        "SELECT observation_id, to_char(observed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'), state, power_w FROM mysmarthome.observations WHERE device_id = $1::text::uuid AND source = $2 AND ($4::text IS NULL OR (observed_at, observation_id COLLATE \"C\") > ($4::text::timestamptz, $5::text COLLATE \"C\")) AND ($6::text IS NULL OR observed_at >= $6::text::timestamptz) AND ($7::text IS NULL OR observed_at < $7::text::timestamptz) ORDER BY observed_at, observation_id COLLATE \"C\" LIMIT $3",
        &[&device, &source, &page_size, &cursor_time, &cursor_id, &from, &to],
        ).map_err(error)?
    };
    tx.commit().map_err(error)?;
    let has_more = rows.len() > limit;
    let observations: Vec<HistoryObservation> = rows
        .iter()
        .take(limit)
        .map(|row| HistoryObservation {
            id: row.get(0),
            observed_at: row.get(1),
            state: row.get(2),
            power_w: row.get(3),
        })
        .collect();
    let next_cursor = if has_more {
        observations.last().map(|o| HistoryCursor {
            time: o.observed_at.clone(),
            id: encode_id(&o.id),
        })
    } else {
        None
    };
    Ok(HistoryPage {
        observations,
        next_cursor,
    })
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct HistoryObservation {
    pub id: String,
    pub observed_at: String,
    pub state: String,
    pub power_w: Option<i32>,
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct HistoryCursor {
    pub time: String,
    pub id: String,
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct HistoryPage {
    pub observations: Vec<HistoryObservation>,
    pub next_cursor: Option<HistoryCursor>,
}

pub fn validate_cursor(time: &str, id: &str) -> bool {
    valid_timestamp(time)
        && !id.is_empty()
        && id.len() <= 1536
        && decode_id(id)
            .is_some_and(|v| !v.is_empty() && v.chars().count() <= 128 && !v.contains('\0'))
}

pub fn history(
    device: &str,
    source: &str,
    limit: usize,
    cursor: Option<(&str, &str)>,
) -> io::Result<String> {
    let page = history_page(device, source, limit, cursor)?;
    let mut output = String::new();
    for o in page.observations {
        output.push_str(&format!(
            "{}|{}|{}|{}\n",
            encode_id(&o.id),
            o.observed_at,
            o.state,
            o.power_w
                .map_or_else(|| "missing".into(), |p| p.to_string())
        ));
    }
    match page.next_cursor {
        Some(c) => output.push_str(&format!("next_cursor={}|{}\n", c.time, c.id)),
        None => output.push_str("next_cursor=none\n"),
    }
    Ok(output)
}

pub(crate) fn valid_timestamp(value: &str) -> bool {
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
    let part = |start, end| value[start..end].parse::<u32>().unwrap_or(0);
    let (year, month, day, hour, minute, second) = (
        part(0, 4),
        part(5, 7),
        part(8, 10),
        part(11, 13),
        part(14, 16),
        part(17, 19),
    );
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    year > 0 && day > 0 && day <= days && hour < 24 && minute < 60 && second < 60
}

/// Reconstruct bounded session output from the ordered durable observation stream.
pub fn sessions(device: &str, source: &str, limit: usize, max_gap_s: u64) -> io::Result<String> {
    let (sessions, truncated) = project_sessions(device, source, limit, max_gap_s, false)?;
    let mut output = String::new();
    for session in sessions {
        output.push_str(&session.render());
    }
    output.push_str(&format!("sessions_truncated={truncated}\n"));
    Ok(output)
}

pub fn api_sessions(device: &str, source: &str) -> io::Result<Vec<SessionOutput>> {
    let (sessions, _) = project_sessions(device, source, 1000, 900, true)?;
    Ok(sessions.iter().map(ProjectedSession::output).collect())
}

fn project_sessions(
    device: &str,
    source: &str,
    limit: usize,
    max_gap_s: u64,
    bounded: bool,
) -> io::Result<(Vec<ProjectedSession>, bool)> {
    if !(1..=1000).contains(&limit) || max_gap_s == 0 || max_gap_s > i64::MAX as u64 / 1_000_000 {
        return Err(error(
            "limit must be 1..=1000 and max gap must be a positive representable number of seconds",
        ));
    }
    let mut client = connect()?;
    if bounded {
        client
            .batch_execute("SET statement_timeout = '5s'; SET lock_timeout = '5s'")
            .map_err(error)?;
    }
    project_with(&mut client, device, source, limit, max_gap_s, bounded)
}

fn project_with(
    client: &mut impl GenericClient,
    device: &str,
    source: &str,
    limit: usize,
    max_gap_s: u64,
    bounded: bool,
) -> io::Result<(Vec<ProjectedSession>, bool)> {
    project_from(
        client,
        device,
        source,
        limit,
        max_gap_s,
        bounded,
        (None, None, false, None),
    )
    .map(|projection| (projection.sessions, projection.truncated))
}

struct ProjectionBatch {
    sessions: Vec<ProjectedSession>,
    truncated: bool,
    current: Option<ProjectedSession>,
    scanned: usize,
    last: Option<(String, String)>,
    omitted: Option<(String, String)>,
    counter: CounterCheckpoint,
}

type ProjectionCheckpoint<'a> = (
    Option<(&'a str, &'a str)>,
    Option<ProjectedSession>,
    bool,
    Option<CounterCheckpoint>,
);

fn project_from(
    client: &mut impl GenericClient,
    device: &str,
    source: &str,
    limit: usize,
    max_gap_s: u64,
    bounded: bool,
    checkpoint: ProjectionCheckpoint<'_>,
) -> io::Result<ProjectionBatch> {
    use postgres::fallible_iterator::FallibleIterator;
    let (after, initial, partial, counter_state) = checkpoint;
    let gap_us = max_gap_s
        .checked_mul(1_000_000)
        .ok_or_else(|| error("counter gap overflow"))?;
    let mut counter = match counter_state {
        Some(state) => PreciseEnergyCounter::restore(gap_us, state)
            .ok_or_else(|| error("invalid counter checkpoint"))?,
        None => PreciseEnergyCounter::new(gap_us),
    };
    let sql = if after.is_some() {
        "SELECT observation_id, to_char(observed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'), (extract(epoch FROM observed_at) * 1000000)::bigint, state, power_w, counter_mwh, reset_verified FROM mysmarthome.observations WHERE device_id = $1::text::uuid AND source = $2 AND (observed_at, observation_id COLLATE \"C\") > ($3::text::timestamptz, $4::text COLLATE \"C\") ORDER BY observed_at, observation_id COLLATE \"C\" LIMIT 10001"
    } else if bounded {
        "SELECT observation_id, to_char(observed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'), (extract(epoch FROM observed_at) * 1000000)::bigint, state, power_w, counter_mwh, reset_verified FROM mysmarthome.observations WHERE device_id = $1::text::uuid AND source = $2 ORDER BY observed_at, observation_id COLLATE \"C\" LIMIT 10001"
    } else {
        "SELECT observation_id, to_char(observed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'), (extract(epoch FROM observed_at) * 1000000)::bigint, state, power_w, counter_mwh, reset_verified FROM mysmarthome.observations WHERE device_id = $1::text::uuid AND source = $2 ORDER BY observed_at, observation_id COLLATE \"C\""
    };
    let stmt = client.prepare(sql).map_err(error)?;
    let mut rows = if let Some((time, id)) = after {
        client.query_raw(&stmt, &[&device, &source, &time, &id])
    } else {
        client.query_raw(&stmt, &[&device, &source])
    }
    .map_err(error)?;
    let mut scanned = 0;
    let mut result = Vec::new();
    let mut current = initial;
    let mut truncated = false;
    let mut last = None;
    let mut omitted = None;
    while let Some(row) = rows.next().map_err(error)? {
        let id: String = row.get(0);
        let time: String = row.get(1);
        let state: String = row.get(3);
        if partial
            && (scanned == 10000
                || (state == "charging" && current.is_none() && result.len() == limit))
        {
            omitted = Some((time, id));
            break;
        }
        scanned += 1;
        if bounded && scanned > 10000 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "projection limit",
            ));
        }
        last = Some((time.clone(), id.clone()));
        let micros: i64 = row.get(2);
        let power: Option<i32> = row.get(4);
        let counter_mwh: Option<i64> = row.get(5);
        let reset: bool = row.get(6);
        // Map signed PostgreSQL microseconds into an order-preserving unsigned range.
        let time_us = (micros as u64) ^ (1_u64 << 63);
        let counter_update = counter.ingest(time_us, counter_mwh.map(|v| v as u64), reset);
        match state.as_str() {
            "charging" => {
                if current.is_none() {
                    if result.len() == limit {
                        if bounded {
                            return Err(io::Error::new(
                                io::ErrorKind::InvalidData,
                                "projection limit",
                            ));
                        }
                        truncated = true;
                        break;
                    }
                    current = Some(ProjectedSession::new(id, time));
                }
                let session = current.as_mut().expect("session was created");
                if session.measured_previous {
                    if let Some(delta) = counter_update.consumption_mwh {
                        session.measured_mwh = session
                            .measured_mwh
                            .checked_add(u128::from(delta))
                            .ok_or_else(|| error("measured energy overflow"))?;
                        session.measured_seen = true;
                    } else {
                        session.measured_partial = true;
                    }
                } else if session.previous.is_some() {
                    session.measured_partial = true;
                }
                session.measured_previous = counter_mwh.is_some()
                    && matches!(
                        counter_update.quality,
                        Quality::Baseline
                            | Quality::Continuous
                            | Quality::Gap
                            | Quality::VerifiedReset
                            | Quality::RecoveryAfterUnverifiedDrop
                    );
                if let Some((previous_time, previous_power)) = session.previous.take() {
                    let delta = micros
                        .checked_sub(previous_time)
                        .ok_or_else(|| error("observation time overflow"))?;
                    if delta >= 0
                        && delta <= (max_gap_s * 1_000_000) as i64
                        && previous_power.is_some()
                        && power.is_some()
                    {
                        session.active_us += delta as u128;
                        session.watt_us +=
                            delta as u128 * previous_power.unwrap_or_default() as u128;
                    } else {
                        session.partial = true;
                        if delta > (max_gap_s * 1_000_000) as i64 {
                            session.gap_exceeded = true;
                        }
                        if previous_power.is_none() || power.is_none() {
                            session.missing_power = true;
                        }
                    }
                }
                if power.is_none() {
                    session.partial = true;
                    session.missing_power = true;
                }
                session.previous = Some((micros, power));
                session.state = "charging";
            }
            "waiting" => {
                if let Some(session) = current.as_mut() {
                    if session.previous.take().is_some() {
                        session.partial = true;
                    }
                    session.measured_previous = false;
                    session.measured_partial = true;
                    session.state = "waiting";
                }
            }
            "offline" => {
                if let Some(mut session) = current.take() {
                    session.state = "interrupted";
                    session.partial = true;
                    session.offline = Some(time);
                    result.push(session);
                }
            }
            _ => return Err(error("unknown observation state")),
        }
    }
    if let Some(session) = current.as_ref() {
        result.push(session.clone());
    }
    Ok(ProjectionBatch {
        sessions: result,
        truncated,
        current,
        scanned,
        last,
        omitted,
        counter: counter.checkpoint(),
    })
}

#[derive(serde::Serialize)]
pub struct SessionOutput {
    id: String,
    start: String,
    state: String,
    estimated_wh: Option<String>,
    measured_wh: Option<String>,
    measured_coverage: String,
    covered_seconds: String,
    completeness: String,
    missing_power: bool,
    gap_exceeded: bool,
    offline_observed_at: Option<String>,
    end: Option<String>,
}

#[derive(Clone)]
struct ProjectedSession {
    id: String,
    start: String,
    state: &'static str,
    previous: Option<(i64, Option<i32>)>,
    active_us: u128,
    watt_us: u128,
    partial: bool,
    missing_power: bool,
    gap_exceeded: bool,
    offline: Option<String>,
    measured_mwh: u128,
    measured_seen: bool,
    measured_partial: bool,
    measured_previous: bool,
}
impl ProjectedSession {
    fn new(id: String, start: String) -> Self {
        Self {
            id,
            start,
            state: "charging",
            previous: None,
            active_us: 0,
            watt_us: 0,
            partial: false,
            missing_power: false,
            gap_exceeded: false,
            offline: None,
            measured_mwh: 0,
            measured_seen: false,
            measured_partial: false,
            measured_previous: false,
        }
    }
    fn output(&self) -> SessionOutput {
        let micro_wh = self.watt_us / 3600;
        SessionOutput {
            id: self.id.clone(),
            start: self.start.clone(),
            state: self.state.into(),
            estimated_wh: (self.active_us > 0)
                .then(|| format!("{}.{:06}", micro_wh / 1_000_000, micro_wh % 1_000_000)),
            measured_wh: self.measured_seen.then(|| {
                format!(
                    "{}.{:03}000",
                    self.measured_mwh / 1000,
                    self.measured_mwh % 1000
                )
            }),
            measured_coverage: if !self.measured_seen {
                "unknown"
            } else if self.measured_partial {
                "partial"
            } else {
                "complete"
            }
            .into(),
            covered_seconds: format!(
                "{}.{:06}",
                self.active_us / 1_000_000,
                self.active_us % 1_000_000
            ),
            completeness: if self.partial { "partial" } else { "complete" }.into(),
            missing_power: self.missing_power,
            gap_exceeded: self.gap_exceeded,
            offline_observed_at: self.offline.clone(),
            end: None,
        }
    }
    fn render(&self) -> String {
        let result = self.output();
        format!(
            "{}|{}|{}|estimated_wh={}|measured_wh={}|covered_seconds={}|completeness={}|missing_power={}|gap_exceeded={}|offline_observed_at={}|end=unknown{}\n",
            encode_id(&result.id),
            result.start,
            result.state,
            result.estimated_wh.as_deref().unwrap_or("unknown"),
            result.measured_wh.as_deref().unwrap_or("unknown"),
            result.covered_seconds,
            result.completeness,
            result.missing_power,
            result.gap_exceeded,
            result.offline_observed_at.as_deref().unwrap_or("unknown"),
            if result.measured_wh.is_some() {
                format!("|measured_coverage={}", result.measured_coverage)
            } else {
                String::new()
            }
        )
    }
}

// Percent-encode UTF-8 bytes outside the unreserved URI set to keep lines unambiguous.
fn encode_id(id: &str) -> String {
    let mut result = String::new();
    for byte in id.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            result.push(char::from(byte));
        } else {
            use std::fmt::Write;
            write!(result, "%{byte:02X}").expect("writing to a string cannot fail");
        }
    }
    result
}

fn decode_id(id: &str) -> Option<String> {
    let bytes = id.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = std::str::from_utf8(bytes.get(index + 1..index + 3)?).ok()?;
            decoded.push(u8::from_str_radix(hex, 16).ok()?);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).ok()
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

/// Atomically rebuild a bounded scope from a single database snapshot.
pub fn refresh_sessions(device: &str, source: &str) -> io::Result<String> {
    if !matches!(source, "simulator" | "tuya_local") {
        return Err(error("invalid source"));
    }
    let mut client = connect()?;
    client
        .batch_execute("SET statement_timeout = '5s'; SET lock_timeout = '5s'")
        .map_err(error)?;
    // Acquire before the repeatable-read snapshot, so a queued refresh sees its predecessor.
    client
        .query_one(
            "SELECT pg_advisory_lock(hashtextextended(($1::text::uuid)::text || ':' || $2, 0))",
            &[&device, &source],
        )
        .map_err(error)?;
    let mut tx = client
        .build_transaction()
        .isolation_level(postgres::IsolationLevel::RepeatableRead)
        .start()
        .map_err(error)?;
    let dirty = tx.query_opt("SELECT revision, to_char(earliest_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'), earliest_id, change_count FROM mysmarthome.session_dirty WHERE device_id=$1::text::uuid AND source=$2", &[&device,&source]).map_err(error)?;
    let built: bool = tx.query_one("SELECT EXISTS(SELECT 1 FROM mysmarthome.session_refresh WHERE device_id=$1::text::uuid AND source=$2)", &[&device,&source]).map_err(error)?.get(0);
    if dirty.is_none() && built {
        tx.commit().map_err(error)?;
        return Ok("unchanged\n".into());
    }
    let revision = dirty.as_ref().map(|r| r.get::<_, i64>(0));
    let earliest_time = dirty.as_ref().map(|r| r.get::<_, String>(1));
    let earliest_id = dirty.as_ref().map(|r| r.get::<_, String>(2));
    // A versioned state belongs to exactly the committed cursor and generation.
    // Legacy checkpoints deliberately fall back to bounded replay.
    let resume = if let (Some(time), Some(id)) = (&earliest_time, &earliest_id) {
        tx.query_opt("SELECT to_char(c.last_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'),c.last_id,c.active_id,to_char(c.active_start AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'),c.active_state,c.previous_us,c.previous_power,c.active_us::text,c.watt_us::text,c.partial,c.missing_power,c.gap_exceeded,c.counter_checkpoint,c.measured_mwh::text,c.measured_seen,c.measured_partial,c.measured_previous FROM mysmarthome.session_checkpoint c JOIN mysmarthome.session_refresh r USING(device_id,source) WHERE c.device_id=$1::text::uuid AND c.source=$2 AND c.state_version=1 AND c.counter_checkpoint IS NOT NULL AND c.state_generation=r.generation AND (c.last_at,c.last_id COLLATE \"C\") < ($3::text::timestamptz,$4::text COLLATE \"C\")", &[&device,&source,time,id]).map_err(error)?
    } else {
        None
    };
    let initial = if let Some(row) = resume.as_ref() {
        let id: Option<String> = row.get(2);
        if let Some(id) = id {
            let state: String = row.try_get(4).map_err(error)?;
            let state = match state.as_str() {
                "charging" => "charging",
                "waiting" => "waiting",
                _ => return Err(error("invalid checkpoint state")),
            };
            let previous_us: Option<i64> = row.get(5);
            Some(ProjectedSession {
                id,
                start: row.try_get(3).map_err(error)?,
                state,
                previous: previous_us.map(|us| (us, row.get(6))),
                active_us: row
                    .try_get::<_, String>(7)
                    .map_err(error)?
                    .parse()
                    .map_err(error)?,
                watt_us: row
                    .try_get::<_, String>(8)
                    .map_err(error)?
                    .parse()
                    .map_err(error)?,
                partial: row.try_get(9).map_err(error)?,
                missing_power: row.try_get(10).map_err(error)?,
                gap_exceeded: row.try_get(11).map_err(error)?,
                offline: None,
                measured_mwh: row
                    .try_get::<_, String>(13)
                    .map_err(error)?
                    .parse()
                    .map_err(error)?,
                measured_seen: row.try_get(14).map_err(error)?,
                measured_partial: row.try_get(15).map_err(error)?,
                measured_previous: row.try_get(16).map_err(error)?,
            })
        } else {
            None
        }
    } else {
        None
    };
    let counter_state: Option<CounterCheckpoint> = resume
        .as_ref()
        .map(|row| {
            serde_json::from_str::<CounterCheckpoint>(&row.get::<_, String>(12)).map_err(error)
        })
        .transpose()?;
    let has_counter: bool = resume.is_none() && tx.query_one("SELECT EXISTS(SELECT 1 FROM mysmarthome.observations WHERE device_id=$1::text::uuid AND source=$2 AND counter_mwh IS NOT NULL)", &[&device, &source]).map_err(error)?.get(0);
    let active_anchor = initial.as_ref().map(|s| (s.start.clone(), s.id.clone()));
    // Only trust boundaries strictly before the earliest new input and no later
    // than the prior checkpoint. Rebuild the open suffix from that boundary.
    let boundary = if resume.is_some() {
        resume
            .as_ref()
            .map(|r| (r.get::<_, String>(0), r.get::<_, String>(1)))
    } else if !has_counter && let (Some(time), Some(id)) = (&earliest_time, &earliest_id) {
        tx.query_opt("SELECT to_char(o.observed_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'),o.observation_id FROM mysmarthome.observations o JOIN mysmarthome.session_checkpoint c USING(device_id,source) WHERE o.device_id=$1::text::uuid AND o.source=$2 AND o.state='offline' AND (o.observed_at,o.observation_id COLLATE \"C\") <= (c.last_at,c.last_id COLLATE \"C\") AND (o.observed_at,o.observation_id COLLATE \"C\") < ($3::text::timestamptz,$4::text COLLATE \"C\") ORDER BY o.observed_at DESC,o.observation_id COLLATE \"C\" DESC LIMIT 1", &[&device,&source,time,id]).map_err(error)?.map(|r| (r.get::<_, String>(0),r.get::<_, String>(1)))
    } else {
        None
    };
    let after = boundary
        .as_ref()
        .map(|(time, id)| (time.as_str(), id.as_str()));
    let ProjectionBatch {
        sessions,
        current,
        scanned,
        last,
        omitted,
        counter,
        ..
    } = project_from(
        &mut tx,
        device,
        source,
        1000,
        900,
        true,
        (after, initial, resume.is_some(), counter_state),
    )?;
    let checkpoint_count = tx.query_opt("SELECT r.observation_count FROM mysmarthome.session_refresh r JOIN mysmarthome.session_checkpoint c USING(device_id,source) WHERE r.device_id=$1::text::uuid AND r.source=$2", &[&device,&source]).map_err(error)?;
    let count: i64 = if let (Some(previous), Some(change)) = (checkpoint_count, dirty.as_ref()) {
        previous
            .get::<_, i64>(0)
            .checked_add(if resume.is_some() {
                i64::try_from(scanned).map_err(error)?
            } else {
                change.get::<_, i64>(3)
            })
            .ok_or_else(|| error("observation count overflow"))?
    } else {
        tx.query_one("SELECT count(*) FROM mysmarthome.observations WHERE device_id=$1::text::uuid AND source=$2", &[&device,&source]).map_err(error)?.get(0)
    };
    tx.execute("INSERT INTO mysmarthome.session_refresh(device_id,source,generation,observation_count) VALUES ($1::text::uuid,$2,1,$3) ON CONFLICT(device_id,source) DO UPDATE SET generation=mysmarthome.session_refresh.generation+1, observation_count=EXCLUDED.observation_count, refreshed_at=clock_timestamp()", &[&device,&source,&count]).map_err(error)?;
    if let Some((time, id)) = &boundary {
        tx.execute("DELETE FROM mysmarthome.session_projection WHERE device_id=$1::text::uuid AND source=$2 AND (start_at,id COLLATE \"C\") > ($3::text::timestamptz,$4::text COLLATE \"C\")", &[&device,&source,time,id]).map_err(error)?;
    } else {
        tx.execute("DELETE FROM mysmarthome.session_projection WHERE device_id=$1::text::uuid AND source=$2", &[&device,&source]).map_err(error)?;
    }
    if let Some((time, id)) = active_anchor {
        tx.execute("DELETE FROM mysmarthome.session_projection WHERE device_id=$1::text::uuid AND source=$2 AND start_at=$3::text::timestamptz AND id=$4", &[&device,&source,&time,&id]).map_err(error)?;
    }
    for session in sessions {
        let s = session.output();
        tx.execute("INSERT INTO mysmarthome.session_projection(device_id,source,id,start_at,state,estimated_wh,covered_seconds,completeness,missing_power,gap_exceeded,offline_at,measured_wh,measured_coverage) VALUES($1::text::uuid,$2,$3,$4::text::timestamptz,$5,$6::text::numeric,$7::text::numeric,$8,$9,$10,$11::text::timestamptz,$12::text::numeric,$13)", &[&device,&source,&s.id,&s.start,&s.state,&s.estimated_wh,&s.covered_seconds,&s.completeness,&s.missing_power,&s.gap_exceeded,&s.offline_observed_at,&s.measured_wh,&s.measured_coverage]).map_err(error)?;
    }
    if let Some((time, id)) = last {
        tx.execute("INSERT INTO mysmarthome.session_checkpoint(device_id,source,last_at,last_id) VALUES ($1::text::uuid,$2,$3::text::timestamptz,$4) ON CONFLICT(device_id,source) DO UPDATE SET last_at=EXCLUDED.last_at,last_id=EXCLUDED.last_id", &[&device,&source,&time,&id]).map_err(error)?;
    }
    let counter_json = serde_json::to_string(&counter).map_err(error)?;
    if let Some(s) = current {
        let previous_us = s.previous.map(|p| p.0);
        let previous_power = s.previous.and_then(|p| p.1);
        let active_us = s.active_us.to_string();
        let watt_us = s.watt_us.to_string();
        let measured_mwh = s.measured_mwh.to_string();
        tx.execute("UPDATE mysmarthome.session_checkpoint SET state_version=1,state_generation=(SELECT generation FROM mysmarthome.session_refresh WHERE device_id=$1::text::uuid AND source=$2),active_id=$3,active_start=$4::text::timestamptz,active_state=$5,previous_us=$6,previous_power=$7,active_us=$8::text::numeric,watt_us=$9::text::numeric,partial=$10,missing_power=$11,gap_exceeded=$12,counter_checkpoint=$13,measured_mwh=$14::text::numeric,measured_seen=$15,measured_partial=$16,measured_previous=$17 WHERE device_id=$1::text::uuid AND source=$2", &[&device,&source,&s.id,&s.start,&s.state,&previous_us,&previous_power,&active_us,&watt_us,&s.partial,&s.missing_power,&s.gap_exceeded,&counter_json,&measured_mwh,&s.measured_seen,&s.measured_partial,&s.measured_previous]).map_err(error)?;
    } else {
        tx.execute("UPDATE mysmarthome.session_checkpoint SET state_version=1,state_generation=(SELECT generation FROM mysmarthome.session_refresh WHERE device_id=$1::text::uuid AND source=$2),active_id=NULL,active_start=NULL,active_state=NULL,previous_us=NULL,previous_power=NULL,active_us=NULL,watt_us=NULL,partial=NULL,missing_power=NULL,gap_exceeded=NULL,counter_checkpoint=$3,measured_mwh=NULL,measured_seen=NULL,measured_partial=NULL,measured_previous=NULL WHERE device_id=$1::text::uuid AND source=$2", &[&device,&source,&counter_json]).map_err(error)?;
    }
    let partial = omitted.is_some();
    if let Some(revision) = revision {
        if let Some((time, id)) = omitted {
            let consumed = i64::try_from(scanned).map_err(error)?;
            let changed = tx.execute("UPDATE mysmarthome.session_dirty SET earliest_at=$4::text::timestamptz, earliest_id=$5, change_count=change_count-$6, revision=nextval('mysmarthome.session_dirty_revision'), queued_at=clock_timestamp(), retry_at=clock_timestamp(), blocked=false WHERE device_id=$1::text::uuid AND source=$2 AND revision=$3 AND change_count>$6", &[&device,&source,&revision,&time,&id,&consumed]).map_err(error)?;
            if changed != 1 {
                return Err(error("pending work changed"));
            }
        } else {
            tx.execute("DELETE FROM mysmarthome.session_dirty WHERE device_id=$1::text::uuid AND source=$2 AND revision=$3", &[&device,&source,&revision]).map_err(error)?;
        }
    }
    tx.commit().map_err(error)?;
    Ok(if partial { "partial\n" } else { "refreshed\n" }.into())
}

/// Process at most one scope; permanent bounded failures remain visible and
/// do not prevent the worker from servicing other scopes.
pub fn projection_work_once() -> io::Result<String> {
    let mut client = connect()?;
    let row = client.query_opt("SELECT device_id::text,source,revision FROM mysmarthome.session_dirty WHERE NOT blocked AND retry_at <= clock_timestamp() ORDER BY queued_at,device_id,source LIMIT 1", &[]).map_err(error)?;
    let Some(row) = row else {
        return Ok("idle\n".into());
    };
    let device: String = row.get(0);
    let source: String = row.get(1);
    let revision: i64 = row.get(2);
    match refresh_sessions(&device, &source) {
        Ok(_) => Ok("processed\n".into()),
        Err(e) if e.kind() == io::ErrorKind::InvalidData => {
            client.execute("UPDATE mysmarthome.session_dirty SET blocked=true WHERE device_id=$1::text::uuid AND source=$2 AND revision=$3", &[&device,&source,&revision]).map_err(error)?;
            Ok("blocked\n".into())
        }
        Err(e) => {
            // A transient failure is deferred without blocking other scopes.
            let _ = client.execute("UPDATE mysmarthome.session_dirty SET retry_at=clock_timestamp() + interval '5 seconds' WHERE device_id=$1::text::uuid AND source=$2 AND revision=$3", &[&device,&source,&revision]);
            Err(e)
        }
    }
}

pub fn projection_worker() -> io::Result<String> {
    let mut status = "starting";
    let mut delay = 1_u64;
    loop {
        let result = projection_work_once();
        let next = match &result {
            Ok(value) if value == "blocked\n" => "blocked",
            Ok(_) => "healthy",
            Err(_) => "retrying",
        };
        if next != status {
            eprintln!("projection worker: {next}");
            status = next;
        }
        if result.is_err() {
            std::thread::sleep(Duration::from_secs(delay));
            delay = (delay * 2).min(30);
        } else {
            delay = 1;
            if !matches!(result.as_deref(), Ok("processed\n")) {
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    }
}

#[derive(serde::Serialize)]
pub struct SessionCursor {
    pub time: String,
    pub id: String,
    pub generation: i64,
}
#[derive(serde::Serialize)]
pub struct SessionPage {
    pub sessions: Vec<SessionOutput>,
    pub next_cursor: Option<SessionCursor>,
    pub refreshed_at: String,
    pub stale: bool,
}

pub fn session_page(
    device: &str,
    source: &str,
    limit: usize,
    cursor: Option<(&str, &str, i64)>,
) -> io::Result<SessionPage> {
    let mut client = connect()?;
    let mut tx = client
        .build_transaction()
        .isolation_level(postgres::IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .map_err(error)?;
    tx.batch_execute("SET LOCAL statement_timeout='5s'; SET LOCAL lock_timeout='5s'")
        .map_err(error)?;
    let meta=tx.query_opt("SELECT generation, observation_count, to_char(refreshed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') FROM mysmarthome.session_refresh WHERE device_id=$1::text::uuid AND source=$2", &[&device,&source]).map_err(error)?.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound,"projection unbuilt"))?;
    let generation: i64 = meta.get(0);
    let _count: i64 = meta.get(1);
    if cursor.is_some_and(|c| c.2 != generation) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "projection changed",
        ));
    }
    let stale:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM mysmarthome.session_dirty WHERE device_id=$1::text::uuid AND source=$2)", &[&device,&source]).map_err(error)?.get(0);
    let time = cursor.map(|c| c.0);
    let id = cursor.and_then(|c| decode_id(c.1));
    let size = (limit + 1) as i64;
    let rows=tx.query("SELECT id,to_char(start_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'),state,estimated_wh::text,covered_seconds::text,completeness,missing_power,gap_exceeded,measured_wh::text,measured_coverage,to_char(offline_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') FROM mysmarthome.session_projection WHERE device_id=$1::text::uuid AND source=$2 AND ($3::text IS NULL OR (start_at,id COLLATE \"C\") > ($3::text::timestamptz,$4::text COLLATE \"C\")) ORDER BY start_at,id COLLATE \"C\" LIMIT $5", &[&device,&source,&time,&id,&size]).map_err(error)?;
    let more = rows.len() > limit;
    let sessions: Vec<_> = rows
        .iter()
        .take(limit)
        .map(|r| SessionOutput {
            id: r.get(0),
            start: r.get(1),
            state: r.get(2),
            estimated_wh: r.get(3),
            measured_wh: r
                .get::<_, Option<String>>(8)
                .map(|value| format!("{value}000")),
            measured_coverage: r.get(9),
            covered_seconds: r.get(4),
            completeness: r.get(5),
            missing_power: r.get(6),
            gap_exceeded: r.get(7),
            offline_observed_at: r.get(10),
            end: None,
        })
        .collect();
    let next_cursor = if more {
        sessions.last().map(|s| SessionCursor {
            time: s.start.clone(),
            id: encode_id(&s.id),
            generation,
        })
    } else {
        None
    };
    let refreshed_at = meta.get(2);
    tx.commit().map_err(error)?;
    Ok(SessionPage {
        sessions,
        next_cursor,
        refreshed_at,
        stale,
    })
}
