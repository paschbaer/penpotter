//! Timeout resolution scenarios: PENPOTTER_PENPOT_TIMEOUT_MS parsing.

use std::time::Duration;

use penpotter_adapter_penpot::{
    resolve_timeout, timeout_from_lookup, DEFAULT_TIMEOUT, TIMEOUT_ENV,
};

#[test]
fn an_absent_timeout_falls_back_to_the_default() {
    assert_eq!(resolve_timeout(None), DEFAULT_TIMEOUT);
}

#[test]
fn a_positive_number_of_milliseconds_wins() {
    assert_eq!(resolve_timeout(Some("5000")), Duration::from_millis(5000));
    assert_eq!(resolve_timeout(Some("  750 ")), Duration::from_millis(750));
}

#[test]
fn blank_unparsable_and_zero_fall_back_to_the_default() {
    for raw in [Some(""), Some("   "), Some("abc"), Some("0"), Some("-5")] {
        assert_eq!(resolve_timeout(raw), DEFAULT_TIMEOUT, "raw: {raw:?}");
    }
}

#[test]
fn the_lookup_reads_the_pinpointed_environment_variable() {
    let value = timeout_from_lookup(|key| (key == TIMEOUT_ENV).then(|| "1200".to_string()));
    assert_eq!(value, Duration::from_millis(1200));

    let absent = timeout_from_lookup(|_| None);
    assert_eq!(absent, DEFAULT_TIMEOUT);
}
