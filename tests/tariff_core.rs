use chrono::DateTime;
use smarthome_cli::tariff::{Band, RateVersion, Tariff, TariffError};

fn utc(s: &str) -> i64 {
    DateTime::parse_from_rfc3339(s).unwrap().timestamp()
}
fn band(start_minute: u16, end_minute: u16, pence: u64) -> Band {
    Band {
        start_minute,
        end_minute,
        micro_pence_per_kwh: pence * 1_000_000,
    }
}
fn tariff(bands: Vec<Band>) -> Tariff {
    Tariff::new(vec![RateVersion {
        effective_utc: 0,
        bands,
    }])
    .unwrap()
}
fn exact_pence(t: &Tariff, start: &str, end: &str, pence: u128) {
    let cost = t.price_constant_power(utc(start), utc(end), 1000).unwrap();
    assert_eq!(cost.micro_pence_numerator, pence * 1_000_000 * 3_600_000);
    assert_eq!(cost.rounded_pence().unwrap(), pence);
}
#[test]
fn example_price_is_exact() {
    let t = tariff(vec![band(0, 1440, 7)]);
    let cost = t
        .price_constant_power(1_700_000_000, 1_700_010_800, 2400)
        .unwrap();
    assert_eq!(cost.micro_pence_numerator, 50_400_000 * 3_600_000);
    assert_eq!(cost.rounded_pence().unwrap(), 50);
}
#[test]
fn spring_skips_the_missing_hour() {
    let t = tariff(vec![band(0, 60, 1), band(60, 120, 9), band(120, 1440, 3)]);
    exact_pence(&t, "2026-03-29T00:00:00Z", "2026-03-29T02:00:00Z", 4);
}
#[test]
fn autumn_prices_both_occurrences_of_repeated_hour() {
    let t = tariff(vec![band(0, 60, 1), band(60, 120, 9), band(120, 1440, 3)]);
    exact_pence(&t, "2026-10-25T00:00:00Z", "2026-10-25T02:00:00Z", 18);
}
#[test]
fn crosses_midnight_and_peak_boundary() {
    let t = tariff(vec![band(0, 60, 3), band(60, 1380, 9), band(1380, 1440, 1)]);
    exact_pence(&t, "2026-01-01T23:30:00Z", "2026-01-02T01:30:00Z", 8);
}
#[test]
fn effective_change_can_split_a_minute() {
    let t = Tariff::new(vec![
        RateVersion {
            effective_utc: 0,
            bands: vec![band(0, 1440, 1)],
        },
        RateVersion {
            effective_utc: utc("2026-01-01T00:30:30Z"),
            bands: vec![band(0, 1440, 3)],
        },
    ])
    .unwrap();
    let cost = t
        .price_constant_power(
            utc("2026-01-01T00:30:00Z"),
            utc("2026-01-01T00:31:00Z"),
            1000,
        )
        .unwrap();
    assert_eq!(cost.micro_pence_numerator, 1000 * 30 * 4_000_000);
}
#[test]
fn missing_and_invalid_schedules_are_rejected() {
    assert!(matches!(
        Tariff::new(vec![RateVersion {
            effective_utc: 0,
            bands: vec![band(0, 59, 1), band(60, 1440, 1)]
        }]),
        Err(TariffError::InvalidSchedule)
    ));
    let t = Tariff::new(vec![RateVersion {
        effective_utc: utc("2026-01-01T01:00:00Z"),
        bands: vec![band(0, 1440, 1)],
    }])
    .unwrap();
    assert_eq!(
        t.price_constant_power(
            utc("2026-01-01T00:00:00Z"),
            utc("2026-01-01T02:00:00Z"),
            1000
        ),
        Err(TariffError::MissingRate)
    );
    assert_eq!(
        t.price_constant_power(0, i64::MAX, 1000),
        Err(TariffError::OutOfRange)
    );
}
#[test]
fn overflow_is_rejected() {
    let t = Tariff::new(vec![RateVersion {
        effective_utc: 0,
        bands: vec![Band {
            start_minute: 0,
            end_minute: 1440,
            micro_pence_per_kwh: u64::MAX,
        }],
    }])
    .unwrap();
    assert_eq!(
        t.price_constant_power(
            utc("2026-01-01T00:00:00Z"),
            utc("2026-01-01T00:01:00Z"),
            u64::MAX
        ),
        Err(TariffError::Overflow)
    );
}
