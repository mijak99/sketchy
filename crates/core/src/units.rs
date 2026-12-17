//! Lengths typed in and shown by the Measurements box (spec: measurements.md).

const MM_PER_INCH: f64 = 25.4;

/// A typed length in mm: a number with an optional unit (`mm`, `cm`, `m`, `'` feet, `"` inches),
/// or feet and inches such as `2'6"`. A bare number is in mm, the document's units.
pub fn parse_length(s: &str) -> Option<f64> {
    let s = s.trim();
    let (sign, s) = match s.strip_prefix('-') {
        Some(rest) => (-1.0, rest.trim_start()),
        None => (1.0, s),
    };
    if let Some((feet, inches)) = s.split_once('\'') {
        let inches = inches.trim();
        let inches = inches.strip_suffix('"').unwrap_or(inches);
        let inches = if inches.trim().is_empty() { 0.0 } else { number(inches)? };
        return Some(sign * (number(feet)? * 12.0 + inches) * MM_PER_INCH);
    }
    let lower = s.to_ascii_lowercase();
    for (unit, mm) in [("mm", 1.0), ("cm", 10.0), ("m", 1000.0), ("\"", MM_PER_INCH)] {
        if let Some(n) = lower.strip_suffix(unit) {
            return number(n).map(|x| sign * x * mm);
        }
    }
    number(s).map(|x| sign * x)
}

fn number(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() || !s.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    s.parse().ok()
}

/// A length for the Measurements box, in whole mm; `~` marks a rounded value.
pub fn format_length(mm: f64) -> String {
    let whole = mm.round() + 0.0;
    if (mm - whole).abs() < 1e-6 { format!("{whole} mm") } else { format!("~ {whole} mm") }
}
