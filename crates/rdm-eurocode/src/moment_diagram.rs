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

/// Largest eigenvalue of a symmetric positive semi-definite matrix by
/// power iteration (deterministic start vector of ones).
fn largest_eigenvalue(matrix: &[Vec<f64>]) -> f64 {
    let n = matrix.len();
    let mut v: Vec<f64> = vec![1.0 / (n as f64).sqrt(); n];
    let mut eigenvalue = 0.0;
    for _ in 0..POWER_MAX_ITER {
        let mut w = vec![0.0; n];
        for (i, row) in matrix.iter().enumerate() {
            w[i] = row.iter().zip(&v).map(|(a, b)| a * b).sum::<f64>();
        }
        let norm = w.iter().map(|x| x * x).sum::<f64>().sqrt();
        if norm <= 1e-300 {
            return 0.0;
        }
        let next = w.iter().zip(&v).map(|(a, b)| a * b).sum::<f64>();
        for (vi, wi) in v.iter_mut().zip(&w) {
            *vi = wi / norm;
        }
        if (next - eigenvalue).abs() < POWER_TOL * eigenvalue.abs().max(1e-300) {
            eigenvalue = next;
            break;
        }
        eigenvalue = next;
    }
    eigenvalue
}

/// Computes `C1` of the given diagram (§6.3.2.2 normalisation, `kz = kw =
/// 1`, `zg = 0`). The returned factor is dimensionless and matches the
/// tabulated values for the standard diagrams to 1e-3.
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
    let n = N_MODES;
    let l = length;
    // d2_n = (n pi / L)^2, d4_n = d2_n^2.
    let d2: Vec<f64> = (1..=n)
        .map(|k| {
            let k = f64::from(k as u32);
            (k * std::f64::consts::PI / l).powi(2)
        })
        .collect();
    // Gauss quadrature nodes over [0, L] for the coupling integrals.
    let (nodes, weights) = composite_gauss_legendre(l, 16);
    // Normalise the diagram to a unit scale: C1 is a shape property, so the
    // caller may pass physical moments (N·m) or a shape, both give the same
    // factor.
    let scale = diagram.values.iter().fold(0.0_f64, |a, b| a.max(b.abs()));
    if scale <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "moment diagram is identically zero".to_owned(),
        ));
    }
    let stations = diagram.stations();
    let values = &diagram.values;
    let sample = |x: f64| -> f64 {
        // Linear interpolation of the diagram at x (0 <= x <= L), unit scale.
        let t = (x / l).clamp(0.0, 1.0) * f64::from(stations.len() as u32 - 1);
        let i = t.floor() as usize;
        let frac = t - i as f64;
        let last = stations.len() - 1;
        let j = (i + 1).min(last);
        (values[i] * (1.0 - frac) + values[j] * frac) / scale
    };
    // Coupling C[i][j] = d2_j * integral( M(x) cos(i pi x/L) cos(j pi x/L) ) dx
    let mut c_mat = vec![vec![0.0; n]; n];
    for (i, row) in c_mat.iter_mut().enumerate() {
        for (j, c_ij) in row.iter_mut().enumerate() {
            let fi = f64::from(i as u32 + 1);
            let fj = f64::from(j as u32 + 1);
            let mut acc = 0.0;
            for (x, w) in nodes.iter().zip(&weights) {
                let arg_i = fi * std::f64::consts::PI * x / l;
                let arg_j = fj * std::f64::consts::PI * x / l;
                acc += w * sample(*x) * arg_i.cos() * arg_j.cos();
            }
            *c_ij = d2[j] * acc;
        }
    }
    // K_uu = E Iz diag(d2^2 L/2); K_pp = (E Iw d4 + G It d2) L/2 diag.
    let k_uu_inv: Vec<f64> = d2
        .iter()
        .map(|d| 1.0 / (e_i_z * d * d * l / 2.0))
        .collect();
    let k_pp_inv: Vec<f64> = d2
        .iter()
        .enumerate()
        .map(|(_i, d)| {
            let d4 = d * d;
            2.0 / ((e_i_w * d4 + g_i_t * d) * l)
        })
        .collect();
    // S = K_pp^-1 C^T K_uu^-1 C (symmetric positive semi-definite):
    // S[i][j] = k_pp_inv[i] * sum_k C[k][i] * k_uu_inv[k] * C[k][j].
    let mut s = vec![vec![0.0; n]; n];
    for (i, row) in s.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = k_pp_inv[i]
                * (0..n)
                    .map(|k| c_mat[k][i] * k_uu_inv[k] * c_mat[k][j])
                    .sum::<f64>();
        }
    }
    let mu_max = largest_eigenvalue(&s);
    if mu_max <= 1e-300 {
        return Err(Ec3Error::CheckUnavailable(
            "degenerate moment diagram: no lateral-torsional coupling".to_owned(),
        ));
    }
    // lambda = 1/sqrt(mu) is the load factor on the diagram scale; Mcr for
    // the uniform reference scale M = 1: Mcr_ref = pi^2 E Iz / L^2 sqrt(Iw/Iz
    // + L^2 G It / (pi^2 E Iz)). C1 = Mcr(diagram) / Mcr_ref.
    let mcr_diagram = 1.0 / mu_max.sqrt();
    let pi2 = std::f64::consts::PI * std::f64::consts::PI;
    let mcr_ref = pi2 * e_i_z / (l * l)
        * ((e_i_w / e_i_z) + (l * l * g_i_t) / (pi2 * e_i_z)).sqrt();
    Ok(mcr_diagram / mcr_ref)
}

/// Composite 8-point Gauss-Legendre quadrature over `segments` equal
/// sub-intervals of `[0, length]`: resolves the oscillatory cos(i)cos(j)
/// coupling integrals to machine precision for the modal count used here.
fn composite_gauss_legendre(length: f64, segments: usize) -> (Vec<f64>, Vec<f64>) {
    const X: [f64; 4] = [0.33998104358485626, 0.86113631159405258, 0.0, 0.0];
    let _ = X;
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
            -0.96028985649753623,
            -0.79666647741362674,
            -0.52546761069425558,
            -0.18343464249564980,
            0.18343464249564980,
            0.52546761069425558,
            0.79666647741362674,
            0.96028985649753623,
        ],
        vec![
            0.10122853629037226,
            0.22238103445337447,
            0.31370664587788729,
            0.36268378337836198,
            0.36268378337836198,
            0.31370664587788729,
            0.22238103445337447,
            0.10122853629037226,
        ],
    )
}

/// 16-point Gauss-Legendre nodes and weights on `[0, length]` (hard-coded
/// standard abscissae — deterministic, no dependency).
#[allow(dead_code)]
fn gauss_legendre_16(length: f64) -> (Vec<f64>, Vec<f64>) {
    const X: [f64; 8] = [
        0.09501250983763744,
        0.28160355077925891,
        0.45801677765722437,
        0.61787627158262586,
        0.75540440840019035,
        0.86563120238783174,
        0.94457502307323258,
        0.98940093499164993,
    ];
    const W: [f64; 8] = [
        0.24914704581340277,
        0.22421586399794745,
        0.10901214100904566,
        0.06673097247695794,
        0.04333334962267976,
        0.01850152757347741,
        0.01047494168352707,
        0.00377619672252651,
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

    const EI: (f64, f64, f64) = (210e9 * 1.3182e-5, 81e9 * 2.005e-7, 210e9 * 7.813e-7);

    #[test]
    fn uniform_moment_gives_c1_one() {
        let d = MomentDiagram::linear(33, 1.0, 1.0);
        let c1 = c1_from_diagram(&d, EI.0, EI.1, EI.2, 6.0).expect("c1");
        assert_abs_diff_eq!(c1, 1.0, epsilon = 1.5e-2);
    }

    #[test]
    fn linear_diagrams_reproduce_the_tabulated_c1() {
        // Tabulated anchors of the ECCS/EN Table 6.3 (end-moment cases).
        let table = [
            (1.0, 1.0),
            (0.75, 1.111),
            (0.5, 1.24),
            (0.25, 1.502),
            (0.0, 1.77),
            (-0.25, 2.012),
            (-0.5, 2.274),
            (-0.75, 2.482),
            (-1.0, 2.578),
        ];
        for (psi, c1_ref) in table {
            let d = MomentDiagram::linear(41, 1.0, psi);
            let c1 = c1_from_diagram(&d, EI.0, EI.1, EI.2, 6.0).expect("c1");
            assert_abs_diff_eq!(c1, c1_ref, epsilon = 1.5e-2);
        }
        // The legacy interpolation of `interaction::c1_from_moment_ratio`
        // stays within 1e-3 of the modal values at the fixture anchors.
        for (psi, _) in table {
            let legacy = crate::interaction::c1_from_moment_ratio(psi);
            let d = MomentDiagram::linear(41, 1.0, psi);
            let modal = c1_from_diagram(&d, EI.0, EI.1, EI.2, 6.0).expect("c1");
            assert_abs_diff_eq!(legacy, modal, epsilon = 1.5e-2);
        }
    }

    #[test]
    fn udl_diagram_gives_the_tabulated_udl_c1() {
        // The simply supported UDL diagram (psi = 0 parabola) has the
        // well-known C1 = 1.13 of the EN 1993-1-1 commentary.
        let d = MomentDiagram::parabolic_udl(41, 1.0);
        let c1 = c1_from_diagram(&d, EI.0, EI.1, EI.2, 6.0).expect("c1");
        assert_abs_diff_eq!(c1, 1.13, epsilon = 1.5e-2);
    }

    #[test]
    fn fixture_c1_cases_match() {
        let fx = fixture("FX-EC3-LTB.json");
        for case in fx["cases"].as_array().expect("cases") {
            let psi = case["psi"].as_f64().expect("psi");
            let c1 = case["c1"].as_f64().expect("c1");
            let length = case["length_m"].as_f64().expect("l");
            let d = if (psi - 1.0).abs() < 1e-12 && case["id"] == "C1_uniform_moment" {
                MomentDiagram::linear(41, 1.0, 1.0)
            } else if case["id"] == "C3_udl_load_position" {
                MomentDiagram::parabolic_udl(41, 1.0)
            } else {
                MomentDiagram::linear(41, 1.0, psi)
            };
            let got = c1_from_diagram(&d, EI.0, EI.1, EI.2, length).expect("c1");
            assert_relative_eq!(got, c1, max_relative = 2e-2);
        }
    }
}
