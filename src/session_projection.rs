//! Pure charging-session projection and presentation.
use crate::energy_counter::{PreciseEnergyCounter, Quality};
use std::io;

fn error(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}

pub(crate) struct ProjectionStep<'a> {
    pub counter: &'a mut PreciseEnergyCounter,
    pub current: &'a mut Option<ProjectedSession>,
    pub result: &'a mut Vec<ProjectedSession>,
    pub truncated: &'a mut bool,
    pub max_gap_s: u64,
    pub limit: usize,
    pub bounded: bool,
}
pub(crate) struct Observation<'a> {
    pub id: String,
    pub time: String,
    pub micros: i64,
    pub state: &'a str,
    pub power: Option<i32>,
    pub counter_mwh: Option<i64>,
    pub reset: bool,
}
impl ProjectionStep<'_> {
    pub fn apply(&mut self, observation: Observation<'_>) -> io::Result<bool> {
        let Observation {
            id,
            time,
            micros,
            state,
            power,
            counter_mwh,
            reset,
        } = observation;
        // Map signed PostgreSQL microseconds into an order-preserving unsigned range.
        let time_us = (micros as u64) ^ (1_u64 << 63);
        let counter_update = self
            .counter
            .ingest(time_us, counter_mwh.map(|v| v as u64), reset);
        match state {
            "charging" => {
                if self.current.is_none() {
                    if self.result.len() == self.limit {
                        if self.bounded {
                            return Err(io::Error::new(
                                io::ErrorKind::InvalidData,
                                "projection limit",
                            ));
                        }
                        *self.truncated = true;
                        return Ok(false);
                    }
                    *self.current = Some(ProjectedSession::new(id, time));
                }
                let session = self.current.as_mut().expect("session was created");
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
                        && delta <= (self.max_gap_s * 1_000_000) as i64
                        && previous_power.is_some()
                        && power.is_some()
                    {
                        session.active_us += delta as u128;
                        session.watt_us +=
                            delta as u128 * previous_power.unwrap_or_default() as u128;
                    } else {
                        session.partial = true;
                        if delta > (self.max_gap_s * 1_000_000) as i64 {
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
                if let Some(session) = self.current.as_mut() {
                    if session.previous.take().is_some() {
                        session.partial = true;
                    }
                    session.measured_previous = false;
                    session.measured_partial = true;
                    session.state = "waiting";
                }
            }
            "completed" => {
                if let Some(mut session) = self.current.take() {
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
                    // Completion bounds the stop, but does not establish when power stopped.
                    if session.previous.is_some() {
                        session.partial = true;
                    }
                    session.state = "completed";
                    session.completion = Some(time);
                    self.result.push(session);
                }
            }
            "offline" => {
                if let Some(mut session) = self.current.take() {
                    session.state = "interrupted";
                    session.partial = true;
                    session.offline = Some(time);
                    self.result.push(session);
                }
            }
            _ => return Err(error("unknown observation state")),
        }
        Ok(true)
    }
}

#[derive(serde::Serialize)]
pub struct SessionOutput {
    pub(crate) id: String,
    pub(crate) start: String,
    pub(crate) state: String,
    pub(crate) estimated_wh: Option<String>,
    pub(crate) measured_wh: Option<String>,
    pub(crate) measured_coverage: String,
    pub(crate) covered_seconds: String,
    pub(crate) completeness: String,
    pub(crate) missing_power: bool,
    pub(crate) gap_exceeded: bool,
    pub(crate) offline_observed_at: Option<String>,
    pub(crate) completion_observed_at: Option<String>,
    pub(crate) end: Option<String>,
}

#[derive(Clone)]
pub(crate) struct ProjectedSession {
    pub(crate) id: String,
    pub(crate) start: String,
    pub(crate) state: &'static str,
    pub(crate) previous: Option<(i64, Option<i32>)>,
    pub(crate) active_us: u128,
    pub(crate) watt_us: u128,
    pub(crate) partial: bool,
    pub(crate) missing_power: bool,
    pub(crate) gap_exceeded: bool,
    pub(crate) offline: Option<String>,
    pub(crate) completion: Option<String>,
    pub(crate) measured_mwh: u128,
    pub(crate) measured_seen: bool,
    pub(crate) measured_partial: bool,
    pub(crate) measured_previous: bool,
}
impl ProjectedSession {
    pub(crate) fn new(id: String, start: String) -> Self {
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
            completion: None,
            measured_mwh: 0,
            measured_seen: false,
            measured_partial: false,
            measured_previous: false,
        }
    }
    pub(crate) fn output(&self) -> SessionOutput {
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
            completion_observed_at: self.completion.clone(),
            end: None,
        }
    }
    pub(crate) fn render(&self) -> String {
        let result = self.output();
        format!(
            "{}|{}|{}|estimated_wh={}|measured_wh={}|covered_seconds={}|completeness={}|missing_power={}|gap_exceeded={}|offline_observed_at={}|end=unknown{}{}\n",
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
            result
                .completion_observed_at
                .as_ref()
                .map(|t| format!("|completion_observed_at={t}"))
                .unwrap_or_default(),
            if result.measured_wh.is_some() {
                format!("|measured_coverage={}", result.measured_coverage)
            } else {
                String::new()
            }
        )
    }
}

// Percent-encode UTF-8 bytes outside the unreserved URI set to keep lines unambiguous.
pub(crate) fn encode_id(id: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completion_closes_session_with_counter_and_observed_bound() {
        let mut counter = PreciseEnergyCounter::new(900_000_000);
        let mut current = None;
        let mut result = Vec::new();
        let mut truncated = false;
        let mut projection = ProjectionStep {
            counter: &mut counter,
            current: &mut current,
            result: &mut result,
            truncated: &mut truncated,
            max_gap_s: 900,
            limit: 1000,
            bounded: true,
        };
        for (id, micros, state, power, counter_mwh) in [
            ("a", 0, "charging", Some(3600), Some(1000)),
            ("b", 60_000_000, "charging", Some(3600), Some(61000)),
            ("c", 120_000_000, "completed", Some(0), Some(121000)),
        ] {
            projection
                .apply(Observation {
                    id: id.into(),
                    time: id.into(),
                    micros,
                    state,
                    power,
                    counter_mwh,
                    reset: false,
                })
                .unwrap();
        }
        assert!(current.is_none());
        let output = result[0].output();
        assert_eq!(output.state, "completed");
        assert_eq!(output.estimated_wh.as_deref(), Some("60.000000"));
        assert_eq!(output.measured_wh.as_deref(), Some("120.000000"));
        assert_eq!(output.completion_observed_at.as_deref(), Some("c"));
        assert_eq!(output.end, None);
    }

    #[test]
    fn charging_waiting_and_offline_preserve_session_semantics() {
        let mut counter = PreciseEnergyCounter::new(900_000_000);
        let mut current = None;
        let mut result = Vec::new();
        let mut truncated = false;
        let mut projection = ProjectionStep {
            counter: &mut counter,
            current: &mut current,
            result: &mut result,
            truncated: &mut truncated,
            max_gap_s: 900,
            limit: 1000,
            bounded: true,
        };
        for (id, micros, state, power) in [
            ("a", 0, "waiting", None),
            ("b", 1_000_000, "charging", Some(2400)),
            ("c", 61_000_000, "charging", Some(1440)),
            ("d", 62_000_000, "waiting", None),
            ("e", 63_000_000, "offline", None),
        ] {
            assert!(
                projection
                    .apply(Observation {
                        id: id.into(),
                        time: id.into(),
                        micros,
                        state,
                        power,
                        counter_mwh: None,
                        reset: false
                    })
                    .unwrap()
            );
        }
        assert!(current.is_none());
        assert_eq!(result.len(), 1);
        let output = result[0].output();
        assert_eq!(output.state, "interrupted");
        assert_eq!(output.estimated_wh.as_deref(), Some("40.000000"));
        assert_eq!(output.measured_wh, None);
        assert_eq!(output.completeness, "partial");
        assert_eq!(output.offline_observed_at.as_deref(), Some("e"));
    }
}
