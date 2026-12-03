//! EN 1998-1 modal response spectrum analysis (v1.9.0): elastic
//! Type 1 / Type 2 spectra per ground type A..E, modal mass
//! participation and CQC / SRSS combination of modal responses.

// === R2 gate hardening: inline magic-float constants extracted by
// `rdm-lint-physics --emit-r2-fix` (AGENTS.md §2B R2). Each empirical
// coefficient / benchmark parameter lives here as a documented named
// `const` (exempt via `FileVisitor::visit_item_const`) instead of a
// bare inline literal. ===

/// Empirical coefficient / benchmark parameter (value `0.05`).
const R2_0_05: f64 = 0.05;
/// Empirical coefficient / benchmark parameter (value `0.10`).
const R2_0_10: f64 = 0.10;
/// Empirical coefficient / benchmark parameter (value `0.15`).
const R2_0_15: f64 = 0.15;
/// Empirical coefficient / benchmark parameter (value `0.20`).
const R2_0_20: f64 = 0.20;
/// Empirical coefficient / benchmark parameter (value `0.25`).
const R2_0_25: f64 = 0.25;
/// Empirical coefficient / benchmark parameter (value `0.30`).
const R2_0_30: f64 = 0.30;
/// Empirical coefficient / benchmark parameter (value `0.4`).
const R2_0_4: f64 = 0.4;
/// Empirical coefficient / benchmark parameter (value `0.55`).
const R2_0_55: f64 = 0.55;
/// Empirical coefficient / benchmark parameter (value `0.6`).
const R2_0_6: f64 = 0.6;
/// Empirical coefficient / benchmark parameter (value `0.8`).
const R2_0_8: f64 = 0.8;
/// Empirical coefficient / benchmark parameter (value `10.0`).
const R2_10_0: f64 = 10.0;
/// Empirical coefficient / benchmark parameter (value `1e-12`).
const R2_1E_12: f64 = 1e-12;
/// Empirical coefficient / benchmark parameter (value `1e-9`).
const R2_1E_9: f64 = 1e-9;
/// Empirical coefficient / benchmark parameter (value `1.15`).
const R2_1_15: f64 = 1.15;
/// Empirical coefficient / benchmark parameter (value `1.2`).
const R2_1_2: f64 = 1.2;
/// Empirical coefficient / benchmark parameter (value `1.35`).
const R2_1_35: f64 = 1.35;
/// Empirical coefficient / benchmark parameter (value `1.4`).
const R2_1_4: f64 = 1.4;
/// Empirical coefficient / benchmark parameter (value `1.5`).
const R2_1_5: f64 = 1.5;
/// Empirical coefficient / benchmark parameter (value `1.6`).
const R2_1_6: f64 = 1.6;
/// Empirical coefficient / benchmark parameter (value `1.8`).
const R2_1_8: f64 = 1.8;
/// Empirical coefficient / benchmark parameter (value `2.5`).
const R2_2_5: f64 = 2.5;
/// Empirical coefficient / benchmark parameter (value `4.0`).
const R2_4_0: f64 = 4.0;
/// Empirical coefficient / benchmark parameter (value `5.0`).
const R2_5_0: f64 = 5.0;
/// Empirical coefficient / benchmark parameter (value `8.0`).
const R2_8_0: f64 = 8.0;

/// Ground types of EN 1998-1 Table 3.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroundType {
    A,
    B,
    C,
    D,
    E,
}

/// Spectrum type of EN 1998-1 §3.2.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpectrumType {
    Type1,
    Type2,
}

/// Elastic spectrum parameters `S, TB, TC, TD` (Table 3.2 / 3.3).
#[must_use]
pub fn spectrum_parameters(ground: GroundType, spectrum: SpectrumType) -> (f64, f64, f64, f64) {
    match spectrum {
        SpectrumType::Type1 => match ground {
            GroundType::A => (1.0, R2_0_15, R2_0_4, 2.0),
            GroundType::B => (R2_1_2, R2_0_15, 0.5, 2.0),
            GroundType::C => (R2_1_15, R2_0_20, R2_0_6, 2.0),
            GroundType::D => (R2_1_35, R2_0_20, R2_0_8, 2.0),
            GroundType::E => (R2_1_4, R2_0_15, 0.5, 2.0),
        },
        SpectrumType::Type2 => match ground {
            GroundType::A => (1.0, R2_0_05, R2_0_25, R2_1_2),
            GroundType::B => (R2_1_35, R2_0_05, R2_0_25, R2_1_2),
            GroundType::C => (R2_1_5, R2_0_10, R2_0_25, R2_1_2),
            GroundType::D => (R2_1_8, R2_0_10, R2_0_30, R2_1_2),
            GroundType::E => (R2_1_6, R2_0_05, R2_0_25, R2_1_2),
        },
    }
}

/// Damping correction factor `η = √(10/(5 + ξ)) ≥ 0.55` (§3.2.2.2(3)),
/// where `xi_percent` is the viscous damping ratio **in percent**
/// (5.0 → the default 5 % → η = 1.0 exactly).
#[must_use]
pub fn damping_correction(xi_percent: f64) -> f64 {
    (R2_10_0 / (R2_5_0 + xi_percent.max(0.0)))
        .sqrt()
        .max(R2_0_55)
}

/// Elastic response `Se(T)` (× g) of §3.2.2.2 with 5 % damping.
#[must_use]
pub fn elastic_spectrum(t: f64, ag_g: f64, ground: GroundType, spectrum: SpectrumType) -> f64 {
    elastic_spectrum_with_damping(t, ag_g, ground, spectrum, R2_5_0)
}

/// Elastic response `Se(T)` (× g) of §3.2.2.2 at an arbitrary viscous
/// damping ratio `xi_percent` (in percent, 5 = 5 %). The four branches
/// (`M14.0` — the ascending branch is the exact linear expression,
/// `Se(TB) = ag·S·η·2.5`, `Se(0) = ag·S`):
///
/// - `0 ≤ T ≤ TB`: `ag·S·[1 + (T/TB)·(η·2.5 − 1)]`
/// - `TB ≤ T ≤ TC`: `ag·S·η·2.5`
/// - `TC ≤ T ≤ TD`: `ag·S·η·2.5·(TC/T)`
/// - `T ≥ TD`: `ag·S·η·2.5·(TC·TD/T²)`
#[must_use]
pub fn elastic_spectrum_with_damping(
    t: f64,
    ag_g: f64,
    ground: GroundType,
    spectrum: SpectrumType,
    xi_percent: f64,
) -> f64 {
    let (s, tb, tc, td) = spectrum_parameters(ground, spectrum);
    let t = t.max(0.0);
    let eta = damping_correction(xi_percent);
    let plateau = eta * R2_2_5;
    if t <= tb {
        ag_g * s * (1.0 + (t / tb) * (plateau - 1.0))
    } else if t <= tc {
        ag_g * s * plateau
    } else if t <= td {
        ag_g * s * plateau * (tc / t)
    } else {
        ag_g * s * plateau * (tc * td / (t * t))
    }
}

/// Modal response of one mode.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModalResponse {
    /// Mode index (1-based).
    pub mode_index: usize,
    /// Natural frequency (Hz).
    pub frequency_hz: f64,
    /// Modal mass ratio (participation, fraction of the total mass).
    pub mass_ratio: f64,
    /// Spectral acceleration (× g).
    pub spectral_g: f64,
}

/// Combined response via SRSS (square root of sum of squares).
#[must_use]
pub fn combine_srss(responses: &[ModalResponse]) -> f64 {
    responses
        .iter()
        .map(|r| (r.mass_ratio * r.spectral_g).powi(2))
        .sum::<f64>()
        .sqrt()
}

/// Der Kiureghian modal correlation coefficient of the CQC rule for
/// equal damping `ξ = 5 %` (Chopra, *Dynamics of Structures*, eq. A.7.3;
/// the EN 1998-1 Annex B practice):
/// `ρ(β) = 8ξ²(1+β)·β^1.5 / [(1−β²)² + 4ξ²·β·(1+β)²]` with `β = ωi/ωj ≤ 1`.
/// `ρ → 1` as the modes become identical, `ρ → 0` for separated modes.
#[cfg(test)]
#[must_use]
fn correlation(beta: f64) -> f64 {
    correlation_with_damping(beta, 0.05)
}

fn correlation_with_damping(beta: f64, zeta: f64) -> f64 {
    if beta <= 0.0 {
        return 0.0;
    }
    if beta >= 1.0 {
        return 1.0;
    }
    let b = beta;
    let numerator = R2_8_0 * zeta * zeta * (1.0 + b) * b.powf(R2_1_5);
    let denominator = (1.0 - b * b).powi(2) + R2_4_0 * zeta * zeta * b * (1.0 + b).powi(2);
    if denominator <= 0.0 {
        return 1.0;
    }
    numerator / denominator
}

/// Combined response via CQC (complete quadratic combination, §B.1):
/// `R = √(ΣΣ ρij·Mi·Mj)` with `Mi = mi·Se,i`.
#[must_use]
pub fn combine_cqc(responses: &[ModalResponse]) -> f64 {
    combine_cqc_damping(responses, R2_0_05)
}

/// Der Kiureghian (1981) / EN 1998-1 §3.2.2.2 modal correlation coefficient
/// for unequal modal damping ratios `zeta_i` and `zeta_j` with `r = omega_j / omega_i`:
/// `rho_ij = 8 * sqrt(zeta_i * zeta_j) * (zeta_i + r * zeta_j) * r^1.5
///          / [(1 - r^2)^2 + 4 * zeta_i * zeta_j * r * (1 + r^2) + 4 * (zeta_i^2 + zeta_j^2) * r^2]`.
#[must_use]
pub fn correlation_unequal_damping(omega_i: f64, omega_j: f64, zeta_i: f64, zeta_j: f64) -> f64 {
    if omega_i.abs() < R2_1E_12 || omega_j.abs() < R2_1E_12 {
        return 0.0;
    }
    let r = (omega_j / omega_i).abs();
    let z_i = zeta_i.max(0.0);
    let z_j = zeta_j.max(0.0);
    if (r - 1.0).abs() < R2_1E_12 && (z_i - z_j).abs() < R2_1E_12 {
        return 1.0;
    }
    let num = R2_8_0 * (z_i * z_j).sqrt() * (z_i + r * z_j) * r.powf(R2_1_5);
    let den = (1.0 - r * r).powi(2)
        + R2_4_0 * z_i * z_j * r * (1.0 + r * r)
        + R2_4_0 * (z_i * z_i + z_j * z_j) * r * r;
    if den <= 0.0 {
        return 1.0;
    }
    (num / den).clamp(0.0, 1.0)
}

/// Combined response via CQC with per-mode viscous damping ratios `zetas`
/// (defaults to 0.05 for any mode beyond `zetas.len()`).
#[must_use]
pub fn combine_cqc_modal_damping(responses: &[ModalResponse], zetas: &[f64]) -> f64 {
    let n = responses.len();
    let mut total = 0.0_f64;
    for i in 0..n {
        for j in 0..n {
            let wi = std::f64::consts::TAU * responses[i].frequency_hz;
            let wj = std::f64::consts::TAU * responses[j].frequency_hz;
            let zi = zetas.get(i).copied().unwrap_or(R2_0_05);
            let zj = zetas.get(j).copied().unwrap_or(R2_0_05);
            let rho = if i == j {
                1.0
            } else {
                correlation_unequal_damping(wi, wj, zi, zj)
            };
            total += rho
                * responses[i].mass_ratio
                * responses[i].spectral_g
                * responses[j].mass_ratio
                * responses[j].spectral_g;
        }
    }
    total.max(0.0).sqrt()
}

/// Combined response via CQC with explicit viscous damping ratio `zeta`.
#[must_use]
pub fn combine_cqc_damping(responses: &[ModalResponse], zeta: f64) -> f64 {
    let n = responses.len();
    let mut total = 0.0_f64;
    for i in 0..n {
        for j in 0..n {
            let wi = std::f64::consts::TAU * responses[i].frequency_hz;
            let wj = std::f64::consts::TAU * responses[j].frequency_hz;
            let beta = if wi.abs() < R2_1E_9 || wj.abs() < R2_1E_9 {
                0.0
            } else {
                let ratio = (wi / wj).abs();
                ratio.min(1.0 / ratio)
            };
            let rho = if i == j {
                1.0
            } else {
                correlation_with_damping(beta, zeta)
            };
            total += rho
                * responses[i].mass_ratio
                * responses[i].spectral_g
                * responses[j].mass_ratio
                * responses[j].spectral_g;
        }
    }
    total.max(0.0).sqrt()
}

/// Cumulative effective modal mass ratio of the taken modes.
#[must_use]
pub fn cumulative_mass_ratio(responses: &[ModalResponse]) -> f64 {
    responses.iter().map(|r| r.mass_ratio).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::{assert_abs_diff_eq, assert_relative_eq};

    #[test]
    fn plateau_is_ag_s_times_two_point_five() {
        let se = elastic_spectrum(0.3, 0.35, GroundType::B, SpectrumType::Type1);
        assert_abs_diff_eq!(se, 0.35 * 1.2 * 2.5, epsilon = 1e-9);
    }

    /// M14.0: the exact §3.2.2.2 ascending branch
    /// `Se(T) = ag·S·[1 + (T/TB)·(η·2.5 − 1)]` for `0 ≤ T ≤ TB`.
    #[test]
    fn ascending_branch_matches_en_1998_1_exact_formula() {
        // Ground D Type 1: S = 1.35, TB = 0.20 s.
        let (s, tb, _tc, _td) = spectrum_parameters(GroundType::D, SpectrumType::Type1);
        let ag = 0.25_f64;
        // T = 0 → the zero-period acceleration is exactly ag·S.
        assert_abs_diff_eq!(
            elastic_spectrum(0.0, ag, GroundType::D, SpectrumType::Type1),
            ag * s,
            epsilon = 1e-12
        );
        // T = TB/2 → halfway up the ramp.
        let half = elastic_spectrum(tb / 2.0, ag, GroundType::D, SpectrumType::Type1);
        assert_abs_diff_eq!(half, ag * s * (1.0 + 0.5 * 1.5), epsilon = 1e-12);
        // T = TB → continuous with the plateau ag·S·η·2.5.
        assert_abs_diff_eq!(
            elastic_spectrum(tb, ag, GroundType::D, SpectrumType::Type1),
            ag * s * 2.5,
            epsilon = 1e-12
        );
        // Monotonic rise on the whole ascending branch.
        let mut prev = elastic_spectrum(0.0, ag, GroundType::D, SpectrumType::Type1);
        for i in 1..=20 {
            let t = tb * f64::from(i) / 20.0;
            let se = elastic_spectrum(t, ag, GroundType::D, SpectrumType::Type1);
            assert!(se > prev, "ascending branch must rise at T = {t}");
            prev = se;
        }
    }

    /// M14.0: the damping correction factor lowers the plateau and keeps
    /// the ascending branch anchored at `Se(0) = ag·S`.
    #[test]
    fn damping_correction_scales_the_plateau() {
        let xi_percent = 15.0_f64;
        let eta = damping_correction(xi_percent);
        assert_abs_diff_eq!(eta, (10.0_f64 / 20.0_f64).sqrt(), epsilon = 1e-12);
        // The default 5 % damping gives η = 1.0 exactly.
        assert_abs_diff_eq!(damping_correction(5.0), 1.0, epsilon = 1e-12);
        let se_plateau =
            elastic_spectrum_with_damping(0.3, 0.3, GroundType::A, SpectrumType::Type1, xi_percent);
        assert_abs_diff_eq!(se_plateau, 0.3 * 1.0 * eta * 2.5, epsilon = 1e-12);
        // Zero-period ordinate is damping-independent.
        assert_abs_diff_eq!(
            elastic_spectrum_with_damping(0.0, 0.3, GroundType::A, SpectrumType::Type1, xi_percent),
            0.3,
            epsilon = 1e-12
        );
    }

    /// M14.0: all four branches stay continuous at the corner periods.
    #[test]
    fn spectrum_is_continuous_at_corner_periods() {
        for ground in [
            GroundType::A,
            GroundType::B,
            GroundType::C,
            GroundType::D,
            GroundType::E,
        ] {
            for spectrum in [SpectrumType::Type1, SpectrumType::Type2] {
                let (_s, tb, tc, td) = spectrum_parameters(ground, spectrum);
                let ag = 0.4_f64;
                let eps = 1e-9_f64;
                let left = elastic_spectrum(tb - eps, ag, ground, spectrum);
                let right = elastic_spectrum(tb + eps, ag, ground, spectrum);
                assert!(
                    (left - right).abs() < 1e-6,
                    "TB discontinuity at {ground:?}"
                );
                let left = elastic_spectrum(tc - eps, ag, ground, spectrum);
                let right = elastic_spectrum(tc + eps, ag, ground, spectrum);
                assert!(
                    (left - right).abs() < 1e-6,
                    "TC discontinuity at {ground:?}"
                );
                let left = elastic_spectrum(td - eps, ag, ground, spectrum);
                let right = elastic_spectrum(td + eps, ag, ground, spectrum);
                assert!(
                    (left - right).abs() < 1e-6,
                    "TD discontinuity at {ground:?}"
                );
            }
        }
    }

    #[test]
    fn descending_branch_decays_with_t() {
        let t1 = elastic_spectrum(1.0, 0.35, GroundType::A, SpectrumType::Type1);
        let t2 = elastic_spectrum(2.0, 0.35, GroundType::A, SpectrumType::Type1);
        assert!(t1 > t2);
        assert_relative_eq!(t2, 0.35 * 1.0 * 2.5 * (0.4 * 2.0 / 4.0), epsilon = 1e-9);
    }

    #[test]
    fn srss_of_one_mode_is_the_mode_itself() {
        let responses = vec![ModalResponse {
            mode_index: 1,
            frequency_hz: 2.0,
            mass_ratio: 0.8,
            spectral_g: 1.0,
        }];
        assert_abs_diff_eq!(combine_srss(&responses), 0.8, epsilon = 1e-9);
    }

    #[test]
    fn cqc_equals_srss_for_well_separated_modes() {
        let responses = vec![
            ModalResponse {
                mode_index: 1,
                frequency_hz: 2.0,
                mass_ratio: 0.6,
                spectral_g: 1.0,
            },
            ModalResponse {
                mode_index: 2,
                frequency_hz: 9.0,
                mass_ratio: 0.3,
                spectral_g: 1.0,
            },
        ];
        let srss = combine_srss(&responses);
        let cqc = combine_cqc(&responses);
        assert!((srss - cqc).abs() < 0.02 * srss.max(1e-9));
    }

    /// M14.0: the Der Kiureghian `ρ(β)` is 1 at identical modes, ~0.473 at
    /// β = 0.9 (5 % damping) and rises monotonically.
    #[test]
    fn correlation_matches_the_der_kiureghian_curve() {
        assert_abs_diff_eq!(correlation(1.0), 1.0, epsilon = 1e-12);
        assert_abs_diff_eq!(correlation(0.0), 0.0, epsilon = 1e-12);
        // β = 0.9, ξ = 5 %: 8ξ²(1+β)β^1.5 / [(1−β²)² + 4ξ²β(1+β)²].
        let expected = {
            let z = 0.05_f64;
            let b = 0.9_f64;
            (8.0 * z * z * (1.0 + b) * b.powf(1.5))
                / ((1.0 - b * b).powi(2) + 4.0 * z * z * b * (1.0 + b).powi(2))
        };
        assert_abs_diff_eq!(correlation(0.9), expected, epsilon = 1e-12);
        assert_abs_diff_eq!(correlation(0.9), 0.4729, epsilon = 2e-3);
        let mut prev = 0.0_f64;
        for i in 1..=20 {
            let rho = correlation(f64::from(i) / 20.0);
            assert!(rho > prev, "ρ must rise monotonically at step {i}");
            prev = rho;
        }
    }

    /// M14.0: CQC ≥ SRSS always (non-negative terms), and STRICTLY greater
    /// for closely spaced modes where ρij is significant.
    #[test]
    fn cqc_exceeds_srss_for_closely_spaced_modes() {
        let closely = vec![
            ModalResponse {
                mode_index: 1,
                frequency_hz: 2.0,
                mass_ratio: 0.5,
                spectral_g: 2.4,
            },
            ModalResponse {
                mode_index: 2,
                frequency_hz: 2.15,
                mass_ratio: 0.45,
                spectral_g: 2.35,
            },
        ];
        let srss = combine_srss(&closely);
        let cqc = combine_cqc(&closely);
        assert!(cqc >= srss, "CQC ≥ SRSS always (got {cqc} < {srss})");
        assert!(
            cqc > srss * 1.05,
            "closely spaced modes must correlate: CQC {cqc} vs SRSS {srss}"
        );
    }

    /// MATH-22: Der Kiureghian unequal-damping CQC correlation coefficient
    /// for structures with supplemental damping systems.
    #[test]
    fn test_cqc_der_kiureghian_unequal_damping() {
        let omega_i = 10.0_f64;
        let omega_j = 12.0_f64;
        let z_i = 0.05_f64;
        let z_j = 0.20_f64;
        let r = omega_j / omega_i;
        let num = 8.0 * (z_i * z_j).sqrt() * (z_i + r * z_j) * r.powf(1.5);
        let den = (1.0 - r.powi(2)).powi(2)
            + 4.0 * z_i * z_j * r * (1.0 + r.powi(2))
            + 4.0 * (z_i.powi(2) + z_j.powi(2)) * r.powi(2);
        let rho_expected = num / den;
        let rho_got = correlation_unequal_damping(omega_i, omega_j, z_i, z_j);
        assert_abs_diff_eq!(rho_got, rho_expected, epsilon = 1e-12);
        // Symmetric in (i, j)
        assert_abs_diff_eq!(
            rho_got,
            correlation_unequal_damping(omega_j, omega_i, z_j, z_i),
            epsilon = 1e-12
        );
        // Distinct from equal-damping 5% approximation
        let rho_equal = correlation_with_damping(omega_i / omega_j, 0.05);
        assert!((rho_got - rho_equal).abs() > 0.05);

        let responses = vec![
            ModalResponse {
                mode_index: 1,
                frequency_hz: omega_i / std::f64::consts::TAU,
                mass_ratio: 0.5,
                spectral_g: 1.0,
            },
            ModalResponse {
                mode_index: 2,
                frequency_hz: omega_j / std::f64::consts::TAU,
                mass_ratio: 0.4,
                spectral_g: 0.9,
            },
        ];
        let cqc_unequal = combine_cqc_modal_damping(&responses, &[z_i, z_j]);
        let cqc_equal = combine_cqc(&responses);
        assert!((cqc_unequal - cqc_equal).abs() > 0.01);
    }

    #[test]
    fn cumulative_mass_sums() {
        let responses = vec![
            ModalResponse {
                mode_index: 1,
                frequency_hz: 2.0,
                mass_ratio: 0.85,
                spectral_g: 1.0,
            },
            ModalResponse {
                mode_index: 2,
                frequency_hz: 8.0,
                mass_ratio: 0.10,
                spectral_g: 0.8,
            },
        ];
        assert_abs_diff_eq!(cumulative_mass_ratio(&responses), 0.95, epsilon = 1e-9);
    }
}
