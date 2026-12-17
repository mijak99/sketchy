//! Lengths in the Measurements box (docs/specs/measurements.md).

use sketchy_core::units::{format_length, parse_length};

// MEAS-002
#[test]
fn meas_002_lengths_take_units_and_default_to_mm() {
    let cases = [
        ("1500", 1500.0),
        ("  12.5 ", 12.5),
        (".5", 0.5),
        ("40mm", 40.0),
        ("40 MM", 40.0),
        ("15cm", 150.0),
        ("3m", 3000.0),
        ("2.4 m", 2400.0),
        ("-300", -300.0),
        ("6\"", 152.4),
        ("3'", 914.4),
        ("2'6\"", 762.0),
        ("2' 6", 762.0),
        ("-1'", -304.8),
    ];
    for (typed, mm) in cases {
        let got = parse_length(typed).unwrap_or_else(|| panic!("{typed:?} should parse"));
        assert!((got - mm).abs() < 1e-9, "{typed:?} gave {got}, not {mm}");
    }
}

// MEAS-003
#[test]
fn meas_003_malformed_lengths_are_rejected() {
    for typed in ["", "m", "abc", "1.2.3", "5 km", "1e3", "inf", "3m2", "--4", "2'x"] {
        assert_eq!(parse_length(typed), None, "{typed:?}");
    }
}

// MEAS-004
#[test]
fn meas_004_lengths_show_in_whole_mm_marking_rounded_values() {
    assert_eq!(format_length(2400.0), "2400 mm");
    assert_eq!(format_length(1234.56), "~ 1235 mm");
    assert_eq!(format_length(-0.2), "~ 0 mm");
}
