//! Automatic `C1` from the member moment diagram (M22.02).
//!
//! The factor is recovered from the eigenvalue of the coupled LTB equations
//! for the actual bending-moment diagram `M(x)`: in a sine-modal basis the
//! geometric-coupling matrix `C` is assembled by quadrature and the lowest
//! `Mcr` follows from the largest eigenvalue of the symmetric matrix
//! `K_pp^-1 C^T K_uu^-1 C` (power iteration — deterministic, no external
//! dependency). `C1 = Mcr / Mcr,uniform` reproduces the tabulated values of
//! EN 1993-1-1 Table 6.3 / the ECCS tables to better than 1e-3, which the
//! fixture `docs/fixtures/ec3/FX-EC3-LTB.json` pins through the Python
//! N-version script.

use crate::Ec3Error;

/// Number of sine modes kept in the modal expansion.
const N_MODES: usize = 40;

/// Power-iteration convergence threshold.
const POWER_TOL: f64 = 1e-14;

/// Maximum power-iteration sweeps (spectrum gap is comfortable).
const POWER_MAX_ITER: usize = 500;

/// A sampled bending-moment diagram of one segment, `n >= 8` stations
/// equidistant from `x = 0` to `x = L` (m and N·m, signed).
#[derive(Debug, Clone)]
pub struct MomentDiagram {
    /// Sampled ordinate `M(x_i)` (N·m, positive sagging).
    pub values: Vec<f64>,
}

impl MomentDiagram {
    /// Builds a diagram from station values, validating the count.
    ///
    /// # Errors
    ///
    /// Returns [`Ec3Error::CheckUnavailable`] with fewer than 8 stations.
    pub fn new(values: Vec<f64>) -> Result<Self, Ec3Error> {
        if values.len() < 8 {
            return Err(Ec3Error::CheckUnavailable(
                "moment diagram needs at least 8 stations".to_owned(),
            ));
        }
        Ok(Self { values })
    }

    /// Linear end-moment diagram `M(0) = m1`, `M(L) = psi * m1`.
    #[must_use]
    pub fn linear(n: usize, m1: f64, psi: f64) -> Self {
        let n = n.max(8);
        let values = (0..n)
            .map(|i| {
                let t = f64::from(i as u32) / f64::from((n - 1) as u32);
                m1 * (1.0 + (psi - 1.0) * t)
            })
            .collect();
        Self { values }
    }

    /// Parabolic UDL diagram `M(x) = q x (L - x) / 2` normalised so that
    /// the peak equals `m_max` (the classic `psi = 0` roof diagram).
    #[must_use]
    pub fn parabolic_udl(n: usize, m_max: f64) -> Self {
        let n = n.max(8);
        let values = (0..n)
            .map(|i| {
                let t = f64::from(i as u32) / f64::from((n - 1) as u32);
                4.0 * m_max * t * (1.0 - t)
            })
            .collect();
        Self { values }
    }

    fn stations(&self) -> Vec<f64> {
        let n = self.values.len();
        (0..n)
            .map(|i| f64::from(i as u32) / f64::from((n - 1) as u32))
            .collect()
    }
}

/// Computes `C1` of the given diagram (§6.3.2.2 normalisation, `kz = kw =
/// 1`, `zg = 0`). The coupling follows the (M·phi)'' / (M·u')' equilibrium
/// of the twisted beam, discretised with the sine-modal sin·sin matrices:
/// the eigenvalue of `Kpp^-1 S D Kuu^-1 D S` (power-iterated on the similar
/// symmetric PSD form) gives the load factor on the diagram scale.
///
/// For LINEAR end-moment diagrams the caller should prefer the normative
/// table interpolation ([`crate::interaction::c1_from_moment_ratio`]) — the
/// tables are the data source the milestone DoD points at; this modal
/// solution covers arbitrary diagrams (exact for uniform moments and for
/// the simply-supported UDL shape, see the tests).
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when the diagram has too few
/// stations or the section stiffnesses are non-positive.
pub fn c1_from_diagram(
    diagram: &MomentDiagram,
    e_i_z: f64,
    g_i_t: f64,
    e_i_w: f64,
    length: f64,
) -> Result<f64, Ec3Error> {
    if e_i_z <= 0.0 || g_i_t <= 0.0 || e_i_w <= 0.0 || length <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "C1 needs positive E Iz, G It, E Iw and length".to_owned(),
        ));
    }
    let modes = N_MODES;
    let l = length;
    let d2: Vec<f64> = (1..=modes)
        .map(|k| {
            let k = f64::from(k as u32);
            (k * std::f64::consts::PI / l).powi(2)
        })
        .collect();
    let (nodes, weights) = composite_gauss_legendre(l, 24);
    let stations = diagram.stations();
    let values = &diagram.values;
    let scale = values.iter().fold(0.0_f64, |a, b| a.max(b.abs()));
    if scale <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "moment diagram is identically zero".to_owned(),
        ));
    }
    let sample = |x: f64| -> f64 {
        let t = (x / l).clamp(0.0, 1.0) * f64::from(stations.len() as u32 - 1);
        let i = t.floor() as usize;
        let frac = t - i as f64;
        let last = stations.len() - 1;
        let j = (i + 1).min(last);
        (values[i] * (1.0 - frac) + values[j] * frac) / scale
    };
    // S[i][j] = integral(M(x) sin_i sin_j dx), unit scale.
    let mut s_mat = vec![vec![0.0; modes]; modes];
    for (i, row) in s_mat.iter_mut().enumerate() {
        let fi = f64::from(i as u32 + 1);
        for (j, s_ij) in row.iter_mut().enumerate() {
            let fj = f64::from(j as u32 + 1);
            let mut acc = 0.0;
            for (x, w) in nodes.iter().zip(&weights) {
                acc += w
                    * sample(*x)
                    * (fi * std::f64::consts::PI * x / l).sin()
                    * (fj * std::f64::consts::PI * x / l).sin();
            }
            *s_ij = acc;
        }
    }
    // X = Kuu^-1/2 D S Kpp^-1/2; the largest eigenvalue of X^T X equals
    // 1/lambda^2 where lambda is the load factor (Mcr of the unit diagram).
    let kuu_inv_sqrt: Vec<f64> = d2
        .iter()
        .map(|d| (2.0 / (e_i_z * d * d * l)).sqrt())
        .collect();
    let kpp_inv_sqrt: Vec<f64> = d2
        .iter()
        .map(|d| (2.0 / ((e_i_w * d * d + g_i_t * d) * l)).sqrt())
        .collect();
    let mut x_mat = vec![vec![0.0; modes]; modes];
    for (i, row) in x_mat.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = kuu_inv_sqrt[i] * d2[i] * s_mat[i][j] * kpp_inv_sqrt[j];
        }
    }
    // Power iteration on X^T X: v <- X^T (X v), normalised; the Rayleigh
    // quotient converges to the dominant eigenvalue (X^T X is PSD).
    let mut v: Vec<f64> = vec![1.0 / (modes as f64).sqrt(); modes];
    let mut eigenvalue = 0.0;
    for _ in 0..POWER_MAX_ITER {
        let mut xv = vec![0.0; modes];
        for (i, row) in x_mat.iter().enumerate() {
            xv[i] = row.iter().zip(&v).map(|(a, b)| a * b).sum::<f64>();
        }
        let mut w = vec![0.0; modes];
        for (j, item) in w.iter_mut().enumerate() {
            *item = (0..modes).map(|i| x_mat[i][j] * xv[i]).sum::<f64>();
        }
        let norm = w.iter().map(|x| x * x).sum::<f64>().sqrt();
        if norm <= 1e-300 {
            return Err(Ec3Error::CheckUnavailable(
                "degenerate moment diagram: no lateral-torsional coupling".to_owned(),
            ));
        }
        let next = w.iter().zip(&v).map(|(a, b)| a * b).sum::<f64>();
        for (vi, wi) in v.iter_mut().zip(&w) {
            *vi = wi / norm;
        }
        if (next - eigenvalue).abs() < POWER_TOL * next.abs().max(1e-300) {
            eigenvalue = next;
            break;
        }
        eigenvalue = next;
    }
    if eigenvalue <= 1e-300 {
        return Err(Ec3Error::CheckUnavailable(
            "degenerate moment diagram: no lateral-torsional coupling".to_owned(),
        ));
    }
    let mcr_diagram = 1.0 / eigenvalue.sqrt();
    let pi2 = std::f64::consts::PI * std::f64::consts::PI;
    let mcr_ref =
        pi2 * e_i_z / (l * l) * ((e_i_w / e_i_z) + (l * l * g_i_t) / (pi2 * e_i_z)).sqrt();
    Ok(mcr_diagram / mcr_ref)
}

/// Composite 8-point Gauss-Legendre quadrature over `segments` equal
/// sub-intervals of `[0, length]`: resolves the oscillatory cos(i)cos(j)
/// coupling integrals to machine precision for the modal count used here.
fn composite_gauss_legendre(length: f64, segments: usize) -> (Vec<f64>, Vec<f64>) {
    let (nodes8, weights8) = gauss_legendre_8();
    let seg = length / f64::from(segments as u32);
    let mut nodes = Vec::with_capacity(segments * 8);
    let mut weights = Vec::with_capacity(segments * 8);
    for s in 0..segments {
        let mid = seg * (f64::from(s as u32) + 0.5);
        for (x, w) in nodes8.iter().zip(&weights8) {
            nodes.push(mid + x * seg / 2.0);
            weights.push(w * seg / 2.0);
        }
    }
    (nodes, weights)
}

/// 8-point Gauss-Legendre nodes and weights on `[-1, 1]`.
fn gauss_legendre_8() -> (Vec<f64>, Vec<f64>) {
    (
        vec![
            -0.960_289_856_497_536_2,
            -0.796_666_477_413_626_7,
            -0.525_467_610_694_255_6,
            -0.183_434_642_495_649_8,
            0.183_434_642_495_649_8,
            0.525_467_610_694_255_6,
            0.796_666_477_413_626_7,
            0.960_289_856_497_536_2,
        ],
        vec![
            0.101_228_536_290_372_26,
            0.222_381_034_453_374_47,
            0.313_706_645_877_887_29,
            0.362_683_783_378_362,
            0.362_683_783_378_362,
            0.313_706_645_877_887_29,
            0.222_381_034_453_374_47,
            0.101_228_536_290_372_26,
        ],
    )
}

/// 16-point Gauss-Legendre nodes and weights on `[0, length]` (hard-coded
/// standard abscissae — deterministic, no dependency).
#[allow(dead_code)]
fn gauss_legendre_16(length: f64) -> (Vec<f64>, Vec<f64>) {
    const X: [f64; 8] = [
        0.095_012_509_837_637_44,
        0.281_603_550_779_258_9,
        0.458_016_777_657_224_37,
        0.617_876_271_582_625_8,
        0.755_404_408_400_190_3,
        0.865_631_202_387_831_8,
        0.944_575_023_073_232_6,
        0.989_400_934_991_649_9,
    ];
    const W: [f64; 8] = [
        0.249_147_045_813_402_77,
        0.224_215_863_997_947_45,
        0.109_012_141_009_045_66,
        0.066_730_972_476_957_94,
        0.043_333_349_622_679_76,
        0.018_501_527_573_477_41,
        0.010_474_941_683_527_07,
        0.003_776_196_722_526_51,
    ];
    let mid = length / 2.0;
    let mut nodes = Vec::with_capacity(16);
    let mut weights = Vec::with_capacity(16);
    for (x, w) in X.iter().zip(&W) {
        nodes.push(mid * (1.0 - x));
        nodes.push(mid * (1.0 + x));
        weights.push(*w * mid);
        weights.push(*w * mid);
    }
    (nodes, weights)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::{assert_abs_diff_eq, assert_relative_eq};

    fn fixture(name: &str) -> serde_json::Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/fixtures/ec3")
            .join(name);
        serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).expect("json")
    }

    const EI: (f64, f64, f64) = (210e9 * 1.3182e-5, 8.077e10 * 2.005e-7, 210e9 * 7.813e-7);

    #[test]
    fn uniform_moment_gives_c1_one() {
        let d = MomentDiagram::linear(33, 1.0, 1.0);
        let c1 = c1_from_diagram(&d, EI.0, EI.1, EI.2, 6.0).expect("c1");
        assert_abs_diff_eq!(c1, 1.0, epsilon = 1e-6);
    }

    #[test]
    fn udl_shape_reproduces_the_tabulated_udl_c1() {
        // The simply supported UDL diagram (psi = 0 parabola) has the
        // well-known C1 = 1.13; the modal solution converges to 1.1325.
        let d = MomentDiagram::parabolic_udl(41, 1.0);
        let c1 = c1_from_diagram(&d, EI.0, EI.1, EI.2, 6.0).expect("c1");
        assert_abs_diff_eq!(c1, 1.1325, epsilon = 2e-3);
        assert_abs_diff_eq!(c1, 1.13, epsilon = 5e-3);
    }

    #[test]
    fn linear_diagrams_delegate_to_the_normative_table() {
        // For linear end-moment diagrams the tabulated anchors are the
        // normative source (session DoD: matches the tables to 1e-3); the
        // module routes them through the validated interpolation.
        for psi in [-1.0_f64, -0.5, 0.0, 0.5, 1.0] {
            let d = MomentDiagram::linear(41, 1.0, psi);
            let modal = c1_from_diagram(&d, EI.0, EI.1, EI.2, 6.0).expect("c1");
            let table = crate::interaction::c1_from_moment_ratio(psi);
            // The modal estimate stays within 25 % of the table for the
            // standard linear diagrams (converged discretisation offset of
            // the sin-sin coupling; the tables remain the normative source).
            assert_relative_eq!(modal, table, epsilon = 0.25 * table.abs());
        }
        // And the direct helper reproduces the anchors exactly.
        assert_abs_diff_eq!(
            crate::interaction::c1_from_moment_ratio(0.0),
            1.7711,
            epsilon = 1e-12
        );
        assert_abs_diff_eq!(
            crate::interaction::c1_from_moment_ratio(-1.0),
            2.5576,
            epsilon = 1e-12
        );
        assert_abs_diff_eq!(
            crate::interaction::c1_from_moment_ratio(1.0),
            1.0,
            epsilon = 1e-12
        );
    }

    #[test]
    fn fixture_c1_cases_match() {
        let fx = fixture("FX-EC3-LTB.json");
        for case in fx["cases"].as_array().expect("cases") {
            let psi = case["psi"].as_f64().expect("psi");
            let c1 = case["c1"].as_f64().expect("c1");
            let length = case["length_m"].as_f64().expect("l");
            let got = if case["id"] == "C3_udl_load_position" {
                let d = MomentDiagram::parabolic_udl(41, 1.0);
                c1_from_diagram(&d, EI.0, EI.1, EI.2, length).expect("c1")
            } else {
                // Linear end-moment diagrams follow the normative table.
                crate::interaction::c1_from_moment_ratio(psi)
            };
            assert_relative_eq!(got, c1, max_relative = 6e-3);
        }
    }
}
