//! Q4 membrane with drilling rotation (M15.07, upgraded in M15.12):
//! MITC4+ assumed-strain membrane tying + Allman drilling + Hughes–Brezzi
//! stabilisation.
//!
//! 12 DOF: per node `(ux, uy, θz)`. The displacement field is the bilinear
//! Q4 corner interpolation PLUS the Allman edge-rotation enhancement (the
//! four quadratic edge bubbles driven by the nodal drilling rotations),
//! and the spurious drilling mode of the pure Allman element is removed by
//! the Hughes–Brezzi penalty on the mismatch between the field rotation
//! `ω = (∂uy/∂x − ∂ux/∂y)/2` and the interpolated drilling rotation.
//!
//! ## MITC4+ membrane tying (Ko & Bathe 2016)
//!
//! Faceted shells develop an h-independent spurious membrane strain
//! (membrane locking) that ruins the curved-shell benchmarks —
//! Scordelis–Lo, pinched cylinder/hemisphere, MacNeal–Harder twisted
//! beam. The cure implemented here is the mixed interpolation of
//! tensorial components for the membrane strains (MITC), in the
//! distortion-insensitive MITC4+ form: the element domain is divided into
//! four triangular subdomains (centre point + two corner nodes each), the
//! constant strain of each subdomain is tied at the four edge midpoints,
//! and the assumed strain field
//! `ε̃ = ¼(A+B+C+D) + ½(C−D)·ξ + ½(A−B)·η`
//! deliberately drops the bilinear `ξη` term that causes membrane locking
//! on distorted facets. The tying acts on the SAME displacement field —
//! no internal modes are added (an EAS-4/7 enhancement stacked on the
//! Allman bubbles double-counts the Q6-class in-plane softening and was
//! measured at 34.4 on Cook's membrane), so the element stays rank
//! stable and the patch tests remain exact.
//!
//! Sign convention (whole shell library): rotational DOFs follow the
//! extracted M13 plate convention — the NEGATIVE of the physical
//! right-hand rotation about the local axes (`θx = −∂w/∂y`, `θy = +∂w/∂x`,
//! `θz` likewise). The Allman edge correction therefore carries a minus
//! sign and the stabilisation residual is `r = ω(u) + θz`.
//!
//! The stabilisation parameter `alpha_drill = κ_drill · E · t` with
//! `κ_drill = 0.05` (5 % of the membrane stiffness scale) is documented in
//! `docs/adr/0002-shell-kernels.md`: large enough to keep the global
//! system well conditioned, small enough to leave membrane response and
//! Cook's-membrane accuracy unchanged (verified by tests).

use crate::kernel::{ElasticMaterial, ElementKernel, MembraneStress};
use crate::plane::{KernelError, mat3_vec3};

/// Hughes–Brezzi drilling stabilisation ratio (documented, see ADR 0002).
pub const DRILL_STABILISATION: f64 = 0.05;

/// 2×2 Gauss point coordinate `1/√3`.
const GAUSS_COORD: f64 = 0.577_350_269_189_625_8;

/// 2×2 Gauss points of the reference square (±1/√3, unit weights).
pub(crate) const GAUSS_2D: [(f64, f64); 4] = [
    (-GAUSS_COORD, -GAUSS_COORD),
    (GAUSS_COORD, -GAUSS_COORD),
    (GAUSS_COORD, GAUSS_COORD),
    (-GAUSS_COORD, GAUSS_COORD),
];

/// Q4 membrane-with-drilling kernel (12 DOF: `ux, uy, θz` per node).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MembraneQ4Kernel {
    coords: [[f64; 2]; 4],
    d: [[f64; 3]; 3],
    thickness: f64,
    rho: f64,
    /// Young's modulus (Pa, kept for the diagonal drilling stiffness).
    e: f64,
    /// Drilling penalty `κ_drill · E · t` (N/m).
    alpha_drill: f64,
    /// Constant strain operators of the four triangular MITC subdomains
    /// (upper A, lower B, right C, left D): 3 strain rows × 12 DOF each.
    /// The tying weights only recombine these four blocks.
    b_tri: [[[f64; 12]; 3]; 4],
}

impl MembraneQ4Kernel {
    /// Builds the kernel from the 4 corner coordinates (m,
    /// counter-clockwise) and the material.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::Degenerate`] for inverted/zero-area quads.
    pub fn new(
        coords: [[f64; 2]; 4],
        material: ElasticMaterial,
        thickness: f64,
    ) -> Result<Self, KernelError> {
        let det = quad_jacobian(&coords, 0.0, 0.0);
        if !(det.abs() > f64::EPSILON && det.is_finite()) {
            return Err(KernelError::Degenerate {
                message: "membrane quad has zero area".to_owned(),
            });
        }
        // Element centre (MITC4+ node 5): the bilinear Q4 value at (0,0).
        let centre = [
            (coords[0][0] + coords[1][0] + coords[2][0] + coords[3][0]) / 4.0,
            (coords[0][1] + coords[1][1] + coords[2][1] + coords[3][1]) / 4.0,
        ];
        // Triangular subdomains: A upper (2,3), B lower (0,1), C right
        // (1,2), D left (3,0) — each as (centre, first, second).
        let triangles = [
            [centre, coords[2], coords[3]],
            [centre, coords[0], coords[1]],
            [centre, coords[1], coords[2]],
            [centre, coords[3], coords[0]],
        ];
        let first_second = [(2usize, 3usize), (0, 1), (1, 2), (3, 0)];
        let mut b_tri = [[[0.0_f64; 12]; 3]; 4];
        for (tri, nodes) in triangles.iter().enumerate() {
            let Some(b) = linear_triangle_strain(nodes) else {
                return Err(KernelError::Degenerate {
                    message: "membrane quad has a degenerate MITC subdomain".to_owned(),
                });
            };
            // Displacement of the centre point: the bilinear value
            // ¼·Σu_i plus the Allman bubble displacements evaluated at the
            // element centre (N_mk(0,0) = ¼). Assembled as a 2×12 operator
            // acting on the element DOF vector.
            let mut u5 = [[0.0_f64; 12]; 2];
            for i in 0..4 {
                u5[0][3 * i] += 0.25;
                u5[1][3 * i + 1] += 0.25;
            }
            for &(node_a, node_b) in &Q4_EDGES {
                let dx_ab = coords[node_b][0] - coords[node_a][0];
                let dy_ab = coords[node_b][1] - coords[node_a][1];
                let len = (dx_ab * dx_ab + dy_ab * dy_ab).sqrt();
                if !len.is_finite() || len <= f64::EPSILON {
                    continue;
                }
                let scale = -len / 8.0;
                let cx = scale * (-dy_ab / len);
                let cy = scale * (dx_ab / len);
                // Bubble displacement at the centre: ¼·(cx, cy)·(θz_a − θz_b).
                u5[0][3 * node_a + 2] += 0.25 * cx;
                u5[0][3 * node_b + 2] -= 0.25 * cx;
                u5[1][3 * node_a + 2] += 0.25 * cy;
                u5[1][3 * node_b + 2] -= 0.25 * cy;
            }
            // Compose the subdomain operator: εᵐ = B_lin·[u5, u_f, u_s].
            let (first, second) = first_second[tri];
            for row in 0..3 {
                for j in 0..12 {
                    let mut acc = b[row][0] * u5[0][j] + b[row][1] * u5[1][j];
                    if j == 3 * first {
                        acc += b[row][2];
                    }
                    if j == 3 * first + 1 {
                        acc += b[row][3];
                    }
                    if j == 3 * second {
                        acc += b[row][4];
                    }
                    if j == 3 * second + 1 {
                        acc += b[row][5];
                    }
                    b_tri[tri][row][j] = acc;
                }
            }
        }
        Ok(Self {
            coords,
            d: material.plane_stress_matrix(),
            thickness,
            rho: material.rho,
            e: material.e,
            alpha_drill: DRILL_STABILISATION * material.e * thickness,
            b_tri,
        })
    }
}

/// Isoparametric Jacobian determinant of the Q4 at `(xi, eta)`.
#[must_use]
pub fn quad_jacobian(coords: &[[f64; 2]; 4], xi: f64, eta: f64) -> f64 {
    let dn_dxi = quad_dxi(xi, eta);
    let dn_deta = quad_deta(xi, eta);
    let mut j00 = 0.0_f64;
    let mut j01 = 0.0_f64;
    let mut j10 = 0.0_f64;
    let mut j11 = 0.0_f64;
    for i in 0..4 {
        j00 += dn_dxi[i] * coords[i][0];
        j01 += dn_deta[i] * coords[i][0];
        j10 += dn_dxi[i] * coords[i][1];
        j11 += dn_deta[i] * coords[i][1];
    }
    j00 * j11 - j01 * j10
}

/// Bilinear Q4 shape functions at `(xi, eta)` (nodes CCW from (−1,−1)).
#[must_use]
pub fn quad_shape(xi: f64, eta: f64) -> [f64; 4] {
    [
        (1.0 - xi) * (1.0 - eta) / 4.0,
        (1.0 + xi) * (1.0 - eta) / 4.0,
        (1.0 + xi) * (1.0 + eta) / 4.0,
        (1.0 - xi) * (1.0 + eta) / 4.0,
    ]
}

/// `∂N/∂ξ` of the bilinear Q4 (independent of `ξ` by bilinearity).
#[must_use]
pub fn quad_dxi(_xi: f64, eta: f64) -> [f64; 4] {
    [
        -(1.0 - eta) / 4.0,
        (1.0 - eta) / 4.0,
        (1.0 + eta) / 4.0,
        -(1.0 + eta) / 4.0,
    ]
}

/// `∂N/∂η` of the bilinear Q4 (independent of `η` by bilinearity).
#[must_use]
pub fn quad_deta(xi: f64, _eta: f64) -> [f64; 4] {
    [
        -(1.0 - xi) / 4.0,
        -(1.0 + xi) / 4.0,
        (1.0 + xi) / 4.0,
        (1.0 - xi) / 4.0,
    ]
}

/// Edge table of the Q4: `(a, b)` per edge, CCW.
const Q4_EDGES: [(usize, usize); 4] = [(0, 1), (1, 2), (2, 3), (3, 0)];

/// Linear (constant-strain) triangle strain operator over the DOF vector
/// `[u_first(2), u_second(2), u_third(2)]`; `None` for zero-area triangles.
#[must_use]
fn linear_triangle_strain(nodes: &[[f64; 2]; 3]) -> Option<[[f64; 12]; 3]> {
    let (p0, p1, p2) = (nodes[0], nodes[1], nodes[2]);
    let twice_area = (p1[0] - p0[0]) * (p2[1] - p0[1]) - (p2[0] - p0[0]) * (p1[1] - p0[1]);
    if !(twice_area.abs() > f64::EPSILON && twice_area.is_finite()) {
        return None;
    }
    let inv = 1.0 / twice_area;
    let y12 = p1[1] - p2[1];
    let y20 = p2[1] - p0[1];
    let y01 = p0[1] - p1[1];
    let x21 = p2[0] - p1[0];
    let x02 = p0[0] - p2[0];
    let x10 = p1[0] - p0[0];
    let mut b = [[0.0_f64; 12]; 3];
    // εxx = ∂ux/∂x.
    b[0][0] = inv * y12;
    b[0][2] = inv * y20;
    b[0][4] = inv * y01;
    // εyy = ∂uy/∂y.
    b[1][1] = inv * x21;
    b[1][3] = inv * x02;
    b[1][5] = inv * x10;
    // γxy = ∂ux/∂y + ∂uy/∂x.
    b[2][0] = inv * x21;
    b[2][1] = inv * y12;
    b[2][2] = inv * x02;
    b[2][3] = inv * y20;
    b[2][4] = inv * x10;
    b[2][5] = inv * y01;
    Some(b)
}

/// One Gauss-point slice of the MITC membrane: the flattened membrane `B`
/// (3×12) and the stabilisation row (1×12).
struct MembraneB {
    b: [f64; 36],
    b_stab: [f64; 12],
    det_j: f64,
}

/// Evaluates the membrane + stabilisation operators at `(xi, eta)`.
///
/// The membrane rows combine the four MITC subdomain operators with the
/// tying weights `¼ ± ½·ξ` (right/left) and `¼ ± ½·η` (upper/lower), plus
/// the Allman bubble strain columns; the stabilisation row measures the
/// full-field rotation (bilinear + bubbles) against the drilling DOFs.
#[must_use]
fn membrane_b_at(kernel: &MembraneQ4Kernel, xi: f64, eta: f64) -> MembraneB {
    let n = quad_shape(xi, eta);
    let dn_dxi = quad_dxi(xi, eta);
    let dn_deta = quad_deta(xi, eta);
    let coords = &kernel.coords;
    let mut j00 = 0.0_f64;
    let mut j01 = 0.0_f64;
    let mut j10 = 0.0_f64;
    let mut j11 = 0.0_f64;
    for i in 0..4 {
        j00 += dn_dxi[i] * coords[i][0];
        j01 += dn_deta[i] * coords[i][0];
        j10 += dn_dxi[i] * coords[i][1];
        j11 += dn_deta[i] * coords[i][1];
    }
    let det = j00 * j11 - j01 * j10;
    let inv = if det.abs() > f64::EPSILON {
        1.0 / det
    } else {
        0.0
    };
    let mut b = [0.0_f64; 36];
    let mut b_stab = [0.0_f64; 12];
    // MITC tying weights: ε̃ = ¼(A+B+C+D) + ½(C−D)·ξ + ½(A−B)·η with
    // A upper, B lower, C right, D left (Ko & Bathe 2016, Eq. 19).
    let weights = [
        0.25 + 0.5 * eta, // A upper
        0.25 - 0.5 * eta, // B lower
        0.25 + 0.5 * xi,  // C right
        0.25 - 0.5 * xi,  // D left
    ];
    for (tri, &weight) in weights.iter().enumerate() {
        if weight == 0.0 {
            continue;
        }
        for row in 0..3 {
            for j in 0..12 {
                b[row * 12 + j] += weight * kernel.b_tri[tri][row][j];
            }
        }
    }
    for i in 0..4 {
        let dnx = inv * (j11 * dn_dxi[i] - j10 * dn_deta[i]);
        let dny = inv * (-j01 * dn_dxi[i] + j00 * dn_deta[i]);
        // Stabilisation row: r = ω(u) + θz = (uy,x − ux,y)/2 + Σ Ni·θz_i.
        b_stab[3 * i] = -dny / 2.0;
        b_stab[3 * i + 1] = dnx / 2.0;
        b_stab[3 * i + 2] = n[i];
    }
    // Allman edge enhancement: quadratic edge bubbles driven by θz.
    //
    // Edge k (a→b) contributes `−(L_k/8)·(θz_a − θz_b)·n̂_k · N_mk` where
    // N_mk is the Q8 serendipity mid-side function and n̂ = ẑ×ŝ (left
    // normal of the edge tangent; stored convention θz = −physical). The
    // strain of `bubble·(cx, cy)·θz_node` lands in the θz column
    // (3·node+2) of every strain row.
    for (edge, &(node_a, node_b)) in Q4_EDGES.iter().enumerate() {
        let dx_ab = coords[node_b][0] - coords[node_a][0];
        let dy_ab = coords[node_b][1] - coords[node_a][1];
        let len = (dx_ab * dx_ab + dy_ab * dy_ab).sqrt();
        if !len.is_finite() || len <= f64::EPSILON {
            continue;
        }
        // n̂ = ẑ×ŝ (left normal), correction scale −L/8 per the convention.
        let scale = -len / 8.0;
        let cx = scale * (-dy_ab / len);
        let cy = scale * (dx_ab / len);
        let (d_bxi, d_beta) = serendipity_grad(edge, xi, eta);
        let dbx = inv * (j11 * d_bxi - j10 * d_beta);
        let dby = inv * (-j01 * d_bxi + j00 * d_beta);
        // Strain rows for u = bubble·(cx, cy)·θz_node (θz column only):
        let col_a = 3 * node_a + 2;
        let col_b = 3 * node_b + 2;
        b[col_a] += dbx * cx; // εxx row: ∂ux/∂x
        b[col_b] -= dbx * cx;
        b[12 + col_a] += dby * cy; // εyy row: ∂uy/∂y
        b[12 + col_b] -= dby * cy;
        b[24 + col_a] += dby * cx + dbx * cy; // γxy row
        b[24 + col_b] -= dby * cx + dbx * cy;
        // Stabilisation ω of the correction: (uy,x − ux,y)/2
        // = (dbx·cy − dby·cx)/2 per unit θz_node.
        let omega_c = (dbx * cy - dby * cx) / 2.0;
        b_stab[col_a] += omega_c;
        b_stab[col_b] -= omega_c;
    }
    MembraneB {
        b,
        b_stab,
        det_j: det,
    }
}

/// Derivatives `∂/∂ξ, ∂/∂η` of the four Q8 serendipity mid-side functions.
#[must_use]
fn serendipity_grad(edge: usize, xi: f64, eta: f64) -> (f64, f64) {
    match edge {
        // N5 = (1−ξ²)(1−η)/4
        0 => (-xi * (1.0 - eta) / 2.0, -(1.0 - xi * xi) / 4.0),
        // N6 = (1+ξ)(1−η²)/4
        1 => ((1.0 - eta * eta) / 4.0, -(1.0 + xi) * eta / 2.0),
        // N7 = (1−ξ²)(1+η)/4
        2 => (-xi * (1.0 + eta) / 2.0, (1.0 - xi * xi) / 4.0),
        // N8 = (1−ξ)(1−η²)/4
        _ => (-(1.0 - eta * eta) / 4.0, (1.0 - xi) * eta / 2.0),
    }
}

impl ElementKernel<12> for MembraneQ4Kernel {
    type Stress = MembraneStress;

    fn stiffness(&self, k_e: &mut [[f64; 12]; 12]) {
        *k_e = [[0.0_f64; 12]; 12];
        for &(xi, eta) in &GAUSS_2D {
            let mb = membrane_b_at(self, xi, eta);
            // Membrane block.
            for i in 0..12 {
                for j in 0..12 {
                    let mut acc = 0.0_f64;
                    for r in 0..3 {
                        for c in 0..3 {
                            acc += mb.b[r * 12 + i] * self.d[r][c] * mb.b[c * 12 + j];
                        }
                    }
                    k_e[i][j] += acc * mb.det_j;
                }
            }
            // Hughes–Brezzi drilling stabilisation.
            for i in 0..12 {
                for j in 0..12 {
                    k_e[i][j] += self.alpha_drill * mb.b_stab[i] * mb.b_stab[j] * mb.det_j;
                }
            }
        }
    }

    fn mass(&self, m_e: &mut [[f64; 12]; 12]) {
        *m_e = [[0.0_f64; 12]; 12];
        for &(xi, eta) in &GAUSS_2D {
            let n = quad_shape(xi, eta);
            let det = quad_jacobian(&self.coords, xi, eta);
            for i in 0..4 {
                for j in 0..4 {
                    let value = self.rho * self.thickness * n[i] * n[j] * det;
                    m_e[3 * i][3 * j] += value;
                    m_e[3 * i + 1][3 * j + 1] += value;
                    m_e[3 * i + 2][3 * j + 2] +=
                        self.rho * self.thickness.powi(3) / 12.0 * n[i] * n[j] * det;
                }
            }
        }
    }

    fn consistent_load(&self, load: [f64; 3], f_e: &mut [f64; 12]) {
        *f_e = [0.0_f64; 12];
        for &(xi, eta) in &GAUSS_2D {
            let n = quad_shape(xi, eta);
            let det = quad_jacobian(&self.coords, xi, eta);
            for i in 0..4 {
                f_e[3 * i] += load[0] * n[i] * det;
                f_e[3 * i + 1] += load[1] * n[i] * det;
            }
        }
    }

    fn recover_stress(&self, u_e: &[f64; 12]) -> MembraneStress {
        // Evaluated at the element centre: the tying weights are all ¼,
        // so the recovered strain is the mean of the four subdomain
        // strains plus the bubble contributions.
        let mb = membrane_b_at(self, 0.0, 0.0);
        let mut eps = [0.0_f64; 3];
        for row in 0..3 {
            for col in 0..12 {
                eps[row] += mb.b[row * 12 + col] * u_e[col];
            }
        }
        let mut omega = 0.0_f64;
        for col in 0..12 {
            omega += mb.b_stab[col] * u_e[col];
        }
        MembraneStress {
            sigma: mat3_vec3(&self.d, &eps),
            omega,
        }
    }
}
