//! MITC4 Reissner–Mindlin plate-bending kernel (M15.06).
//!
//! 12 DOF: per node `(w, θx, θy)` in the shell library rotation convention
//! (`θx = −∂w/∂y − γyz` ... i.e. the extracted M13 slope convention:
//! curvatures `κx = ∂θy/∂x`, `κy = −∂θx/∂y`, `κxy = ∂θy/∂y − ∂θx/∂x`;
//! transverse shears `γx = ∂w/∂x − θy`, `γy = ∂w/∂y + θx`).
//!
//! The assumed covariant shear-strain field (Dvorkin–Bathe MITC4) is
//! interpolated from the covariant tying-point values at the edge midpoints
//! (Dvorkin–Bathe; Ko–Lee–Bathe 2016 Eq. 5): `ε̃_r` at `(0, ±1)` (linear in `η`,
//! constant in `ξ`), `ε̃_s` at `(±1, 0)` (linear in `ξ`, constant in `η`).
//! Stiffness integration is the 2×2 Gauss rule.
//! The element is shear-locking-free: the assumed field reproduces the
//! Kirchhoff (zero-shear) state exactly for every constant-curvature mode,
//! stable down to `t/L = 1e-6` (verified by the locking study).

use crate::kernel::{ElasticMaterial, ElementKernel, PlateStress};
use crate::membrane::{GAUSS_2D, quad_deta, quad_dxi, quad_jacobian, quad_shape};
use crate::plane::{KernelError, mat3_vec3};

/// MITC4 plate-bending/shear kernel (12 DOF: `(w, θx, θy)` per node).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mitc4Kernel {
    coords: [[f64; 2]; 4],
    d_b: [[f64; 3]; 3],
    d_s: [[f64; 2]; 2],
    thickness: f64,
    rho: f64,
}

impl Mitc4Kernel {
    /// Builds the kernel from the 4 corner coordinates (m, CCW) and the
    /// material (bending matrix + shear rigidity derived internally).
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
                message: "MITC4 quad has zero area".to_owned(),
            });
        }
        Ok(Self {
            coords,
            d_b: material.bending_matrix(thickness),
            d_s: material.shear_rigidity(thickness),
            thickness,
            rho: material.rho,
        })
    }

    /// Consistent nodal moment loads of a constant bending-moment field
    /// `m0 = (mx, my, mxy)` (N·m/m, element LOCAL frame): `f = ∫ B_bᵀ·m0 dA`
    /// with the same bending `B` and 2×2 Gauss rule as the stiffness
    /// (energy-consistent; exact for constant `m0` on parallelogram quads,
    /// where `B_b` is linear). Drives the M15.28 thermal-gradient assembly.
    #[must_use]
    pub(crate) fn thermal_moment_load(&self, m0: [f64; 3]) -> [f64; 12] {
        let mut f = [0.0_f64; 12];
        for &(xi, eta) in &GAUSS_2D {
            let (b, det) = bending_b_at(&self.coords, xi, eta);
            for i in 0..12 {
                for r in 0..3 {
                    f[i] += b[r * 12 + i] * m0[r] * det;
                }
            }
        }
        f
    }
}

/// Cartesian derivatives of the bilinear shape functions at `(xi, eta)`.
#[must_use]
pub fn quad_dxy(coords: &[[f64; 2]; 4], xi: f64, eta: f64) -> ([f64; 4], [f64; 4], f64) {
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
    let det = j00 * j11 - j01 * j10;
    let inv = if det.abs() > f64::EPSILON {
        1.0 / det
    } else {
        0.0
    };
    let mut dnx = [0.0_f64; 4];
    let mut dny = [0.0_f64; 4];
    for i in 0..4 {
        dnx[i] = inv * (j11 * dn_dxi[i] - j10 * dn_deta[i]);
        dny[i] = inv * (-j01 * dn_dxi[i] + j00 * dn_deta[i]);
    }
    (dnx, dny, det)
}

/// Flattened bending `B` (3×12) at `(xi, eta)` (row-major: row·12 + col).
#[must_use]
fn bending_b_at(coords: &[[f64; 2]; 4], xi: f64, eta: f64) -> ([f64; 36], f64) {
    let (dnx, dny, det) = quad_dxy(coords, xi, eta);
    let mut b = [0.0_f64; 36];
    for i in 0..4 {
        // κx row (0): ∂θy/∂x → column 3i+2.
        b[3 * i + 2] = dnx[i];
        // κy row (1): −∂θx/∂y → column 3i+1.
        b[12 + 3 * i + 1] = -dny[i];
        // κxy row (2): ∂θy/∂y − ∂θx/∂x → columns 3i+1 and 3i+2.
        b[24 + 3 * i + 1] = -dnx[i];
        b[24 + 3 * i + 2] = dny[i];
    }
    (b, det)
}

/// One row pair of the COVARIANT shear operators at `(xi, eta)`: the
/// flattened rows of `ε̃_r = γx·x,ξ + γy·y,ξ` and `ε̃_s = γx·x,η + γy·y,η`
/// over the 12 DOFs (w, θx, θy per node), plus the Jacobian inverse entries.
#[must_use]
fn covariant_shear_rows(coords: &[[f64; 2]; 4], xi: f64, eta: f64) -> ([f64; 12], [f64; 12], f64) {
    let (dnx, dny, det) = quad_dxy(coords, xi, eta);
    let n = quad_shape(xi, eta);
    // Jacobian columns: (x,ξ, y,ξ) and (x,η, y,η) recoverable from dnx/dny
    // via the inverse; recompute directly for clarity.
    let dn_dxi = quad_dxi(xi, eta);
    let dn_deta = quad_deta(xi, eta);
    let mut x_xi = 0.0_f64;
    let mut y_xi = 0.0_f64;
    let mut x_eta = 0.0_f64;
    let mut y_eta = 0.0_f64;
    for i in 0..4 {
        x_xi += dn_dxi[i] * coords[i][0];
        y_xi += dn_dxi[i] * coords[i][1];
        x_eta += dn_deta[i] * coords[i][0];
        y_eta += dn_deta[i] * coords[i][1];
    }
    // ε̃_r row: γx·x,ξ + γy·y,ξ.
    let mut b_r = [0.0_f64; 12];
    // ε̃_s row: γx·x,η + γy·y,η.
    let mut b_s = [0.0_f64; 12];
    for i in 0..4 {
        b_r[3 * i] = dnx[i] * x_xi + dny[i] * y_xi;
        b_r[3 * i + 1] = n[i] * y_xi;
        b_r[3 * i + 2] = -n[i] * x_xi;
        b_s[3 * i] = dnx[i] * x_eta + dny[i] * y_eta;
        b_s[3 * i + 1] = n[i] * y_eta;
        b_s[3 * i + 2] = -n[i] * x_eta;
    }
    (b_r, b_s, det)
}

/// MITC4 assumed shear `B` (2×12) at `(xi, eta)`: the COVARIANT shear
/// strains (Dvorkin–Bathe) are interpolated from the edge-midpoint values
/// `(0, ±1)` / `(±1, 0)` — `ε̃_r` linear in `η` (constant in `ξ`), `ε̃_s` linear
/// in `ξ` (constant in `η`) — and converted back to Cartesian components
/// with the pointwise inverse Jacobian. Interpolating the Cartesian
/// components directly is only equivalent for local-frame-aligned
/// rectangles and contaminates the assumed field on skewed quads.
#[must_use]
fn mitc4_shear_b(coords: &[[f64; 2]; 4], xi: f64, eta: f64) -> [f64; 24] {
    // Dvorkin–Bathe MITC4: collocate ε̃_r at the η = ±1 edge midpoints (ξ = 0)
    // and ε̃_s at the ξ = ±1 edge midpoints (η = 0), then interpolate linearly.
    let (b_r_top, _, _) = covariant_shear_rows(coords, 0.0, 1.0);
    let (b_r_bot, _, _) = covariant_shear_rows(coords, 0.0, -1.0);
    let (_, b_s_right, _) = covariant_shear_rows(coords, 1.0, 0.0);
    let (_, b_s_left, _) = covariant_shear_rows(coords, -1.0, 0.0);
    let hx_p = f64::midpoint(1.0, eta);
    let hx_m = (1.0 - eta) / 2.0;
    let hy_p = f64::midpoint(1.0, xi);
    let hy_m = (1.0 - xi) / 2.0;
    let mut b_r = [0.0_f64; 12];
    let mut b_s = [0.0_f64; 12];
    for col in 0..12 {
        b_r[col] = hx_p * b_r_top[col] + hx_m * b_r_bot[col];
        b_s[col] = hy_p * b_s_right[col] + hy_m * b_s_left[col];
    }
    // Covariant → Cartesian at (xi, eta): [γx; γy] = J⁻¹ · [ε̃_r; ε̃_s]
    // with J = [[x,ξ, y,ξ], [x,η, y,η]] and det from quad_dxy.
    let (_, _, det) = quad_dxy(coords, xi, eta);
    let inv = if det.abs() > f64::EPSILON {
        1.0 / det
    } else {
        0.0
    };
    let dn_dxi = quad_dxi(xi, eta);
    let dn_deta = quad_deta(xi, eta);
    let mut x_xi = 0.0_f64;
    let mut y_xi = 0.0_f64;
    let mut x_eta = 0.0_f64;
    let mut y_eta = 0.0_f64;
    for i in 0..4 {
        x_xi += dn_dxi[i] * coords[i][0];
        y_xi += dn_dxi[i] * coords[i][1];
        x_eta += dn_deta[i] * coords[i][0];
        y_eta += dn_deta[i] * coords[i][1];
    }
    let mut b = [0.0_f64; 24];
    for col in 0..12 {
        // γx = ( y,η·ε̃_r − y,ξ·ε̃_s ) / det
        b[col] = inv * (y_eta * b_r[col] - y_xi * b_s[col]);
        // γy = ( −x,η·ε̃_r + x,ξ·ε̃_s ) / det
        b[12 + col] = inv * (-x_eta * b_r[col] + x_xi * b_s[col]);
    }
    b
}

impl ElementKernel<12> for Mitc4Kernel {
    type Stress = PlateStress;

    fn stiffness(&self, k_e: &mut [[f64; 12]; 12]) {
        *k_e = [[0.0_f64; 12]; 12];
        for &(xi, eta) in &GAUSS_2D {
            let (b_bend, det) = bending_b_at(&self.coords, xi, eta);
            for i in 0..12 {
                for j in 0..12 {
                    let mut acc = 0.0_f64;
                    for r in 0..3 {
                        for c in 0..3 {
                            acc += b_bend[r * 12 + i] * self.d_b[r][c] * b_bend[c * 12 + j];
                        }
                    }
                    k_e[i][j] += acc * det;
                }
            }
            let b_shear = mitc4_shear_b(&self.coords, xi, eta);
            for i in 0..12 {
                for j in 0..12 {
                    let mut acc = 0.0_f64;
                    for r in 0..2 {
                        for c in 0..2 {
                            acc += b_shear[r * 12 + i] * self.d_s[r][c] * b_shear[c * 12 + j];
                        }
                    }
                    k_e[i][j] += acc * det;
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
                    let translational = self.rho * self.thickness * n[i] * n[j] * det;
                    let rotational = self.rho * self.thickness.powi(3) / 12.0 * n[i] * n[j] * det;
                    m_e[3 * i][3 * j] += translational;
                    m_e[3 * i + 1][3 * j + 1] += rotational;
                    m_e[3 * i + 2][3 * j + 2] += rotational;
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
                f_e[3 * i] += load[2] * n[i] * det;
            }
        }
    }

    fn recover_stress(&self, u_e: &[f64; 12]) -> PlateStress {
        // Centroid curvatures (bilinear rotation interpolation).
        let (b_bend, _) = bending_b_at(&self.coords, 0.0, 0.0);
        let mut kappa = [0.0_f64; 3];
        for (row, o) in kappa.iter_mut().enumerate() {
            for col in 0..12 {
                *o += b_bend[row * 12 + col] * u_e[col];
            }
        }
        // Centroid shear from the assumed covariant field (converted to
        // Cartesian at the centroid).
        let b_shear = mitc4_shear_b(&self.coords, 0.0, 0.0);
        let mut shear = [0.0_f64; 2];
        for col in 0..12 {
            shear[0] += b_shear[col] * u_e[col];
            shear[1] += b_shear[12 + col] * u_e[col];
        }
        PlateStress {
            m: mat3_vec3(&self.d_b, &kappa),
            v: [
                self.d_s[0][0] * shear[0] + self.d_s[0][1] * shear[1],
                self.d_s[1][0] * shear[0] + self.d_s[1][1] * shear[1],
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Mitc4Kernel;
    use crate::kernel::{ElasticMaterial, ElementKernel};

    /// FINAL-MATH-01: MITC4 must reproduce the Kirchhoff zero-shear state of a
    /// constant-curvature field exactly, even on skewed quads (Dvorkin–Bathe
    /// edge-midpoint tying; Ko–Lee–Bathe 2016, Eq. 5). Pure bending κx=1:
    /// w=x²/2, θy=x, θx=0 ⇒ exact transverse shear force (0,0).
    #[test]
    fn pure_bending_zero_assumed_shear_on_skewed_quads() {
        let mat = ElasticMaterial {
            e: 1.0e7,
            nu: 0.3,
            rho: 0.0,
        };
        let quads = [
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            [[0.0, 0.0], [2.0, 0.0], [2.5, 1.0], [0.5, 1.0]],
            [[0.0, 0.0], [2.0, 0.0], [1.7, 1.0], [0.2, 0.9]],
        ];
        for coords in quads {
            let kernel = Mitc4Kernel::new(coords, mat, 0.01).expect("valid quad");
            let mut u = [0.0_f64; 12];
            for (i, &[x, _y]) in coords.iter().enumerate() {
                u[3 * i] = 0.5 * x * x; // w = x²/2
                u[3 * i + 2] = x; // θy = x ; θx = 0
            }
            let s = kernel.recover_stress(&u);
            assert!(s.v[0].abs() < 1.0e-9, "spurious Vx = {}", s.v[0]);
            assert!(s.v[1].abs() < 1.0e-9, "spurious Vy = {}", s.v[1]);
        }
    }
}
