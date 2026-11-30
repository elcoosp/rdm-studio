//! M19.03 / M19.20 — member hinge definitions on the `.rdm` v3 model.
//!
//! A [`MemberHinge`] declares a nonlinear plastic hinge at one end (or
//! interior position) of a member: the uniaxial action it acts on, its
//! yield strength and its plastic rotation/extension capacity. The v3
//! schema carries the definitions (empty default); the pushover engine
//! condenses them onto the sparse DOF map of the member (M19.20 — the
//! hinge DOFs are statically condensed out of the sparse stiffness and
//! reintegrated as nonlinear end actions, the M14.31 algorithm on the
//! sparse storage).

use serde::{Deserialize, Serialize};

/// Uniaxial action a member hinge monitors (the condensed DOF).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HingeKind {
    /// Bending about the member local `y` axis (moment hinge, `N·m`).
    #[serde(rename = "moment_y")]
    MomentY,
    /// Bending about the member local `z` axis (moment hinge, `N·m`).
    #[serde(rename = "moment_z")]
    MomentZ,
    /// Axial force hinge (`N`, tension positive).
    #[serde(rename = "axial")]
    Axial,
    /// Shear along the member local `y` axis (`N`).
    #[serde(rename = "shear_y")]
    ShearY,
    /// Shear along the member local `z` axis (`N`).
    #[serde(rename = "shear_z")]
    ShearZ,
}

impl HingeKind {
    /// Whether the hinge acts on a rotational (moment) DOF.
    #[must_use]
    pub const fn is_rotational(self) -> bool {
        matches!(self, Self::MomentY | Self::MomentZ)
    }

    /// SI unit of the yield / capacity pair (`N·m`, `N` or `rad`/`m`).
    #[must_use]
    pub const fn action_unit(self) -> &'static str {
        match self {
            Self::MomentY | Self::MomentZ => "N.m",
            Self::Axial | Self::ShearY | Self::ShearZ => "N",
        }
    }
}

/// Plastic hinge attached to one member (v3 schema, `structure.hinges`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemberHinge {
    /// Stable hinge id (monotonic `next_ids.hinge` arena in v3).
    pub id: u32,
    /// Member (`beam.id`) carrying the hinge.
    pub member_id: u32,
    /// Position along the span in `[0, 1]` (`0` = `n1` end, `1` = `n2`).
    pub position_ratio: f64,
    /// Condensed uniaxial action.
    pub kind: HingeKind,
    /// Yield strength of the hinge (`N·m` for moment hinges, `N` for
    /// force hinges; positive magnitude, sign handled by the engine).
    pub yield_strength: f64,
    /// Plastic capacity beyond yield (rad for rotational hinges, m for
    /// translational hinges) — the ultimate deformation the hinge may
    /// sustain before the member is flagged as failed.
    pub plastic_capacity: f64,
}

/// Validation issues of the hinge set (model-level, pedagogical).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum HingeError {
    /// The hinge position is outside `[0, 1]`.
    #[error("hinge {hinge_id}: position_ratio {ratio} outside [0, 1]")]
    PositionOutsideSpan {
        /// Offending hinge id.
        hinge_id: u32,
        /// The invalid ratio.
        ratio: f64,
    },
    /// The hinge references an unknown member.
    #[error("hinge {hinge_id}: unknown member {member_id}")]
    UnknownMember {
        /// Offending hinge id.
        hinge_id: u32,
        /// The missing member id.
        member_id: u32,
    },
    /// The yield strength or capacity is not a positive finite value.
    #[error("hinge {hinge_id}: yield_strength and plastic_capacity must be positive")]
    NonPositiveStrength {
        /// Offending hinge id.
        hinge_id: u32,
    },
}

impl MemberHinge {
    /// Validates one hinge against the member id set.
    ///
    /// # Errors
    ///
    /// Returns a [`HingeError`] with the pedagogical message when the
    /// definition is inconsistent (unknown member, position out of span,
    /// non-positive strengths).
    pub fn validate(&self, member_ids: &[u32]) -> Result<(), HingeError> {
        if !member_ids.contains(&self.member_id) {
            return Err(HingeError::UnknownMember {
                hinge_id: self.id,
                member_id: self.member_id,
            });
        }
        if !(0.0..=1.0).contains(&self.position_ratio) || self.position_ratio.is_nan() {
            return Err(HingeError::PositionOutsideSpan {
                hinge_id: self.id,
                ratio: self.position_ratio,
            });
        }
        if self.yield_strength <= 0.0
            || !self.yield_strength.is_finite()
            || self.plastic_capacity <= 0.0
            || !self.plastic_capacity.is_finite()
        {
            return Err(HingeError::NonPositiveStrength { hinge_id: self.id });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hinge_validation_rejects_bad_definitions() {
        let hinge = MemberHinge {
            id: 1,
            member_id: 5,
            position_ratio: 0.5,
            kind: HingeKind::MomentZ,
            yield_strength: 1.0e4,
            plastic_capacity: 0.02,
        };
        assert!(hinge.validate(&[5]).is_ok());
        assert!(matches!(
            hinge.validate(&[6]),
            Err(HingeError::UnknownMember {
                hinge_id: 1,
                member_id: 5
            })
        ));
        let outside = MemberHinge {
            position_ratio: 1.2,
            ..hinge
        };
        assert!(matches!(
            outside.validate(&[5]),
            Err(HingeError::PositionOutsideSpan { ratio, .. }) if (ratio - 1.2).abs() < 1e-15
        ));
        let weak = MemberHinge {
            yield_strength: 0.0,
            ..hinge
        };
        assert!(matches!(
            weak.validate(&[5]),
            Err(HingeError::NonPositiveStrength { hinge_id: 1 })
        ));
    }

    #[test]
    fn hinge_kind_units_and_rotational_flag() {
        assert!(HingeKind::MomentY.is_rotational());
        assert!(!HingeKind::Axial.is_rotational());
        assert_eq!(HingeKind::MomentZ.action_unit(), "N.m");
        assert_eq!(HingeKind::ShearZ.action_unit(), "N");
    }
}
