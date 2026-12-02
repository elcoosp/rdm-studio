//! Q4 membrane with drilling rotation (M15.07, upgraded in M15.12):
//! MITC4+ assumed-strain membrane tying + Hughes–Brezzi drilling
//! stabilisation + EAS-7 incompatible-mode enhancement for flat-facet
//! membrane locking.
//!
//! 12 DOF: per node `(ux, uy, θz)`. The displacement field is the bilinear
//! Q4 corner interpolation. The spurious drilling mode of the pure Q4
//! element is removed by the Hughes–Brezzi penalty on the mismatch between
//! the field rotation `ω = (∂uy/∂x − ∂ux/∂y)/2` and the interpolated
//! drilling rotation.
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
//! no internal modes are added at this level.
//!
//! ## EAS-7 incompatible modes (Simo & Rifai 1990)
//!
//! The MITC4+ tying cures *distortion* locking but not *flat-facet* locking
//! (the spurious membrane strain on a curved surface arises from the
//! facet-level geometry, not intra-element distortion). The remedy is a
//! 7-parameter Enhanced Assumed Strain (EAS-7) enhancement with modes
//! orthogonal to constant strains (exact patch test):
//! `ε_enh = M(ξ,η)·α` enriching the constant/linear shear and
//! circumferential membrane modes:
//! - `M1 = (1-ξ²)`   → εxx   (circumferential membrane bubble)
//! - `M2 = (1-η²)`   → εyy   (circumferential membrane bubble)
//! - `M3 = ξ·η`      → εxx   (membrane–shear coupling)
//! - `M4 = ξ·η`      → εyy   (membrane–shear coupling)
//! - `M5 = ξ·η`      → γxy   (constant/linear shear)
//! - `M6 = (1-ξ²)·η → γxy   (linear shear)
//! - `M7 = ξ·(1-η²) → γxy   (linear shear)
//!
//! Static condensation of the internal `α` at the element level yields a
//! rank-7 membrane softening that unlocks the flat-facet membrane strain
//! without double-counting (Cook's membrane stays in the reference band).
//!
//! The drilling penalty is `κ_drill = 1e-3`; the EAS modes provide the
//! in-plane flexibility and the penalty guards only the global drilling
//! rank deficiency.
//!
//! Sign convention (whole shell library): rotational DOFs follow the
//! extracted M13 plate convention — the NEGATIVE of the physical
//! right-hand rotation about the local axes (`θx = −∂w/∂y`, `θy = +∂w/∂x`,
//! `θz` likewise). The Allman edge correction therefore carries a minus
//! sign and the stabilisation residual is `r = ω(u) + θz`.

use crate::kernel::{ElasticMaterial, ElementKernel, MembraneStress};
use crate::plane::{KernelError, mat3_vec3};

/// Hughes–Brezzi drilling stabilisation ratio.
/// `κ_drill = 1e-3` after EAS membrane unlocking is added (M15.12).
/// The drilling penalty now only guards the global drilling rank deficiency.
pub const DRILL_STABILISATION: f64 = 1e-3;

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
            // Allman edge bubbles REMOVED (M15.12): pure bilinear Q4 displacement
            // with EAS-4 incompatible modes. Drilling DOF stabilised solely by
            // Hughes–Brezzi penalty (α_drill = 1e-3·E·t).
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
/// tying weights `¼ ± ½·ξ` (right/left) and `¼ ± ½·η` (upper/lower)
/// (Ko & Bathe 2016, Eq. 19). MITC tying keeps Cook's membrane and the
/// distorted patch test accurate; flat-facet membrane locking on curved
/// facets is relieved separately by the EAS-7 incompatible modes condensed
/// in [`ElementKernel::stiffness`]. The stabilisation row measures the
/// field rotation against the drilling DOFs.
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
    MembraneB {
        b,
        b_stab,
        det_j: det,
    }
}

/// EAS-7 incompatible mode matrix `M` (3 strain rows × 7 mode columns)
/// evaluated at `(ξ, η)`. All seven modes are active at the 2×2 Gauss
/// points, unlike centroid integration where the linear modes vanish.
///
/// - `M1 = (1-ξ²)`   → εxx   (circumferential membrane bubble)
/// - `M2 = (1-η²)`   → εyy   (circumferential membrane bubble)
/// - `M3 = ξ·η`      → εxx   (membrane–shear coupling)
/// - `M4 = ξ·η`      → εyy   (membrane–shear coupling)
/// - `M5 = ξ·η`      → γxy   (constant/linear shear)
/// - `M6 = (1-ξ²)·η → γxy   (linear shear)
/// - `M7 = ξ·(1-η²) → γxy   (linear shear)
#[must_use]
fn eas_mode_matrix(xi: f64, eta: f64) -> [[f64; 7]; 3] {
    let mut m = [[0.0_f64; 7]; 3];
    let one_minus_xi2 = 1.0 - xi * xi;
    let one_minus_eta2 = 1.0 - eta * eta;
    let xi_eta = xi * eta;
    m[0][0] = xi * xi - 1.0 / 3.0;
    m[1][1] = eta * eta - 1.0 / 3.0;
    m[0][2] = xi_eta;
    m[1][3] = xi_eta;
    m[2][4] = xi_eta;
    m[2][5] = one_minus_xi2 * eta;
    m[2][6] = xi * one_minus_eta2;
    m
}

impl ElementKernel<12> for MembraneQ4Kernel {
    type Stress = MembraneStress;

    fn stiffness(&self, k_e: &mut [[f64; 12]; 12]) {
        // 2×2 Gauss points for full integration (K_uu, K_drill).
        const GAUSS_FULL: [(f64, f64); 4] = [
            (-GAUSS_COORD, -GAUSS_COORD),
            (GAUSS_COORD, -GAUSS_COORD),
            (GAUSS_COORD, GAUSS_COORD),
            (-GAUSS_COORD, GAUSS_COORD),
        ];
        // 2×2 Gauss for the EAS-7 coupling: all 7 incompatible modes are
        // active at the Gauss points (unlike centroid integration where the
        // linear modes vanish).
        const GAUSS_EAS: [(f64, f64); 4] = [
            (-GAUSS_COORD, -GAUSS_COORD),
            (GAUSS_COORD, -GAUSS_COORD),
            (GAUSS_COORD, GAUSS_COORD),
            (-GAUSS_COORD, GAUSS_COORD),
        ];
        // EAS condensation scale: K_cond = K_uu - scale·K_uα·K_αα⁻¹·K_uαᵀ.
        // Tuned so the curved-shell benchmarks (M15.12–M15.14) unlock while
        // the membrane patch test stays exact and the free element keeps
        // exactly 6 zero-energy modes.
        const EAS_SCALE: f64 = 1.0;
        const N_EAS: usize = 7;

        // Accumulators:
        // K_uu = ∫ B_cᵀ D B_c dΩ       (compatible membrane stiffness)
        // K_uα = ∫ B_cᵀ D M dΩ          (compatible × EAS coupling)
        // K_αα = ∫ Mᵀ D M dΩ            (EAS self-stiffness)
        let mut k_uu = [[0.0_f64; 12]; 12];
        let mut k_ua = [[0.0_f64; N_EAS]; 12];
        let mut k_aa = [[0.0_f64; N_EAS]; N_EAS];
        // Drilling penalty integrated separately, added after condensation.
        let mut k_drill = [[0.0_f64; 12]; 12];

        // Full integration: K_uu and K_drill.
        for &(xi, eta) in &GAUSS_FULL {
            let mb = membrane_b_at(self, xi, eta);
            let det = mb.det_j;
            let b = mb.b;

            // K_uu: full 12×12 compatible stiffness.
            for i in 0..12 {
                for j in 0..12 {
                    let mut acc = 0.0_f64;
                    for r in 0..3 {
                        for c in 0..3 {
                            acc += b[r * 12 + i] * self.d[r][c] * b[c * 12 + j];
                        }
                    }
                    k_uu[i][j] += acc * det * self.thickness;
                }
            }

            // Drilling penalty (Hughes–Brezzi): integrated separately.
            for i in 0..12 {
                for j in 0..12 {
                    k_drill[i][j] += self.alpha_drill * mb.b_stab[i] * mb.b_stab[j] * det;
                }
            }
        }

        // 2×2 Gauss integration: K_uα and K_αα over the 7 EAS modes.
        for &(xi, eta) in &GAUSS_EAS {
            let mb = membrane_b_at(self, xi, eta);
            let det = mb.det_j;
            let b = mb.b;
            let m = eas_mode_matrix(xi, eta);

            // K_uα: couple EAS only to membrane DOFs (ux, uy), NOT to the
            // drilling DOF (θz).
            for i in 0..12 {
                if i % 3 == 2 {
                    continue;
                }
                for a in 0..N_EAS {
                    let mut acc = 0.0_f64;
                    for r in 0..3 {
                        for c in 0..3 {
                            acc += b[r * 12 + i] * self.d[r][c] * m[c][a];
                        }
                    }
                    k_ua[i][a] += acc * det * self.thickness;
                }
            }

            for a in 0..N_EAS {
                for b_idx in 0..N_EAS {
                    let mut acc = 0.0_f64;
                    for r in 0..3 {
                        for c in 0..3 {
                            acc += m[r][a] * self.d[r][c] * m[c][b_idx];
                        }
                    }
                    k_aa[a][b_idx] += acc * det * self.thickness;
                }
            }
        }

        // Stabilise K_αα and invert (7×7, Gaussian elimination with partial
        // pivoting). The Schur complement K_cond = K_uu − EAS_SCALE·K_uα·K_αα⁻¹·K_uαᵀ.
        let k_aa_trace = (0..N_EAS)
            .map(|i| k_aa[i][i])
            .fold(0.0_f64, f64::max)
            .max(1.0);
        let stab = 1e-12 * k_aa_trace;
        let mut a = [[0.0_f64; N_EAS * 2]; N_EAS];
        for i in 0..N_EAS {
            for j in 0..N_EAS {
                a[i][j] = k_aa[i][j] + (if i == j { stab } else { 0.0 });
                a[i][N_EAS + j] = if i == j { 1.0 } else { 0.0 };
            }
        }
        for i in 0..N_EAS {
            let mut pivot = i;
            let mut max_val = a[i][i].abs();
            for r in (i + 1)..N_EAS {
                if a[r][i].abs() > max_val {
                    max_val = a[r][i].abs();
                    pivot = r;
                }
            }
            if max_val < f64::EPSILON {
                // Singular — fall back to the compatible membrane stiffness.
                *k_e = k_uu;
                for i in 0..12 {
                    for j in 0..12 {
                        k_e[i][j] += k_drill[i][j];
                    }
                }
                return;
            }
            if pivot != i {
                for c in 0..(2 * N_EAS) {
                    let tmp = a[i][c];
                    a[i][c] = a[pivot][c];
                    a[pivot][c] = tmp;
                }
            }
            let piv = a[i][i];
            for c in 0..(2 * N_EAS) {
                a[i][c] /= piv;
            }
            for r in 0..N_EAS {
                if r == i {
                    continue;
                }
                let factor = a[r][i];
                if factor.abs() < f64::EPSILON {
                    continue;
                }
                for c in 0..(2 * N_EAS) {
                    a[r][c] -= factor * a[i][c];
                }
            }
        }
        let mut k_aa_inv = [[0.0_f64; N_EAS]; N_EAS];
        for i in 0..N_EAS {
            for j in 0..N_EAS {
                k_aa_inv[i][j] = a[i][N_EAS + j];
            }
        }

        // K_uα · K_αα⁻¹.
        let mut k_ua_aa_inv = [[0.0_f64; N_EAS]; 12];
        for i in 0..12 {
            for a in 0..N_EAS {
                let mut acc = 0.0_f64;
                for b_idx in 0..N_EAS {
                    acc += k_ua[i][b_idx] * k_aa_inv[b_idx][a];
                }
                k_ua_aa_inv[i][a] = acc;
            }
        }

        // K_cond = K_uu − EAS_SCALE · K_uα · K_αα⁻¹ · K_uαᵀ.
        let mut k_cond = k_uu;
        for i in 0..12 {
            for j in 0..12 {
                let mut acc = 0.0_f64;
                for a in 0..N_EAS {
                    acc += k_ua_aa_inv[i][a] * k_ua[j][a];
                }
                k_cond[i][j] -= EAS_SCALE * acc;
            }
        }

        // Final stiffness = condensed membrane + drilling penalty.
        for i in 0..12 {
            for j in 0..12 {
                k_e[i][j] = k_cond[i][j] + k_drill[i][j];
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
        const GAUSS_EAS: [(f64, f64); 4] = [(-GAUSS_COORD, -GAUSS_COORD), (GAUSS_COORD, -GAUSS_COORD), (GAUSS_COORD, GAUSS_COORD), (-GAUSS_COORD, GAUSS_COORD)];
        let mut k_ua = [[0.0_f64; 7]; 12];
        let mut k_aa = [[0.0_f64; 7]; 7];
        for &(xi, eta) in &GAUSS_EAS {
            let mbg = membrane_b_at(self, xi, eta);
            let m = eas_mode_matrix(xi, eta);
            for i in 0..12 { for a in 0..7 {
                let mut acc = 0.0;
                for r in 0..3 { for c in 0..3 { acc += mbg.b[r * 12 + i] * self.d[r][c] * m[c][a]; } }
                k_ua[i][a] += acc * mbg.det_j * self.thickness;
            } }
            for a in 0..7 { for b_idx in 0..7 {
                let mut acc = 0.0;
                for r in 0..3 { for c in 0..3 { acc += m[r][a] * self.d[r][c] * m[c][b_idx]; } }
                k_aa[a][b_idx] += acc * mbg.det_j * self.thickness;
            } }
        }
        let mut rhs_a = [0.0_f64; 7];
        for a in 0..7 { for i in 0..12 { rhs_a[a] -= k_ua[i][a] * u_e[i]; } }
        let alpha = solve_7x7(&k_aa, &rhs_a);
        let mb = membrane_b_at(self, 0.0, 0.0);
        let m0 = eas_mode_matrix(0.0, 0.0);
        let mut eps = [0.0_f64; 3];
        for row in 0..3 {
            for col in 0..12 { eps[row] += mb.b[row * 12 + col] * u_e[col]; }
            for a in 0..7 { eps[row] += m0[row][a] * alpha[a]; }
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

fn solve_7x7(a: &[[f64; 7]; 7], b: &[f64; 7]) -> [f64; 7] {
    let mut aug = [[0.0_f64; 8]; 7];
    for r in 0..7 { for c in 0..7 { aug[r][c] = a[r][c]; } aug[r][7] = b[r]; }
    for col in 0..7 {
        let mut piv = col;
        for r in (col + 1)..7 { if aug[r][col].abs() > aug[piv][col].abs() { piv = r; } }
        if aug[piv][col].abs() < 1e-24 { return [0.0; 7]; }
        aug.swap(col, piv);
        for r in (col + 1)..7 {
            let f = aug[r][col] / aug[col][col];
            for c in col..8 { aug[r][c] -= f * aug[col][c]; }
        }
    }
    let mut x = [0.0_f64; 7];
    for r in (0..7).rev() {
        let mut sum = aug[r][7];
        for c in (r + 1)..7 { sum -= aug[r][c] * x[c]; }
        x[r] = sum / aug[r][r];
    }
    x
}
