use smarthome_cli::metrics::{valid_decimal, valid_quality};

#[test]
fn metric_values_are_exact_bounded_and_quality_is_explicit() {
    assert!(valid_decimal("0"));
    assert!(valid_decimal("-12.345"));
    assert!(!valid_decimal("NaN"));
    assert!(!valid_decimal("1e3"));
    assert!(!valid_decimal("123456789012345678901"));
    assert!(valid_quality("measured"));
    assert!(valid_quality("missing"));
    assert!(!valid_quality("simulated"));
}
