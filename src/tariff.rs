//! Exact interval pricing for configured, hypothetical or user-supplied tariffs.
//! Inputs are UTC Unix seconds; local bands are half-open minutes in Europe/London.
//! Standing charge is deliberately outside this energy-only calculation.
use chrono::{DateTime, Timelike};
use chrono_tz::Europe::London;

/// A half-open daily local-time band. One million micro-pence is one penny.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Band {
    pub start_minute: u16,
    pub end_minute: u16,
    pub micro_pence_per_kwh: u64,
}

/// A schedule takes effect at this UTC Unix second, inclusive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateVersion {
    pub effective_utc: i64,
    pub bands: Vec<Band>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TariffError {
    InvalidSchedule,
    MissingRate,
    InvalidInterval,
    IntervalTooLong,
    OutOfRange,
    Overflow,
}

/// Exact micro-pence: numerator divided by 3,600,000. Round only for display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cost {
    pub micro_pence_numerator: u128,
}
impl Cost {
    pub const DENOMINATOR: u128 = 3_600_000;

    /// Nearest penny, with ties rounded up. Does not mutate the exact cost.
    pub fn rounded_pence(&self) -> Result<u128, TariffError> {
        const PENNY: u128 = Cost::DENOMINATOR * 1_000_000;
        let q = self.micro_pence_numerator / PENNY;
        let r = self.micro_pence_numerator % PENNY;
        q.checked_add(u128::from(r >= PENNY / 2))
            .ok_or(TariffError::Overflow)
    }
}

#[derive(Debug, Clone)]
pub struct Tariff {
    versions: Vec<RateVersion>,
}
impl Tariff {
    /// Versions must be strictly ordered. Every schedule must cover each local
    /// minute exactly once; missing or overlapping prices are rejected.
    pub fn new(versions: Vec<RateVersion>) -> Result<Self, TariffError> {
        if versions.is_empty()
            || versions
                .windows(2)
                .any(|v| v[0].effective_utc >= v[1].effective_utc)
        {
            return Err(TariffError::InvalidSchedule);
        }
        for version in &versions {
            let mut next = 0;
            for band in &version.bands {
                if band.start_minute != next || band.end_minute <= next || band.end_minute > 1440 {
                    return Err(TariffError::InvalidSchedule);
                }
                next = band.end_minute;
            }
            if next != 1440 {
                return Err(TariffError::InvalidSchedule);
            }
        }
        Ok(Self { versions })
    }

    /// Price constant watts over [start, end), with exact arithmetic. Both UTC
    /// occurrences of a repeated local minute use the same band; a skipped local
    /// minute contributes nothing. Intervals are limited to 366 days and to
    /// 1972..2100 to bound work and avoid historical sub-minute UTC offsets.
    pub fn price_constant_power(
        &self,
        start: i64,
        end: i64,
        watts: u64,
    ) -> Result<Cost, TariffError> {
        const FIRST: i64 = 63_072_000; // 1972-01-01 UTC
        const LAST: i64 = 4_102_444_800; // 2100-01-01 UTC
        if end <= start {
            return Err(TariffError::InvalidInterval);
        }
        if start < FIRST || end > LAST {
            return Err(TariffError::OutOfRange);
        }
        if end - start > 366 * 86_400 {
            return Err(TariffError::IntervalTooLong);
        }
        let mut cursor = start;
        let mut total = 0u128;
        while cursor < end {
            let idx = self.versions.partition_point(|v| v.effective_utc <= cursor);
            if idx == 0 {
                return Err(TariffError::MissingRate);
            }
            let version = &self.versions[idx - 1];
            let local = DateTime::from_timestamp(cursor, 0)
                .ok_or(TariffError::OutOfRange)?
                .with_timezone(&London);
            let minute = (local.hour() * 60 + local.minute()) as u16;
            let band = version
                .bands
                .iter()
                .find(|b| b.start_minute <= minute && minute < b.end_minute)
                .ok_or(TariffError::MissingRate)?;
            let next_version = self.versions.get(idx).map_or(end, |v| v.effective_utc);
            let stop = end
                .min(next_version)
                .min(cursor + (60 - cursor.rem_euclid(60)));
            let amount = u128::from(watts)
                .checked_mul((stop - cursor) as u128)
                .and_then(|n| n.checked_mul(u128::from(band.micro_pence_per_kwh)))
                .ok_or(TariffError::Overflow)?;
            total = total.checked_add(amount).ok_or(TariffError::Overflow)?;
            cursor = stop;
        }
        Ok(Cost {
            micro_pence_numerator: total,
        })
    }
}
