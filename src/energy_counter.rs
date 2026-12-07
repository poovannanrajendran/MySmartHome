//! Deterministic continuity tracking for cumulative energy counters.
//!
//! Values are integer milliwatt-hours (mWh). No device-specific scaling or
//! assumptions belong here; callers must convert only from verified units.

/// An exact cumulative energy measurement, in milliwatt-hours.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CounterReading {
    pub observed_at_ms: u64,
    pub energy_mwh: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResetEvidence {
    /// Independent evidence has confirmed that the counter began a new epoch.
    Verified,
    /// A decrease was observed, but reset has not been confirmed.
    Unverified,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Sample {
    Reading {
        observed_at_ms: u64,
        energy_mwh: u64,
    },
    Missing {
        observed_at_ms: u64,
    },
    Invalid {
        observed_at_ms: u64,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Quality {
    Baseline,
    Continuous,
    Duplicate,
    Missing,
    Invalid,
    OutOfOrder,
    UnverifiedDrop,
    RecoveryAfterUnverifiedDrop,
    VerifiedReset,
    Gap,
}

/// Result for one sample. `consumption_mwh` is present only when a nonnegative
/// delta is supported by two readings in the same epoch and within the gap limit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Update {
    pub quality: Quality,
    pub consumption_mwh: Option<u64>,
    pub epoch: u64,
    pub last_valid: Option<CounterReading>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CounterConfig {
    /// Maximum elapsed milliseconds over which a delta may be computed.
    pub max_gap_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EnergyCounter {
    config: CounterConfig,
    last_valid: Option<CounterReading>,
    epoch: u64,
    unverified_drop_pending: bool,
}

impl EnergyCounter {
    pub fn new(config: CounterConfig) -> Self {
        Self {
            config,
            last_valid: None,
            epoch: 0,
            unverified_drop_pending: false,
        }
    }

    pub fn last_valid(&self) -> Option<CounterReading> {
        self.last_valid
    }
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Apply a sample. Missing, invalid, duplicate, out-of-order, and unverified
    /// decreases never replace the last valid baseline.
    pub fn ingest(&mut self, sample: Sample, reset: Option<ResetEvidence>) -> Update {
        let quality;
        let mut consumption_mwh = None;
        match sample {
            Sample::Missing { .. } => quality = Quality::Missing,
            Sample::Invalid { .. } => quality = Quality::Invalid,
            Sample::Reading {
                observed_at_ms,
                energy_mwh,
            } => {
                let current = CounterReading {
                    observed_at_ms,
                    energy_mwh,
                };
                match self.last_valid {
                    None => {
                        self.last_valid = Some(current);
                        quality = Quality::Baseline;
                    }
                    Some(previous) if observed_at_ms < previous.observed_at_ms => {
                        quality = Quality::OutOfOrder;
                    }
                    Some(previous) if observed_at_ms == previous.observed_at_ms => {
                        quality = if energy_mwh == previous.energy_mwh {
                            Quality::Duplicate
                        } else {
                            Quality::OutOfOrder
                        };
                    }
                    Some(_) if reset == Some(ResetEvidence::Verified) => {
                        self.epoch = self.epoch.saturating_add(1);
                        self.last_valid = Some(current);
                        self.unverified_drop_pending = false;
                        quality = Quality::VerifiedReset;
                    }
                    Some(previous) if energy_mwh < previous.energy_mwh => {
                        self.unverified_drop_pending = true;
                        quality = Quality::UnverifiedDrop;
                    }
                    Some(_) if self.unverified_drop_pending => {
                        // The counter has crossed back above the retained baseline;
                        // either reset or rollover remains ambiguous, so do not bridge it.
                        self.last_valid = Some(current);
                        self.unverified_drop_pending = false;
                        quality = Quality::RecoveryAfterUnverifiedDrop;
                    }
                    Some(previous)
                        if observed_at_ms - previous.observed_at_ms > self.config.max_gap_ms =>
                    {
                        // Re-anchor so later short intervals can be measured, without bridging this gap.
                        self.last_valid = Some(current);
                        quality = Quality::Gap;
                    }
                    Some(_) => {
                        let previous = self.last_valid.expect("matched Some above");
                        consumption_mwh = Some(energy_mwh - previous.energy_mwh);
                        self.last_valid = Some(current);
                        quality = Quality::Continuous;
                    }
                }
            }
        }
        Update {
            quality,
            consumption_mwh,
            epoch: self.epoch,
            last_valid: self.last_valid,
        }
    }
}

/// Serializable continuity state for a microsecond-resolution counter.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CounterCheckpoint {
    pub last_time_us: Option<u64>,
    pub last_energy_mwh: Option<u64>,
    pub epoch: u64,
    pub unverified_drop_pending: bool,
}

/// The continuity algorithm uses only differences, so the existing tracker can
/// operate in microseconds when its inputs and gap limit use that same unit.
#[derive(Clone)]
pub struct PreciseEnergyCounter(EnergyCounter);

impl PreciseEnergyCounter {
    pub fn new(max_gap_us: u64) -> Self {
        Self(EnergyCounter::new(CounterConfig {
            max_gap_ms: max_gap_us,
        }))
    }

    pub fn checkpoint(&self) -> CounterCheckpoint {
        CounterCheckpoint {
            last_time_us: self.0.last_valid.map(|r| r.observed_at_ms),
            last_energy_mwh: self.0.last_valid.map(|r| r.energy_mwh),
            epoch: self.0.epoch,
            unverified_drop_pending: self.0.unverified_drop_pending,
        }
    }

    pub fn restore(max_gap_us: u64, state: CounterCheckpoint) -> Option<Self> {
        let last_valid = match (state.last_time_us, state.last_energy_mwh) {
            (Some(observed_at_ms), Some(energy_mwh)) => Some(CounterReading {
                observed_at_ms,
                energy_mwh,
            }),
            (None, None) if !state.unverified_drop_pending && state.epoch == 0 => None,
            _ => return None,
        };
        Some(Self(EnergyCounter {
            config: CounterConfig {
                max_gap_ms: max_gap_us,
            },
            last_valid,
            epoch: state.epoch,
            unverified_drop_pending: state.unverified_drop_pending,
        }))
    }

    pub fn ingest(&mut self, time_us: u64, energy_mwh: Option<u64>, reset: bool) -> Update {
        let sample = match energy_mwh {
            Some(energy_mwh) => Sample::Reading {
                observed_at_ms: time_us,
                energy_mwh,
            },
            None => Sample::Missing {
                observed_at_ms: time_us,
            },
        };
        self.0
            .ingest(sample, reset.then_some(ResetEvidence::Verified))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracker() -> EnergyCounter {
        EnergyCounter::new(CounterConfig { max_gap_ms: 100 })
    }
    fn reading(t: u64, e: u64) -> Sample {
        Sample::Reading {
            observed_at_ms: t,
            energy_mwh: e,
        }
    }

    #[test]
    fn measures_only_nonnegative_continuous_deltas() {
        let mut c = tracker();
        assert_eq!(
            c.ingest(reading(10, 5_000), None).quality,
            Quality::Baseline
        );
        let u = c.ingest(reading(50, 5_125), None);
        assert_eq!(u.quality, Quality::Continuous);
        assert_eq!(u.consumption_mwh, Some(125));
    }

    #[test]
    fn missing_invalid_duplicate_and_out_of_order_preserve_baseline() {
        let mut c = tracker();
        c.ingest(reading(10, 500), None);
        for (sample, expected) in [
            (Sample::Missing { observed_at_ms: 20 }, Quality::Missing),
            (Sample::Invalid { observed_at_ms: 21 }, Quality::Invalid),
            (reading(10, 500), Quality::Duplicate),
            (reading(9, 700), Quality::OutOfOrder),
        ] {
            let u = c.ingest(sample, None);
            assert_eq!(u.quality, expected);
            assert_eq!(u.consumption_mwh, None);
            assert_eq!(
                u.last_valid,
                Some(CounterReading {
                    observed_at_ms: 10,
                    energy_mwh: 500
                })
            );
        }
    }

    #[test]
    fn unverified_drop_is_not_consumption_or_new_baseline() {
        let mut c = tracker();
        c.ingest(reading(10, 500), None);
        let u = c.ingest(reading(20, 1), Some(ResetEvidence::Unverified));
        assert_eq!(u.quality, Quality::UnverifiedDrop);
        assert_eq!(u.consumption_mwh, None);
        assert_eq!(u.last_valid.unwrap().energy_mwh, 500);
    }

    #[test]
    fn verified_reset_starts_new_epoch_without_fabricating_delta() {
        let mut c = tracker();
        c.ingest(reading(10, 500), None);
        let u = c.ingest(reading(20, 1), Some(ResetEvidence::Verified));
        assert_eq!(u.quality, Quality::VerifiedReset);
        assert_eq!(u.epoch, 1);
        assert_eq!(u.consumption_mwh, None);
        assert_eq!(u.last_valid.unwrap().energy_mwh, 1);
        assert_eq!(c.ingest(reading(30, 4), None).consumption_mwh, Some(3));
    }

    #[test]
    fn long_gap_is_explicit_and_reanchors_without_bridging() {
        let mut c = tracker();
        c.ingest(reading(10, 500), None);
        let gap = c.ingest(reading(111, 900), None);
        assert_eq!(gap.quality, Quality::Gap);
        assert_eq!(gap.consumption_mwh, None);
        assert_eq!(c.ingest(reading(150, 950), None).consumption_mwh, Some(50));
    }

    #[test]
    fn verified_reset_evidence_starts_epoch_even_if_value_increased() {
        let mut c = tracker();
        c.ingest(reading(10, 500), None);
        let u = c.ingest(reading(20, 600), Some(ResetEvidence::Verified));
        assert_eq!(u.quality, Quality::VerifiedReset);
        assert_eq!(u.epoch, 1);
        assert_eq!(u.consumption_mwh, None);
        assert_eq!(u.last_valid.unwrap().energy_mwh, 600);
    }

    #[test]
    fn rise_after_unverified_drop_reanchors_without_ambiguous_delta() {
        let mut c = tracker();
        c.ingest(reading(10, 500), None);
        assert_eq!(
            c.ingest(reading(20, 100), None).quality,
            Quality::UnverifiedDrop
        );
        let recovered = c.ingest(reading(30, 550), None);
        assert_eq!(recovered.quality, Quality::RecoveryAfterUnverifiedDrop);
        assert_eq!(recovered.consumption_mwh, None);
        assert_eq!(recovered.last_valid.unwrap().energy_mwh, 550);
    }
}

#[cfg(test)]
mod checkpoint_acceptance {
    use super::*;

    #[test]
    fn malformed_checkpoints_are_rejected() {
        let state = CounterCheckpoint {
            last_time_us: Some(1),
            last_energy_mwh: None,
            epoch: 0,
            unverified_drop_pending: false,
        };
        assert!(PreciseEnergyCounter::restore(1_000, state).is_none());
        let state = CounterCheckpoint {
            last_time_us: None,
            last_energy_mwh: None,
            epoch: 0,
            unverified_drop_pending: true,
        };
        assert!(PreciseEnergyCounter::restore(1_000, state).is_none());
    }

    #[test]
    fn microsecond_checkpoint_preserves_pending_drop_and_epoch() {
        let mut c = PreciseEnergyCounter::new(1_000);
        assert_eq!(
            c.ingest(1_000_001, Some(500), false).quality,
            Quality::Baseline
        );
        assert_eq!(
            c.ingest(1_000_002, Some(100), false).quality,
            Quality::UnverifiedDrop
        );
        let saved = c.checkpoint();
        let mut resumed = PreciseEnergyCounter::restore(1_000, saved).unwrap();
        assert_eq!(
            resumed.ingest(1_000_003, Some(550), false).quality,
            Quality::RecoveryAfterUnverifiedDrop
        );
        assert_eq!(resumed.ingest(1_000_004, Some(1), true).epoch, 1);
        assert_eq!(
            resumed.ingest(1_000_005, Some(5), false).consumption_mwh,
            Some(4)
        );
    }
}
