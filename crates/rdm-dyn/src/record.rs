//! M16.09 — Acceleration record model and parsers for the three standard
//! exchange formats used in structural time-history work:
//!
//! * [`parse_csv`] — tolerant CSV/whitespace tables with `dt=` and
//!   `unit=` header tokens and `#`/`//` comment lines;
//! * [`parse_peer_at2`] — the PEER NGA strong-motion format (NPTS + DT on
//!   line 3, unit on line 4, data after the 4 header lines);
//! * [`parse_esm`] — a tolerant ASCII subset of the European Strong Motion
//!   format (data after the `DATA` keyword, `DT` token in the header).
//!
//! All parsers are total: malformed input produces a typed
//! [`RecordParseError`], never a panic (proptest-verified in
//! `tests/record_tests.rs`).

use serde::{Deserialize, Serialize};

/// Acceleration unit of a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecordUnit {
    /// Units of standard Earth gravity.
    G,
    /// Metres per second squared (SI).
    MPerS2,
    /// Centimetres per second squared.
    CmPerS2,
    /// Gal (1 Gal = 1 cm/s²).
    Gal,
}

/// Conversion factor to m/s² for each unit (g = 9.80665 m/s²).
#[must_use]
pub fn unit_to_m_per_s2_factor(unit: RecordUnit) -> f64 {
    match unit {
        RecordUnit::G => 9.806_65,
        RecordUnit::MPerS2 => 1.0,
        RecordUnit::CmPerS2 | RecordUnit::Gal => 0.01,
    }
}

/// Parse errors for the record readers.
#[derive(Debug, thiserror::Error)]
pub enum RecordParseError {
    /// No samples were found.
    #[error("record input contains no samples")]
    EmptyInput,
    /// A required header token is missing or malformed.
    #[error("bad record header: {0}")]
    BadHeader(String),
    /// The declared acceleration unit is not supported.
    #[error("unsupported acceleration unit: {unit}")]
    UnsupportedUnit {
        /// The unrecognized unit token.
        unit: String,
    },
    /// A data token is not a finite number.
    #[error("line {line}: `{token}` is not a number")]
    NotANumber {
        /// 1-based line number of the offending token.
        line: usize,
        /// The offending token.
        token: String,
    },
    /// The PEER header declares a sample count that the data does not
    /// match.
    #[error("NPTS mismatch: header declares {declared} samples, data has {found}")]
    NptsMismatch {
        /// Declared sample count.
        declared: usize,
        /// Actual sample count.
        found: usize,
    },
    /// A parameter is outside its documented domain.
    #[error("invalid parameter: {0}")]
    InvalidParameter(String),
}

/// A parsed ground-motion acceleration record.
///
/// `accelerations` holds the samples in `unit` at the constant interval
/// `dt` (seconds); `source` records the format/origin string.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccelerationRecord {
    /// Record name (event or synthetic label).
    pub name: String,
    /// Constant sampling interval in seconds.
    pub dt: f64,
    /// Acceleration samples in `unit`.
    pub accelerations: Vec<f64>,
    /// Acceleration unit.
    pub unit: RecordUnit,
    /// Format or origin description.
    pub source: String,
}

impl AccelerationRecord {
    /// Builds a record, validating the sampling interval.
    ///
    /// # Errors
    ///
    /// Returns [`RecordParseError::InvalidParameter`] for a non-finite or
    /// non-positive `dt` or non-finite samples.
    pub fn from_samples(
        name: &str,
        dt: f64,
        accelerations: Vec<f64>,
        unit: RecordUnit,
        source: &str,
    ) -> Result<Self, RecordParseError> {
        if !(dt.is_finite() && dt > 0.0) {
            return Err(RecordParseError::InvalidParameter(format!(
                "dt must be finite and positive, got {dt}"
            )));
        }
        if accelerations.iter().any(|a| !a.is_finite()) {
            return Err(RecordParseError::InvalidParameter(
                "acceleration samples must be finite".to_string(),
            ));
        }
        Ok(Self {
            name: name.to_string(),
            dt,
            accelerations,
            unit,
            source: source.to_string(),
        })
    }

    /// Number of samples.
    #[must_use]
    pub fn n_samples(&self) -> usize {
        self.accelerations.len()
    }

    /// Total duration in seconds (`(n − 1)·dt`).
    #[must_use]
    pub fn duration(&self) -> f64 {
        if self.accelerations.is_empty() {
            0.0
        } else {
            (self.accelerations.len() - 1) as f64 * self.dt
        }
    }

    /// Peak ground acceleration in the record's own unit.
    #[must_use]
    pub fn pga(&self) -> f64 {
        self.accelerations
            .iter()
            .fold(0.0_f64, |acc, a| acc.max(a.abs()))
    }

    /// Returns a copy of the record converted to m/s².
    #[must_use]
    pub fn to_m_per_s2(&self) -> Self {
        let mut converted = self.clone();
        if self.unit != RecordUnit::MPerS2 {
            let factor = unit_to_m_per_s2_factor(self.unit);
            for a in &mut converted.accelerations {
                *a *= factor;
            }
        }
        converted.unit = RecordUnit::MPerS2;
        converted
    }

    /// Resamples the record onto a new constant interval with linear
    /// interpolation between samples.
    ///
    /// # Errors
    ///
    /// Returns [`RecordParseError::InvalidParameter`] for a non-finite or
    /// non-positive `new_dt` and [`RecordParseError::EmptyInput`] when the
    /// record has fewer than 2 samples.
    pub fn resample(&self, new_dt: f64) -> Result<Self, RecordParseError> {
        if !(new_dt.is_finite() && new_dt > 0.0) {
            return Err(RecordParseError::InvalidParameter(format!(
                "new_dt must be finite and positive, got {new_dt}"
            )));
        }
        if self.accelerations.len() < 2 {
            return Err(RecordParseError::EmptyInput);
        }
        let total = self.duration();
        let n_new = ((total / new_dt).floor() as usize) + 1;
        let mut values = Vec::with_capacity(n_new);
        for i in 0..n_new {
            let t = i as f64 * new_dt;
            let pos = t / self.dt;
            let i0 = (pos.floor() as usize).min(self.accelerations.len() - 2);
            let frac = pos - i0 as f64;
            let a0 = self.accelerations[i0];
            let a1 = self.accelerations[i0 + 1];
            values.push(a0 + (a1 - a0) * frac);
        }
        Ok(Self {
            name: self.name.clone(),
            dt: new_dt,
            accelerations: values,
            unit: self.unit,
            source: self.source.clone(),
        })
    }
}

/// Splits a line into comma/space-separated tokens.
fn tokenize(line: &str) -> Vec<&str> {
    line.split([',', ' ', '\t'])
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .collect()
}

/// Parses one token as a finite `f64` with a typed error.
fn parse_number(token: &str, line: usize) -> Result<f64, RecordParseError> {
    token
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or(RecordParseError::NotANumber {
            line,
            token: token.to_string(),
        })
}

/// Looks for `<KEY>[=]<number>` in an uppercased token list; returns the
/// number when present.
fn keyed_number(tokens: &[&str], key: &str) -> Option<f64> {
    for (i, token) in tokens.iter().enumerate() {
        let upper = token.to_ascii_uppercase();
        if upper == key || upper.starts_with(&format!("{key}=")) {
            let after = upper.strip_prefix(&format!("{key}=")).unwrap_or("");
            if let Ok(v) = after.parse::<f64>() {
                return Some(v);
            }
            return tokens.get(i + 1).and_then(|t| t.parse::<f64>().ok());
        }
    }
    None
}

/// Detects the acceleration unit token used by PEER headers.
fn peer_unit(line_upper: &str) -> Result<RecordUnit, RecordParseError> {
    let pos = line_upper.find("ACCELERATION IN");
    let after = match pos {
        Some(p) => &line_upper[(p + "ACCELERATION IN".len()).min(line_upper.len())..],
        None => {
            return Err(RecordParseError::BadHeader(
                "line 4 does not contain 'ACCELERATION IN'".to_string(),
            ));
        }
    };
    let token = after.split_whitespace().next().unwrap_or("");
    match token {
        "G" => Ok(RecordUnit::G),
        "CM/SEC/SEC" | "CM/S/S" | "CM/S2" => Ok(RecordUnit::CmPerS2),
        "M/SEC/SEC" | "M/S/S" | "M/S2" => Ok(RecordUnit::MPerS2),
        "GAL" => Ok(RecordUnit::Gal),
        other => Err(RecordParseError::UnsupportedUnit {
            unit: other.to_string(),
        }),
    }
}

/// Parses a tolerant CSV/whitespace acceleration table.
///
/// Accepted headers: lines starting with `#` or `//` are skipped; any line
/// containing a `dt=` (or `dt =`) token sets the sampling interval and a
/// `unit=` token sets the unit (one of `g`, `m/s2`, `cm/s2`, `gal`,
/// case-insensitive). All other non-empty lines are data rows of
/// comma/space-separated numbers. The unit defaults to m/s² when no token
/// is present.
///
/// # Errors
///
/// Returns [`RecordParseError::BadHeader`] when no `dt=` token is found,
/// [`RecordParseError::EmptyInput`] for no samples,
/// [`RecordParseError::NotANumber`] for bad data tokens and
/// [`RecordParseError::UnsupportedUnit`] for an unknown unit token.
pub fn parse_csv(text: &str) -> Result<AccelerationRecord, RecordParseError> {
    let mut dt: Option<f64> = None;
    let mut unit = RecordUnit::MPerS2;
    let mut values: Vec<f64> = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw.trim_end_matches('\r').trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.contains("dt=") {
            let tokens = tokenize(&lower);
            if let Some(v) = keyed_number(&tokens, "DT") {
                dt = Some(v);
            }
            if lower.contains("unit=") {
                let unit_tokens = tokenize(&lower);
                if let Some(u) = keyed_unit(&unit_tokens) {
                    unit = u;
                }
            }
            continue;
        }
        for token in tokenize(line) {
            values.push(parse_number(token, line_no)?);
        }
    }
    let dt = dt.ok_or(RecordParseError::BadHeader(
        "no dt= token found in the CSV header".to_string(),
    ))?;
    finish_record(values, dt, unit, "csv", "csv")
}

/// Detects a `unit=<token>` value from lowercased tokens.
fn keyed_unit(tokens: &[&str]) -> Option<RecordUnit> {
    for (i, token) in tokens.iter().enumerate() {
        if let Some(rest) = token.strip_prefix("unit=") {
            let candidate = if rest.is_empty() {
                tokens.get(i + 1).copied().unwrap_or("")
            } else {
                rest
            };
            return match candidate {
                "g" => Some(RecordUnit::G),
                "m/s2" | "m/s^2" | "mps2" => Some(RecordUnit::MPerS2),
                "cm/s2" | "cm/s^2" => Some(RecordUnit::CmPerS2),
                "gal" => Some(RecordUnit::Gal),
                _ => None,
            };
        }
    }
    None
}

/// Shared tail of the parsers: validates and packages the samples.
fn finish_record(
    values: Vec<f64>,
    dt: f64,
    unit: RecordUnit,
    name: &str,
    source: &str,
) -> Result<AccelerationRecord, RecordParseError> {
    if values.is_empty() {
        return Err(RecordParseError::EmptyInput);
    }
    if !(dt.is_finite() && dt > 0.0) {
        return Err(RecordParseError::BadHeader(format!(
            "dt must be finite and positive, got {dt}"
        )));
    }
    Ok(AccelerationRecord {
        name: name.to_string(),
        dt,
        accelerations: values,
        unit,
        source: source.to_string(),
    })
}

/// Parses the PEER NGA `.at2` strong-motion format.
///
/// Layout (1-based): the third line carries `NPTS=<n>` and `DT=<dt>`, the
/// fourth line carries `ACCELERATION IN <unit>` (G, CM/SEC/SEC, M/SEC/SEC
/// or GAL), and the data follow after the four header lines as
/// whitespace-separated values. The declared sample count is validated
/// against the data.
///
/// # Errors
///
/// Returns [`RecordParseError::BadHeader`] for a truncated or malformed
/// header, [`RecordParseError::UnsupportedUnit`] for an unknown unit,
/// [`RecordParseError::NotANumber`] for bad data tokens and
/// [`RecordParseError::NptsMismatch`] when the count does not match.
pub fn parse_peer_at2(text: &str) -> Result<AccelerationRecord, RecordParseError> {
    let lines: Vec<&str> = text.lines().map(|l| l.trim_end_matches('\r')).collect();
    if lines.len() < 5 {
        return Err(RecordParseError::BadHeader(format!(
            "PEER .at2 needs at least 5 lines, found {}",
            lines.len()
        )));
    }
    let head3_upper = lines[2].to_ascii_uppercase();
    let tokens: Vec<&str> = tokenize(&head3_upper);
    let npts = keyed_number(&tokens, "NPTS").ok_or(RecordParseError::BadHeader(
        "line 3 does not carry NPTS".to_string(),
    ))?;
    let dt = keyed_number(&tokens, "DT").ok_or(RecordParseError::BadHeader(
        "line 3 does not carry DT".to_string(),
    ))?;
    if !(dt.is_finite() && dt > 0.0) {
        return Err(RecordParseError::BadHeader(format!(
            "DT must be finite and positive, got {dt}"
        )));
    }
    let unit_line = lines[3].to_ascii_uppercase();
    let unit = peer_unit(&unit_line)?;
    let mut values: Vec<f64> = Vec::new();
    for (idx, raw) in lines.iter().enumerate().skip(4) {
        let line_no = idx + 1;
        for token in tokenize(raw) {
            values.push(parse_number(token, line_no)?);
        }
    }
    let declared = if npts.fract() == 0.0 && npts >= 0.0 {
        npts as usize
    } else {
        return Err(RecordParseError::BadHeader(format!(
            "NPTS must be a non-negative integer, got {npts}"
        )));
    };
    if declared != values.len() {
        return Err(RecordParseError::NptsMismatch {
            declared,
            found: values.len(),
        });
    }
    finish_record(values, dt, unit, "peer-at2", "peer-at2")
}

/// Parses a tolerant ASCII subset of the ESM (European Strong Motion)
/// format.
///
/// Everything before the first line containing the `DATA` keyword is
/// header; the sampling interval is taken from a `DT=<number>` token (or a
/// `DT` token followed by a number) in the header. The unit defaults to
/// cm/s² (the ESM convention) unless the header mentions `M/S`, `GAL` or a
/// standalone ` G`.
///
/// # Errors
///
/// Returns [`RecordParseError::BadHeader`] when the `DATA` keyword or a
/// usable `DT` token is missing, [`RecordParseError::EmptyInput`] for no
/// samples and [`RecordParseError::NotANumber`] for bad tokens.
pub fn parse_esm(text: &str) -> Result<AccelerationRecord, RecordParseError> {
    let lines: Vec<&str> = text.lines().map(|l| l.trim_end_matches('\r')).collect();
    // The LAST line carrying the DATA keyword separates the header block
    // from the sample block ("DATA TYPE ACCELEROGRAM" is a header line;
    // the bare "DATA" marker is the separator).
    let data_start = lines
        .iter()
        .rposition(|l| l.to_ascii_uppercase().contains("DATA"))
        .ok_or(RecordParseError::BadHeader(
            "ESM header does not contain the DATA keyword".to_string(),
        ))?;
    let mut dt: Option<f64> = None;
    let mut unit = RecordUnit::CmPerS2;
    let header_upper: Vec<String> = lines[..data_start]
        .iter()
        .map(|l| l.to_ascii_uppercase())
        .collect();
    for line in &header_upper {
        let tokens: Vec<&str> = tokenize(line);
        if dt.is_none()
            && let Some(v) = keyed_number(&tokens, "DT")
        {
            dt = Some(v);
        }
        if line.contains("M/S") {
            unit = RecordUnit::MPerS2;
        } else if line.contains("GAL") {
            unit = RecordUnit::Gal;
        } else if line.contains("CM/S") {
            unit = RecordUnit::CmPerS2;
        }
    }
    let dt = dt.ok_or(RecordParseError::BadHeader(
        "ESM header does not carry a DT token".to_string(),
    ))?;
    let mut values: Vec<f64> = Vec::new();
    for (idx, raw) in lines.iter().enumerate().skip(data_start + 1) {
        let line_no = idx + 1;
        for token in tokenize(raw) {
            values.push(parse_number(token, line_no)?);
        }
    }
    finish_record(values, dt, unit, "esm", "esm")
}
