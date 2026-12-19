//! Built-in stage registry.
//!
//! The 35 shipped stages are embedded as RON text at compile time, parsed into
//! [`RawStageConfig`] values and ordered numerically by name, mirroring the
//! aggregation rule of the reference implementation: numeric ordering rather
//! than lexicographic, and a stable position for names that do not parse as a
//! number (their comparisons are `NaN`, which sorts as equal).

use std::cmp::Ordering;

use crate::types::{LoadError, RawStageConfig};

/// Number of built-in stages.
pub const BUILTIN_STAGE_COUNT: usize = 35;

/// Embedded RON sources of the built-in stages, in file-number order.
const BUILTIN_STAGE_SOURCES: [&str; BUILTIN_STAGE_COUNT] = [
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-1.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-2.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-3.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-4.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-5.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-6.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-7.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-8.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-9.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-10.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-11.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-12.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-13.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-14.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-15.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-16.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-17.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-18.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-19.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-20.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-21.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-22.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-23.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-24.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-25.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-26.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-27.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-28.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-29.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-30.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-31.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-32.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-33.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-34.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-35.ron"
    )),
];

/// Ordered collection of raw stage definitions.
#[derive(Debug, Clone, Default)]
pub struct StageRegistry {
    stages: Vec<RawStageConfig>,
}

impl StageRegistry {
    /// Loads the 35 built-in stages from the embedded sources.
    pub fn builtin() -> Result<Self, LoadError> {
        tracing::debug!(count = BUILTIN_STAGE_COUNT, "loading built-in stages");
        Self::from_sources(&BUILTIN_STAGE_SOURCES)
    }

    /// Parses RON sources and orders the stages by numeric name.
    pub fn from_sources(sources: &[&str]) -> Result<Self, LoadError> {
        let mut stages = Vec::with_capacity(sources.len());
        for source in sources {
            stages.push(RawStageConfig::from_ron(source)?);
        }
        Ok(Self::from_stages(stages))
    }

    /// Builds a registry from parsed stages, ordered by numeric name.
    pub fn from_stages(stages: impl IntoIterator<Item = RawStageConfig>) -> Self {
        let mut stages: Vec<RawStageConfig> = stages.into_iter().collect();
        stages.sort_by(|a, b| compare_stage_names(&a.name, &b.name));
        tracing::debug!(count = stages.len(), "stage registry assembled");
        Self { stages }
    }

    /// All stages in registry order.
    pub fn stages(&self) -> &[RawStageConfig] {
        &self.stages
    }

    /// Number of registered stages.
    pub fn len(&self) -> usize {
        self.stages.len()
    }

    /// Whether the registry holds no stages.
    pub fn is_empty(&self) -> bool {
        self.stages.is_empty()
    }

    /// First stage whose name equals `name`, if any.
    ///
    /// The reference stringifies both sides, so callers with a numeric stage
    /// number pass its decimal string (`"7"`).
    pub fn get_stage_by_name(&self, name: &str) -> Option<&RawStageConfig> {
        self.stages.iter().find(|stage| stage.name == name)
    }
}

/// Compares two stage names by their numeric value.
///
/// Non-numeric names produce `NaN`; the reference sort treats such a
/// comparison as equal, so the stable order is kept.
fn compare_stage_names(a: &str, b: &str) -> Ordering {
    stage_number(a)
        .partial_cmp(&stage_number(b))
        .unwrap_or(Ordering::Equal)
}

/// Numeric value of a stage name, following the reference `Number(name)`.
fn stage_number(name: &str) -> f64 {
    let text = name.trim();
    if text.is_empty() {
        return 0.0;
    }
    let (sign, signed, body) = match text.as_bytes()[0] {
        b'+' => (1.0, true, &text[1..]),
        b'-' => (-1.0, true, &text[1..]),
        _ => (1.0, false, text),
    };
    if body.eq_ignore_ascii_case("infinity") {
        return sign * f64::INFINITY;
    }
    if !signed {
        if let Some(value) = parse_radix_literal(body) {
            return value;
        }
    }
    if !is_decimal_literal(body) {
        return f64::NAN;
    }
    body.parse::<f64>()
        .map(|value| sign * value)
        .unwrap_or(f64::NAN)
}

/// Parses a `0x`, `0b` or `0o` literal into its numeric value.
fn parse_radix_literal(text: &str) -> Option<f64> {
    let (radix, digits) = radix_prefix(text)?;
    if digits.is_empty() {
        return None;
    }
    let mut value = 0.0;
    for character in digits.chars() {
        let digit = character.to_digit(radix)?;
        value = value * f64::from(radix) + f64::from(digit);
    }
    Some(value)
}

/// Splits a radix prefix off the text, returning the radix and the digits.
fn radix_prefix(text: &str) -> Option<(u32, &str)> {
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0b", 2),
        ("0B", 2),
        ("0o", 8),
        ("0O", 8),
    ] {
        if let Some(digits) = text.strip_prefix(prefix) {
            return Some((radix, digits));
        }
    }
    None
}

/// Whether the text is a decimal literal accepted by `Number`.
fn is_decimal_literal(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut index = 0;
    let mut digits = 0;
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        index += 1;
        digits += 1;
    }
    if index < bytes.len() && bytes[index] == b'.' {
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return false;
    }
    if index < bytes.len() && (bytes[index] == b'e' || bytes[index] == b'E') {
        index += 1;
        if index < bytes.len() && (bytes[index] == b'+' || bytes[index] == b'-') {
            index += 1;
        }
        let mut exponent_digits = 0;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
            exponent_digits += 1;
        }
        if exponent_digits == 0 {
            return false;
        }
    }
    index == bytes.len()
}

#[cfg(test)]
#[path = "../../tests/unit/map/stage_data.rs"]
mod tests;
