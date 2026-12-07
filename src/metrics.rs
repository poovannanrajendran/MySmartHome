//! Explicitly declared, independent generic device metrics.
use crate::storage::{connect, valid_timestamp};
use serde::Serialize;
use std::io;

fn err(message: &str) -> io::Error {
    io::Error::other(message)
}
fn db_error(_: postgres::Error) -> io::Error {
    err("generic metric database operation failed")
}
fn text_ok(s: &str, max: usize) -> bool {
    !s.is_empty() && s.len() <= max && !s.chars().any(char::is_control)
}

/// Decimal input is limited to 18 integer and six fractional digits, without exponent.
pub fn valid_decimal(s: &str) -> bool {
    let s = s.strip_prefix('-').unwrap_or(s);
    let mut parts = s.split('.');
    let whole = parts.next().unwrap_or("");
    let fraction = parts.next();
    !whole.is_empty()
        && whole.len() <= 18
        && whole.bytes().all(|b| b.is_ascii_digit())
        && fraction
            .is_none_or(|f| !f.is_empty() && f.len() <= 6 && f.bytes().all(|b| b.is_ascii_digit()))
        && parts.next().is_none()
}
/// Quality describes the value, while its source separately identifies provenance.
pub fn valid_quality(s: &str) -> bool {
    matches!(s, "measured" | "estimated" | "missing")
}

pub fn register_device(
    device: &str,
    source: &str,
    external_id: &str,
    name: &str,
    device_type: &str,
    adapter: &str,
) -> io::Result<String> {
    if !text_ok(device, 36)
        || !text_ok(source, 128)
        || !text_ok(external_id, 256)
        || !text_ok(name, 256)
        || !matches!(device_type, "plug" | "sensor" | "ev_charger")
        || !text_ok(adapter, 128)
    {
        return Err(err("invalid device"));
    }
    let mut client = connect()?;
    let mut tx = client.transaction().map_err(db_error)?;
    let count = tx.execute("INSERT INTO mysmarthome.devices VALUES ($1::text::uuid,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING", &[&device,&source,&external_id,&name,&device_type,&adapter]).map_err(db_error)?;
    if count == 0 {
        let same = tx.query_opt("SELECT source=$2 AND external_id=$3 AND name=$4 AND device_type=$5 AND adapter=$6 FROM mysmarthome.devices WHERE device_id=$1::text::uuid", &[&device,&source,&external_id,&name,&device_type,&adapter]).map_err(db_error)?.is_some_and(|row| row.get::<_,bool>(0));
        if !same {
            return Err(err("conflicting device identity"));
        }
    }
    tx.commit().map_err(db_error)?;
    Ok(if count == 1 {
        "inserted\n"
    } else {
        "duplicate\n"
    }
    .into())
}

pub fn declare_metric(device: &str, key: &str, unit: &str, kind: &str) -> io::Result<String> {
    if !text_ok(device, 36)
        || !text_ok(key, 128)
        || !text_ok(unit, 64)
        || !matches!(kind, "gauge" | "counter")
    {
        return Err(err("invalid metric declaration"));
    }
    let mut client = connect()?;
    let mut tx = client.transaction().map_err(db_error)?;
    let count = tx.execute("INSERT INTO mysmarthome.device_metrics VALUES ($1::text::uuid,$2,$3,$4) ON CONFLICT DO NOTHING", &[&device,&key,&unit,&kind]).map_err(db_error)?;
    if count == 0 {
        let same = tx.query_opt("SELECT unit=$3 AND kind=$4 FROM mysmarthome.device_metrics WHERE device_id=$1::text::uuid AND metric_key=$2", &[&device,&key,&unit,&kind]).map_err(db_error)?.is_some_and(|row| row.get::<_,bool>(0));
        if !same {
            return Err(err("conflicting metric declaration"));
        }
    }
    tx.commit().map_err(db_error)?;
    Ok(if count == 1 {
        "inserted\n"
    } else {
        "duplicate\n"
    }
    .into())
}

#[allow(clippy::too_many_arguments)]
pub fn ingest(
    device: &str,
    source: &str,
    id: &str,
    key: &str,
    observed: &str,
    value: Option<&str>,
    quality: &str,
    epoch: Option<&str>,
) -> io::Result<String> {
    if !text_ok(device, 36)
        || !text_ok(source, 128)
        || !text_ok(id, 128)
        || !text_ok(key, 128)
        || !valid_timestamp(observed)
        || !valid_quality(quality)
        || value.is_some_and(|v| !valid_decimal(v))
        || (quality == "missing") != value.is_none()
        || epoch.is_some_and(|v| !text_ok(v, 128))
    {
        return Err(err("invalid metric reading"));
    }
    let mut client = connect()?;
    let mut tx = client.transaction().map_err(db_error)?;
    let count = tx.execute("INSERT INTO mysmarthome.metric_readings (device_id,source,reading_id,metric_key,kind,observed_at,value,quality,counter_epoch) SELECT $1::text::uuid,$2,$3,$4,kind,$5::text::timestamptz,$6::text::numeric,$7,$8 FROM mysmarthome.device_metrics WHERE device_id=$1::text::uuid AND metric_key=$4 ON CONFLICT DO NOTHING", &[&device,&source,&id,&key,&observed,&value,&quality,&epoch]).map_err(db_error)?;
    if count == 0 {
        let same = tx.query_opt("SELECT metric_key=$4 AND observed_at=$5::text::timestamptz AND value IS NOT DISTINCT FROM $6::text::numeric AND quality=$7 AND counter_epoch IS NOT DISTINCT FROM $8 FROM mysmarthome.metric_readings WHERE device_id=$1::text::uuid AND source=$2 AND reading_id=$3 AND metric_key=$4", &[&device,&source,&id,&key,&observed,&value,&quality,&epoch]).map_err(db_error)?.is_some_and(|row| row.get::<_,bool>(0));
        if !same {
            return Err(err("unknown metric or conflicting reading identity"));
        }
    }
    tx.commit().map_err(db_error)?;
    Ok(if count == 1 {
        "inserted\n"
    } else {
        "duplicate\n"
    }
    .into())
}

#[derive(Serialize)]
struct Reading {
    id: String,
    observed_at: String,
    value: Option<String>,
    quality: String,
    counter_epoch: Option<String>,
    unit: String,
    kind: String,
    source: String,
}
/// Return at most 1000 readings in stable chronological order.
pub fn history(device: &str, source: &str, key: &str, limit: usize) -> io::Result<String> {
    if !text_ok(device, 36)
        || !text_ok(source, 128)
        || !text_ok(key, 128)
        || !(1..=1000).contains(&limit)
    {
        return Err(err("invalid metric history request"));
    }
    let mut client = connect()?;
    if client.query_opt("SELECT 1 FROM mysmarthome.device_metrics m JOIN mysmarthome.devices d ON d.device_id=m.device_id WHERE m.device_id=$1::text::uuid AND d.source=$2 AND m.metric_key=$3", &[&device, &source, &key]).map_err(db_error)?.is_none() {
        return Err(err("unknown device, source or metric"));
    }
    let rows = client.query("SELECT r.reading_id,to_char(r.observed_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'),r.value::text,r.quality,r.counter_epoch,m.unit,m.kind,r.source FROM mysmarthome.metric_readings r JOIN mysmarthome.device_metrics m ON (r.device_id=m.device_id AND r.metric_key=m.metric_key) WHERE r.device_id=$1::text::uuid AND r.source=$2 AND r.metric_key=$3 ORDER BY r.observed_at,r.reading_id COLLATE \"C\" LIMIT $4", &[&device,&source,&key,&(limit as i64)]).map_err(db_error)?;
    let values: Vec<Reading> = rows
        .into_iter()
        .map(|r| Reading {
            id: r.get(0),
            observed_at: r.get(1),
            value: r.get(2),
            quality: r.get(3),
            counter_epoch: r.get(4),
            unit: r.get(5),
            kind: r.get(6),
            source: r.get(7),
        })
        .collect();
    serde_json::to_string(&values)
        .map(|s| format!("{s}\n"))
        .map_err(|_| err("metric serialization failed"))
}
