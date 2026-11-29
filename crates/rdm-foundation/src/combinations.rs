//! GEO Design Approach 1 combinations for footings (M16.18).
//!
//! Re-exports the DA1 sets of [`rdm_eurocode::en1990`] and folds the footing
//! load table into the four design combinations:
//!
//! * `ULS-GEO-C1` = A1(1.35 G / 1.0 G_inf / 1.5 Q) + M1(1.0) + R1(1.0),
//! * `ULS-GEO-C2` = A2(1.0 G / 1.3 Q) + M2(1.25 tan phi' / 1.25 c' / 1.4 cu) + R1(1.0),
//! * `SLS-CHAR`   = 1.0 G + 1.0 Q (EN 1990 expression 6.14b),
//! * `SLS-QP`     = 1.0 G + psi2 Q (EN 1990 expression 6.16b).
//!
//! Uplift (negative permanent `v`) is factored with `gamma_G,inf` on the
//! vertical resultant only, as an indicative convention documented on
//! [`footing_combinations`].

pub use rdm_eurocode::en1990::{GeoDa1Combination, GeoNationalAnnex, geo_da1_combinations};
use serde::{Deserialize, Serialize};

/// Default quasi-permanent factor `psi2` for office imposed loads (cat. B).
pub const DEFAULT_PSI2: f64 = 0.3;

/// Nature of a footing load-table entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LoadKind {
    /// Permanent action (factored with `gamma_G` in ULS sets).
    Permanent,
    /// Variable action (factored with `gamma_Q`, `psi2` in SLS-QP).
    Variable,
}

/// Kind of footing design combination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FootingCombinationKind {
    /// Ultimate GEO set C1 (A1 + M1 + R1).
    UlsGeoC1,
    /// Ultimate GEO set C2 (A2 + M2 + R1).
    UlsGeoC2,
    /// Serviceability, characteristic combination (6.14b).
    SlsCharacteristic,
    /// Serviceability, quasi-permanent combination (6.16b).
    SlsQuasiPermanent,
}

impl FootingCombinationKind {
    /// Short code used in reports and pills.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::UlsGeoC1 => "ULS-GEO-C1",
            Self::UlsGeoC2 => "ULS-GEO-C2",
            Self::SlsCharacteristic => "SLS-CHAR",
            Self::SlsQuasiPermanent => "SLS-QP",
        }
    }

    /// True for the two ultimate GEO sets.
    #[must_use]
    pub fn is_uls(self) -> bool {
        matches!(self, Self::UlsGeoC1 | Self::UlsGeoC2)
    }
}

/// Resultant actions at the foundation base for one combination.
///
/// `v` is positive downward [`kN`]; `hx` / `hy` are horizontal shears along
/// the `B` / `L` axes [`kN`]; `mx` / `my` are base moments about the `B` /
/// `L` axes [`kN·m`] (they generate `e_L` / `e_B` respectively).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BaseActions {
    /// Vertical resultant [`kN`] (positive downward).
    pub v_kn: f64,
    /// Horizontal shear along `B` [`kN`].
    pub hx_kn: f64,
    /// Horizontal shear along `L` [`kN`].
    pub hy_kn: f64,
    /// Moment about the `B` axis [`kN·m`] (eccentricity along `L`).
    pub mx_knm: f64,
    /// Moment about the `L` axis [`kN·m`] (eccentricity along `B`).
    pub my_knm: f64,
}

impl BaseActions {
    /// Total horizontal shear magnitude [`kN`].
    #[must_use]
    pub fn h_kn(&self) -> f64 {
        self.hx_kn.hypot(self.hy_kn)
    }
}

/// One footing design combination with its material factors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FootingCombination {
    /// Which of the four combinations this is.
    pub kind: FootingCombinationKind,
    /// Human-readable factor label, e.g. `C1: 1.35G + 1.50Q`.
    pub label: String,
    /// Factored base actions.
    pub actions: BaseActions,
    /// Material factor applied to `tan phi'` (M1 for C1 & SLS, M2 for C2).
    pub gamma_phi: f64,
    /// Material factor applied to `c'`.
    pub gamma_cprime: f64,
    /// Material factor applied to `cu`.
    pub gamma_cu: f64,
}

/// Characteristic action groups of a footing (resultants of the load table).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CharacteristicActions {
    /// Sum of downward permanent actions [`kN`] (negative `v` excluded).
    pub g_sup_kn: f64,
    /// Magnitude of permanent uplift (negative permanent `v`) [`kN`].
    pub g_inf_kn: f64,
    /// Sum of variable actions [`kN`] (positive downward).
    pub q_kn: f64,
    /// Permanent horizontal shears `(hx, hy)` [`kN`].
    pub g_h_kn: (f64, f64),
    /// Variable horizontal shears `(hx, hy)` [`kN`].
    pub q_h_kn: (f64, f64),
    /// Permanent base moments `(mx, my)` [`kN·m`].
    pub g_m_knm: (f64, f64),
    /// Variable base moments `(mx, my)` [`kN·m`].
    pub q_m_knm: (f64, f64),
}

impl CharacteristicActions {
    /// Folds the footing load table: positive `v` joins `g_sup` / `q`,
    /// negative permanent `v` (uplift) joins `g_inf` by magnitude. Entries
    /// are `(v_kn, is_permanent, hx_kn, hy_kn, mx_knm, my_knm)`.
    #[must_use]
    pub fn from_entries(entries: &[(f64, bool, f64, f64, f64, f64)]) -> Self {
        // (v, is_permanent, hx, hy, mx, my) per entry.
        let mut acc = Self {
            g_sup_kn: 0.0,
            g_inf_kn: 0.0,
            q_kn: 0.0,
            g_h_kn: (0.0, 0.0),
            q_h_kn: (0.0, 0.0),
            g_m_knm: (0.0, 0.0),
            q_m_knm: (0.0, 0.0),
        };
        for &(v, permanent, hx, hy, mx, my) in entries {
            if permanent {
                if v >= 0.0 {
                    acc.g_sup_kn += v;
                } else {
                    acc.g_inf_kn += -v;
                }
                acc.g_h_kn.0 += hx;
                acc.g_h_kn.1 += hy;
                acc.g_m_knm.0 += mx;
                acc.g_m_knm.1 += my;
            } else {
                acc.q_kn += v;
                acc.q_h_kn.0 += hx;
                acc.q_h_kn.1 += hy;
                acc.q_m_knm.0 += mx;
                acc.q_m_knm.1 += my;
            }
        }
        acc
    }
}

/// Builds the four footing combinations from the characteristic groups.
///
/// Convention (indicative): the permanent uplift magnitude is factored with
/// `gamma_G,inf` and subtracted from the vertical resultant only; permanent
/// shears and moments follow `gamma_G,sup` in both GEO sets, variable ones
/// follow `gamma_Q` (1.5 in C1, 1.3 in C2). SLS combinations use unit
/// factors, with `psi2` applied to variable shears and moments in SLS-QP.
#[must_use]
pub fn footing_combinations(
    char_actions: &CharacteristicActions,
    psi2: f64,
    annex: GeoNationalAnnex,
) -> Vec<FootingCombination> {
    let g = char_actions;
    let (c1, c2) = geo_da1_combinations(annex, g.g_sup_kn, g.g_inf_kn, g.q_kn);
    let scaled = |perm_f: f64, upl_f: f64, var_f: f64| -> BaseActions {
        BaseActions {
            v_kn: perm_f * g.g_sup_kn - upl_f * g.g_inf_kn + var_f * g.q_kn,
            hx_kn: perm_f * g.g_h_kn.0 + var_f * g.q_h_kn.0,
            hy_kn: perm_f * g.g_h_kn.1 + var_f * g.q_h_kn.1,
            mx_knm: perm_f * g.g_m_knm.0 + var_f * g.q_m_knm.0,
            my_knm: perm_f * g.g_m_knm.1 + var_f * g.q_m_knm.1,
        }
    };
    vec![
        FootingCombination {
            kind: FootingCombinationKind::UlsGeoC1,
            label: c1.label(),
            actions: scaled(c1.gamma_g_sup, c1.gamma_g_inf, c1.gamma_q),
            gamma_phi: c1.gamma_phi,
            gamma_cprime: c1.gamma_cprime,
            gamma_cu: c1.gamma_cu,
        },
        FootingCombination {
            kind: FootingCombinationKind::UlsGeoC2,
            label: c2.label(),
            actions: scaled(c2.gamma_g_sup, c2.gamma_g_inf, c2.gamma_q),
            gamma_phi: c2.gamma_phi,
            gamma_cprime: c2.gamma_cprime,
            gamma_cu: c2.gamma_cu,
        },
        FootingCombination {
            kind: FootingCombinationKind::SlsCharacteristic,
            label: "SLS-CHAR: 1.00G + 1.00Q".to_owned(),
            actions: scaled(1.0, 1.0, 1.0),
            gamma_phi: 1.0,
            gamma_cprime: 1.0,
            gamma_cu: 1.0,
        },
        FootingCombination {
            kind: FootingCombinationKind::SlsQuasiPermanent,
            label: format!("SLS-QP: 1.00G + {psi2:.2}Q"),
            actions: scaled(1.0, 1.0, psi2),
            gamma_phi: 1.0,
            gamma_cprime: 1.0,
            gamma_cu: 1.0,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    /// Canonical GEO example: 1000 kN permanent + 300 kN variable gives
    /// V1 = 1800 kN and V2 = 1390 kN; the SLS combinations stay unfactored.
    #[test]
    fn da1_sets_and_sls_scale_canonical_loads() {
        let entries = [
            (1000.0, true, 0.0, 0.0, 0.0, 0.0),
            (300.0, false, 0.0, 0.0, 0.0, 0.0),
        ];
        let char_actions = CharacteristicActions::from_entries(&entries);
        assert_abs_diff_eq!(char_actions.g_sup_kn, 1000.0, epsilon = 1e-12);
        assert_abs_diff_eq!(char_actions.q_kn, 300.0, epsilon = 1e-12);
        let combos = footing_combinations(&char_actions, 0.3, GeoNationalAnnex::default());
        assert_eq!(combos.len(), 4);
        assert_abs_diff_eq!(combos[0].actions.v_kn, 1800.0, epsilon = 1e-9);
        assert_abs_diff_eq!(combos[1].actions.v_kn, 1390.0, epsilon = 1e-9);
        assert_abs_diff_eq!(combos[2].actions.v_kn, 1300.0, epsilon = 1e-9);
        assert_abs_diff_eq!(combos[3].actions.v_kn, 1090.0, epsilon = 1e-9);
        assert!(combos[0].kind.is_uls());
        assert!(!combos[2].kind.is_uls());
        assert_eq!(combos[0].kind.code(), "ULS-GEO-C1");
        assert_eq!(combos[3].kind.code(), "SLS-QP");
    }

    /// Shears and moments ride the action factors of their set: 1.35/1.5 in
    /// C1 and 1.0/1.3 in C2.
    #[test]
    fn horizontal_and_moment_scaling_per_set() {
        let entries = [
            (1000.0, true, 10.0, 0.0, 0.0, 50.0),
            (300.0, false, 5.0, 0.0, 0.0, 10.0),
        ];
        let char_actions = CharacteristicActions::from_entries(&entries);
        let combos = footing_combinations(&char_actions, 0.3, GeoNationalAnnex::default());
        let c1 = &combos[0];
        assert_abs_diff_eq!(c1.actions.hx_kn, 1.35 * 10.0 + 1.5 * 5.0, epsilon = 1e-9);
        assert_abs_diff_eq!(c1.actions.my_knm, 1.35 * 50.0 + 1.5 * 10.0, epsilon = 1e-9);
        let c2 = &combos[1];
        assert_abs_diff_eq!(c2.actions.hx_kn, 10.0 + 1.3 * 5.0, epsilon = 1e-9);
        assert_abs_diff_eq!(c2.actions.my_knm, 50.0 + 1.3 * 10.0, epsilon = 1e-9);
        // Material factors ride the M sets.
        assert_abs_diff_eq!(c1.gamma_phi, 1.0, epsilon = 1e-15);
        assert_abs_diff_eq!(c2.gamma_cu, 1.4, epsilon = 1e-15);
    }

    /// Permanent uplift is subtracted with `gamma_G,inf` on the vertical only.
    #[test]
    fn permanent_uplift_uses_favourable_factor() {
        let entries = [
            (1000.0, true, 0.0, 0.0, 0.0, 0.0),
            (-100.0, true, 0.0, 0.0, 0.0, 0.0),
            (300.0, false, 0.0, 0.0, 0.0, 0.0),
        ];
        let char_actions = CharacteristicActions::from_entries(&entries);
        assert_abs_diff_eq!(char_actions.g_inf_kn, 100.0, epsilon = 1e-12);
        let combos = footing_combinations(&char_actions, 0.3, GeoNationalAnnex::default());
        assert_abs_diff_eq!(combos[0].actions.v_kn, 1800.0 - 100.0, epsilon = 1e-9);
        assert_abs_diff_eq!(combos[1].actions.v_kn, 1390.0 - 100.0, epsilon = 1e-9);
    }

    /// SLS-QP scales the variable part with `psi2` (default 0.3 here).
    #[test]
    fn quasi_permanent_applies_psi2_to_variables() {
        let entries = [
            (800.0, true, 0.0, 0.0, 0.0, 40.0),
            (400.0, false, 20.0, 0.0, 0.0, 10.0),
        ];
        let char_actions = CharacteristicActions::from_entries(&entries);
        let combos = footing_combinations(&char_actions, DEFAULT_PSI2, GeoNationalAnnex::default());
        let qp = &combos[3];
        assert_abs_diff_eq!(qp.actions.v_kn, 800.0 + 0.3 * 400.0, epsilon = 1e-9);
        assert_abs_diff_eq!(qp.actions.hx_kn, 0.3 * 20.0, epsilon = 1e-9);
        assert_abs_diff_eq!(qp.actions.my_knm, 40.0 + 0.3 * 10.0, epsilon = 1e-9);
    }
}
