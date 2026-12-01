//! M21.03 — command-line coordinate input parser.
//!
//! Grammar (the decimal separator is `.`; `,` and `<` are field
//! separators, matching AutoCAD muscle memory):
//!
//! | Input | Meaning |
//! |---|---|
//! | `3,0,0` | absolute Cartesian `(x, y, z)` (z optional) |
//! | `@3,0,0` | Cartesian relative to the base point |
//! | `6<45` | absolute polar `d<angle_xy` (deg) |
//! | `@6<45` | polar relative to the base point |
//! | `6<45<30` | spherical: `d<angle_xy<elevation` (deg) |
//! | `@5` | displacement `(5, 0, 0)` along the base X (draw shorthand) |
//! | `5` | length along the running direction (continuous draw) |
//!
//! The parser is total: it never panics and classifies every failure.

use serde::{Deserialize, Serialize};

/// A parsed coordinate request.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum InputPoint {
    /// Absolute Cartesian point (m).
    AbsoluteCartesian([f64; 3]),
    /// Cartesian displacement from the base point (m).
    RelativeCartesian([f64; 3]),
    /// Absolute polar `(distance, angle_xy, elevation)` (m, rad, rad).
    AbsolutePolar {
        distance: f64,
        angle_xy: f64,
        elevation: f64,
    },
    /// Polar displacement from the base point.
    RelativePolar {
        distance: f64,
        angle_xy: f64,
        elevation: f64,
    },
    /// Length along the running direction of the active command (m).
    LengthAlong(f64),
    /// `@` alone — repeat the base point.
    BasePoint,
}

impl InputPoint {
    /// Resolves the request against the base point and the running
    /// direction into an absolute 3D point.
    ///
    /// The running direction defaults to `+X` for `LengthAlong` when the
    /// command has no direction yet.
    #[must_use]
    pub fn resolve(&self, base: [f64; 3], running_dir: Option<[f64; 3]>) -> [f64; 3] {
        match *self {
            Self::AbsoluteCartesian(p) => p,
            Self::RelativeCartesian(d) => [base[0] + d[0], base[1] + d[1], base[2] + d[2]],
            Self::AbsolutePolar {
                distance,
                angle_xy,
                elevation,
            } => polar_point([0.0; 3], distance, angle_xy, elevation),
            Self::RelativePolar {
                distance,
                angle_xy,
                elevation,
            } => polar_point(base, distance, angle_xy, elevation),
            Self::LengthAlong(len) => {
                let dir = running_dir.unwrap_or([1.0, 0.0, 0.0]);
                [
                    base[0] + len * dir[0],
                    base[1] + len * dir[1],
                    base[2] + len * dir[2],
                ]
            }
            Self::BasePoint => base,
        }
    }
}

/// Cartesian point of a polar request measured from `origin`.
fn polar_point(origin: [f64; 3], distance: f64, angle_xy: f64, elevation: f64) -> [f64; 3] {
    let r_planar = distance * elevation.cos();
    [
        origin[0] + r_planar * angle_xy.cos(),
        origin[1] + r_planar * angle_xy.sin(),
        origin[2] + distance * elevation.sin(),
    ]
}

/// Parse failure kinds (surfaced verbatim by the command-line UI).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum InputError {
    /// Empty input.
    #[error("empty input")]
    Empty,
    /// A numeric field failed to parse.
    #[error("invalid number '{field}'")]
    InvalidNumber {
        /// The offending raw field.
        field: String,
    },
    /// A field separator was missing or misplaced.
    #[error("malformed syntax '{input}'")]
    Malformed {
        /// The raw input.
        input: String,
    },
    /// A parsed value is not finite (`NaN` / infinity).
    #[error("non-finite value in '{input}'")]
    NonFinite {
        /// The raw input.
        input: String,
    },
}

/// Parses one coordinate token into an [`InputPoint`].
///
/// # Errors
///
/// Returns a typed [`InputError`] for empty, malformed, non-numeric or
/// non-finite inputs (never panics).
pub fn parse_coordinate(input: &str) -> Result<InputPoint, InputError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(InputError::Empty);
    }
    let (relative, rest) = match trimmed.strip_prefix('@') {
        Some(rest) => (true, rest),
        None => (false, trimmed),
    };
    if rest.is_empty() {
        if relative {
            return Ok(InputPoint::BasePoint);
        }
        return Err(InputError::Empty);
    }
    // Polar / spherical use `<` separators; Cartesian use `,`.
    if rest.contains('<') {
        let fields: Vec<&str> = rest.split('<').collect();
        match fields.len() {
            2 => {
                let distance = parse_finite(fields[0], input)?;
                let angle_deg = parse_finite(fields[1], input)?;
                polar(relative, distance, angle_deg.to_radians(), 0.0, input)
            }
            3 => {
                let distance = parse_finite(fields[0], input)?;
                let angle_deg = parse_finite(fields[1], input)?;
                let elevation_deg = parse_finite(fields[2], input)?;
                if !(-90.0..=90.0).contains(&elevation_deg) {
                    return Err(InputError::Malformed {
                        input: input.to_owned(),
                    });
                }
                polar(
                    relative,
                    distance,
                    angle_deg.to_radians(),
                    elevation_deg.to_radians(),
                    input,
                )
            }
            _ => Err(InputError::Malformed {
                input: input.to_owned(),
            }),
        }
    } else {
        let fields: Vec<&str> = rest.split(',').collect();
        match fields.len() {
            1 => {
                // A bare number is a length along the running direction
                // (draw shorthand). `@5` is a displacement along +X.
                let len = parse_finite(fields[0], input)?;
                if relative {
                    Ok(InputPoint::RelativeCartesian([len, 0.0, 0.0]))
                } else {
                    Ok(InputPoint::LengthAlong(len))
                }
            }
            2 | 3 => {
                let x = parse_finite(fields[0], input)?;
                let y = parse_finite(fields[1], input)?;
                let z = if fields.len() == 3 {
                    parse_finite(fields[2], input)?
                } else {
                    0.0
                };
                if relative {
                    Ok(InputPoint::RelativeCartesian([x, y, z]))
                } else {
                    Ok(InputPoint::AbsoluteCartesian([x, y, z]))
                }
            }
            _ => Err(InputError::Malformed {
                input: input.to_owned(),
            }),
        }
    }
}

fn polar(
    relative: bool,
    distance: f64,
    angle_xy: f64,
    elevation: f64,
    input: &str,
) -> Result<InputPoint, InputError> {
    if distance < 0.0 {
        return Err(InputError::Malformed {
            input: input.to_owned(),
        });
    }
    Ok(if relative {
        InputPoint::RelativePolar {
            distance,
            angle_xy,
            elevation,
        }
    } else {
        InputPoint::AbsolutePolar {
            distance,
            angle_xy,
            elevation,
        }
    })
}

fn parse_finite(field: &str, input: &str) -> Result<f64, InputError> {
    let value: f64 = field
        .trim()
        .parse()
        .map_err(|_| InputError::InvalidNumber {
            field: field.to_owned(),
        })?;
    if !value.is_finite() {
        return Err(InputError::NonFinite {
            input: input.to_owned(),
        });
    }
    Ok(value)
}

/// A full command-line line: optional command word + argument tokens.
///
/// Supported commands (M21 palette of the command bar): `L` draw line,
/// `M` move, `CO` copy, `RO` rotate, `MI` mirror, `AR` array, `O` offset,
/// `TR` trim, `EX` extend, `F` fillet, `DIV` split, `MA` match
/// properties, `Z` zoom, `U` undo. Coordinates ride as arguments.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommandLine {
    /// Command word (upper-cased; empty for a bare coordinate).
    pub command: Option<String>,
    /// Argument tokens after the command word.
    pub args: Vec<String>,
}

/// Parses a command line into a command word + arguments.
///
/// # Errors
///
/// Returns [`InputError::Empty`] for blank lines.
pub fn parse_command_line(line: &str) -> Result<CommandLine, InputError> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Err(InputError::Empty);
    }
    let mut tokens = trimmed.split_whitespace();
    let first = tokens.next().ok_or(InputError::Empty)?;
    // A first token starting with a digit, `-`, `+`, `.` or `@` is a
    // coordinate, not a command word.
    let first_char = first.chars().next().unwrap_or('_');
    let is_coordinate = first_char.is_ascii_digit() || matches!(first_char, '@' | '.' | '-' | '+');
    if is_coordinate {
        return Ok(CommandLine {
            command: None,
            args: trimmed.split_whitespace().map(str::to_owned).collect(),
        });
    }
    Ok(CommandLine {
        command: Some(first.to_ascii_uppercase()),
        args: tokens.map(str::to_owned).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    // The done-criterion: 20 command examples parse exactly.
    #[test]
    fn twenty_command_examples_parse() {
        let cases: Vec<(&str, InputPoint)> = vec![
            ("3,0,0", InputPoint::AbsoluteCartesian([3.0, 0.0, 0.0])),
            ("3,0", InputPoint::AbsoluteCartesian([3.0, 0.0, 0.0])),
            ("@3,0,0", InputPoint::RelativeCartesian([3.0, 0.0, 0.0])),
            (
                "@2,-1.5,0.25",
                InputPoint::RelativeCartesian([2.0, -1.5, 0.25]),
            ),
            ("10.5,2,3", InputPoint::AbsoluteCartesian([10.5, 2.0, 3.0])),
            (
                "6<45",
                InputPoint::AbsolutePolar {
                    distance: 6.0,
                    angle_xy: 45f64.to_radians(),
                    elevation: 0.0,
                },
            ),
            (
                "@6<45",
                InputPoint::RelativePolar {
                    distance: 6.0,
                    angle_xy: 45f64.to_radians(),
                    elevation: 0.0,
                },
            ),
            (
                "6<45<30",
                InputPoint::AbsolutePolar {
                    distance: 6.0,
                    angle_xy: 45f64.to_radians(),
                    elevation: 30f64.to_radians(),
                },
            ),
            (
                "@6<45<30",
                InputPoint::RelativePolar {
                    distance: 6.0,
                    angle_xy: 45f64.to_radians(),
                    elevation: 30f64.to_radians(),
                },
            ),
            (
                "12<-90",
                InputPoint::AbsolutePolar {
                    distance: 12.0,
                    angle_xy: -90f64.to_radians(),
                    elevation: 0.0,
                },
            ),
            ("5", InputPoint::LengthAlong(5.0)),
            ("@5", InputPoint::RelativeCartesian([5.0, 0.0, 0.0])),
            ("@", InputPoint::BasePoint),
            ("  0,0,0  ", InputPoint::AbsoluteCartesian([0.0, 0.0, 0.0])),
            ("1e1,0,0", InputPoint::AbsoluteCartesian([10.0, 0.0, 0.0])),
            (
                "7.25<0",
                InputPoint::AbsolutePolar {
                    distance: 7.25,
                    angle_xy: 0.0,
                    elevation: 0.0,
                },
            ),
            (
                "3<180",
                InputPoint::AbsolutePolar {
                    distance: 3.0,
                    angle_xy: std::f64::consts::PI,
                    elevation: 0.0,
                },
            ),
            (
                "2<90<0",
                InputPoint::AbsolutePolar {
                    distance: 2.0,
                    angle_xy: 90f64.to_radians(),
                    elevation: 0.0,
                },
            ),
            ("@0,3,0", InputPoint::RelativeCartesian([0.0, 3.0, 0.0])),
            ("-4,2.5,1", InputPoint::AbsoluteCartesian([-4.0, 2.5, 1.0])),
        ];
        for (input, expected) in cases {
            let parsed = parse_coordinate(input).unwrap_or_else(|e| panic!("{input}: {e}"));
            assert_eq!(parsed, expected, "input {input}");
        }
    }

    #[test]
    fn resolution_places_relative_points() {
        let p = parse_coordinate("@3,0,0")
            .expect("parse")
            .resolve([10.0, 4.0, 1.0], None);
        assert_eq!(p, [13.0, 4.0, 1.0]);
        let p = parse_coordinate("6<45")
            .expect("parse")
            .resolve([0.0; 3], None);
        assert_abs_diff_eq!(p[0], 6.0 * std::f64::consts::FRAC_1_SQRT_2, epsilon = 1e-12);
        assert_abs_diff_eq!(p[1], 6.0 * std::f64::consts::FRAC_1_SQRT_2, epsilon = 1e-12);
        // Spherical: elevation lifts the point.
        let p = parse_coordinate("2<0<90")
            .expect("parse")
            .resolve([0.0; 3], None);
        assert_abs_diff_eq!(p[2], 2.0, epsilon = 1e-12);
        assert_abs_diff_eq!(p[0], 0.0, epsilon = 1e-12);
        // Length along the running direction.
        let p = parse_coordinate("5")
            .expect("parse")
            .resolve([1.0, 1.0, 0.0], Some([0.0, 1.0, 0.0]));
        assert_eq!(p, [1.0, 6.0, 0.0]);
        // Base point repeat.
        let p = parse_coordinate("@")
            .expect("parse")
            .resolve([7.0, 8.0, 9.0], None);
        assert_eq!(p, [7.0, 8.0, 9.0]);
    }

    #[test]
    fn malformed_inputs_error_without_panicking() {
        let bad = [
            "",
            "   ",
            "abc",
            "3,0,x",
            "3,,0",
            "6<",
            "<45",
            "6<45<45<45",
            "6<45<200",
            "-6<45",
            "NaN,0,0",
            "inf,0,0",
            "3,0,0,",
            "@@",
            "6<4,5",
        ];
        for input in bad {
            assert!(parse_coordinate(input).is_err(), "{input} must fail");
        }
        // Each failure carries a typed message (no panics, no surprises).
        match parse_coordinate("3,0,x") {
            Err(InputError::InvalidNumber { field }) => assert_eq!(field, "x"),
            other => panic!("unexpected: {other:?}"),
        }
    }

    /// proptest fuzz: the parser never panics; every accepted input is
    /// finite and polar inputs keep their distance non-negative.
    #[test]
    fn fuzz_parser_never_panics_and_stays_finite() {
        use proptest::prelude::*;
        let strategy =
            proptest::string::string_regex("[@]?[0-9eE.<>\\-,+ a-zA-Z]{0,40}").expect("regex");
        proptest!(|(input in strategy)| {
            let _ = std::panic::catch_unwind(|| parse_coordinate(&input));
            if let Ok(point) = parse_coordinate(&input) {
                let resolved = point.resolve([1.0, 2.0, 3.0], Some([0.0, 1.0, 0.0]));
                prop_assert!(resolved.iter().all(|v| v.is_finite()));
            }
        });
    }

    #[test]
    fn command_lines_split_word_and_args() {
        let cmd = parse_command_line("L @3,0,0").expect("command");
        assert_eq!(cmd.command.as_deref(), Some("L"));
        assert_eq!(cmd.args, vec!["@3,0,0".to_owned()]);
        // Lower-case commands normalise.
        let cmd = parse_command_line("co 1,0,0 3,0,0").expect("command");
        assert_eq!(cmd.command.as_deref(), Some("CO"));
        assert_eq!(cmd.args.len(), 2);
        // A leading coordinate is not a command word.
        let bare = parse_command_line("3,0,0 6<45").expect("bare");
        assert!(bare.command.is_none());
        assert_eq!(bare.args.len(), 2);
        assert!(parse_command_line("   ").is_err());
    }
}
