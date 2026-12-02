//! Plane-continuum kernels: CST (3-node) and LST (6-node) triangles (M15.01).
//!
//! Extracted verbatim from the M13 `rdm-solver::fem2d` implementation
//! (diff = moves, not rewrites): constant/linear-strain plane elasticity
//! with strict SI units, now exposed through the allocation-free
//! [`ElementKernel`] trait. DOF order: node-major `(ux, uy)` — corners
//! first, then the three deduplicated mid-side nodes for LST.

use crate::kernel::{ElementKernel, MembraneStress};

/// Kernel construction failures (degenerate geometry).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum KernelError {
    /// The element has (near) zero area.
    #[error("degenerate element: {message}")]
    Degenerate {
        /// Explanation.
        message: String,
    },
}

/// Doubled unsigned area `2·A` of the triangle `(a, b, c)` (m²).
#[must_use]
pub fn doubled_area(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Unsigned triangle area (m²).
#[must_use]
pub fn triangle_area(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    doubled_area(a, b, c).abs() / 2.0
}

/// Constant-strain triangle plane kernel (6 DOF: `ux, uy` per node).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CstPlaneKernel {
    coords: [[f64; 2]; 3],
    /// Plane stress-strain matrix (Pa).
    d: [[f64; 3]; 3],
    thickness: f64,
    area: f64,
    rho: f64,
}

impl CstPlaneKernel {
    /// Builds the kernel from the 3 corner coordinates (m), the plane
    /// stress-strain matrix (Pa), the thickness (m) and the density
    /// (kg/m³, `0` allowed).
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::Degenerate`] for (near) zero-area triangles.
    pub fn new(
        coords: [[f64; 2]; 3],
        d: [[f64; 3]; 3],
        thickness: f64,
        rho: f64,
    ) -> Result<Self, KernelError> {
        let area = triangle_area(coords[0], coords[1], coords[2]);
        if !(area > f64::EPSILON && area.is_finite()) {
            return Err(KernelError::Degenerate {
                message: "CST triangle has zero area".to_owned(),
            });
        }
        Ok(Self {
            coords,
            d,
            thickness,
            area,
            rho,
        })
    }
}

impl ElementKernel<6> for CstPlaneKernel {
    type Stress = MembraneStress;

    fn stiffness(&self, k_e: &mut [[f64; 6]; 6]) {
        *k_e = [[0.0_f64; 6]; 6];
        // Constant flattened B (3×6) over the element.
        // Signed doubled area for correct orientation handling in B matrix.
        let doubled = (self.coords[1][0] - self.coords[0][0])
            * (self.coords[2][1] - self.coords[0][1])
            - (self.coords[2][0] - self.coords[0][0]) * (self.coords[1][1] - self.coords[0][1]);
        let bx = [
            self.coords[1][1] - self.coords[2][1],
            self.coords[2][1] - self.coords[0][1],
            self.coords[0][1] - self.coords[1][1],
        ];
        let by = [
            self.coords[2][0] - self.coords[1][0],
            self.coords[0][0] - self.coords[2][0],
            self.coords[1][0] - self.coords[0][0],
        ];
        let mut b = [0.0_f64; 18];
        for i in 0..3 {
            b[2 * i] = bx[i] / doubled;
            b[6 + 2 * i + 1] = by[i] / doubled;
            b[12 + 2 * i] = by[i] / doubled;
            b[12 + 2 * i + 1] = bx[i] / doubled;
        }
        accumulate_btb_dbb(k_e, &b, &self.d, self.thickness * self.area);
    }

    fn mass(&self, m_e: &mut [[f64; 6]; 6]) {
        *m_e = [[0.0_f64; 6]; 6];
        // Consistent mass of the linear triangle: ρ·t·∫Ni·Nj dA.
        for i in 0..3 {
            for j in 0..3 {
                let integral = if i == j {
                    self.area / 6.0
                } else {
                    self.area / 12.0
                };
                let value = self.rho * self.thickness * integral;
                m_e[2 * i][2 * j] = value;
                m_e[2 * i + 1][2 * j + 1] = value;
            }
        }
    }

    fn consistent_load(&self, load: [f64; 3], f_e: &mut [f64; 6]) {
        *f_e = [0.0_f64; 6];
        let share = self.area / 3.0;
        for i in 0..3 {
            f_e[2 * i] = load[0] * share;
            f_e[2 * i + 1] = load[1] * share;
        }
    }

    fn recover_stress(&self, u_e: &[f64; 6]) -> MembraneStress {
        // Signed doubled area for correct orientation handling in B matrix.
        let doubled = (self.coords[1][0] - self.coords[0][0])
            * (self.coords[2][1] - self.coords[0][1])
            - (self.coords[2][0] - self.coords[0][0]) * (self.coords[1][1] - self.coords[0][1]);
        let bx = [
            self.coords[1][1] - self.coords[2][1],
            self.coords[2][1] - self.coords[0][1],
            self.coords[0][1] - self.coords[1][1],
        ];
        let by = [
            self.coords[2][0] - self.coords[1][0],
            self.coords[0][0] - self.coords[2][0],
            self.coords[1][0] - self.coords[0][0],
        ];
        let mut eps = [0.0_f64; 3];
        let mut uy_x = 0.0_f64;
        let mut ux_y = 0.0_f64;
        for i in 0..3 {
            let dnx = bx[i] / doubled;
            let dny = by[i] / doubled;
            eps[0] += dnx * u_e[2 * i];
            eps[1] += dny * u_e[2 * i + 1];
            eps[2] += dny * u_e[2 * i] + dnx * u_e[2 * i + 1];
            uy_x += dnx * u_e[2 * i + 1];
            ux_y += dny * u_e[2 * i];
        }
        let omega = (uy_x - ux_y) / 2.0;
        MembraneStress {
            sigma: mat3_vec3(&self.d, &eps),
            omega,
        }
    }
}

/// Linear-strain triangle plane kernel (12 DOF: corners + mid-sides).
#[derive(Debug, Clone, PartialEq)]
pub struct LstPlaneKernel {
    coords: [[f64; 2]; 6],
    /// Plane stress-strain matrix (Pa).
    d: [[f64; 3]; 3],
    thickness: f64,
    area: f64,
    rho: f64,
}

impl LstPlaneKernel {
    /// Builds the kernel from the 3 corner + 3 mid-side coordinates (m).
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::Degenerate`] for (near) zero-area triangles
    /// or when mid-side nodes deviate from straight-edge midpoints by more
    /// than `1e-6 * char_len`.
    pub fn new(
        coords: [[f64; 2]; 6],
        d: [[f64; 3]; 3],
        thickness: f64,
        rho: f64,
    ) -> Result<Self, KernelError> {
        let area = triangle_area(coords[0], coords[1], coords[2]);
        if !(area > f64::EPSILON && area.is_finite()) {
            return Err(KernelError::Degenerate {
                message: "LST triangle has zero area".to_owned(),
            });
        }
        // Mid-side validation: nodes 3,4,5 must lie on the straight edges
        // between corners (0,1), (1,2), (2,0) within tolerance.
        let char_len = (area * 2.0).sqrt().max(1.0);
        let tol = 1e-6 * char_len;
        let mid_expected = [
            [
                f64::midpoint(coords[0][0], coords[1][0]),
                f64::midpoint(coords[0][1], coords[1][1]),
            ],
            [
                f64::midpoint(coords[1][0], coords[2][0]),
                f64::midpoint(coords[1][1], coords[2][1]),
            ],
            [
                f64::midpoint(coords[2][0], coords[0][0]),
                f64::midpoint(coords[2][1], coords[0][1]),
            ],
        ];
        for (i, expected) in mid_expected.iter().enumerate() {
            let actual = coords[3 + i];
            let dx = actual[0] - expected[0];
            let dy = actual[1] - expected[1];
            if (dx * dx + dy * dy).sqrt() > tol {
                return Err(KernelError::Degenerate {
                    message: format!("LST mid-side node {i} deviates from straight edge midpoint"),
                });
            }
        }
        Ok(Self {
            coords,
            d,
            thickness,
            area,
            rho,
        })
    }
}

impl ElementKernel<12> for LstPlaneKernel {
    type Stress = MembraneStress;

    fn stiffness(&self, k_e: &mut [[f64; 12]; 12]) {
        *k_e = [[0.0_f64; 12]; 12];
        // 3-point edge-midpoint quadrature (exact for the quadratic B).
        // Use absolute Jacobian determinant for integration weights.
        let gps = [(0.5, 0.0), (0.5, 0.5), (0.0, 0.5)];
        for (r, s) in gps {
            let (b, det_j) = lst_b_matrix(&self.coords, r, s);
            accumulate_btb_dbb(k_e, &b, &self.d, self.thickness * det_j.abs() / 6.0);
        }
    }

    fn mass(&self, m_e: &mut [[f64; 12]; 12]) {
        *m_e = [[0.0_f64; 12]; 12];
        // T6 row-sum lumping: int N_corner dA = 0, int N_mid dA = A/3.
        let value = self.rho * self.thickness * self.area / 3.0;
        for i in 3..6 {
            m_e[2 * i][2 * i] = value;
            m_e[2 * i + 1][2 * i + 1] = value;
        }
    }

    fn consistent_load(&self, load: [f64; 3], f_e: &mut [f64; 12]) {
        *f_e = [0.0_f64; 12];
        // Quadratic edges take the consistent corner 0 + mid-side A/3 split.
        let share = self.area / 3.0;
        for i in 3..6 {
            f_e[2 * i] = load[0] * share;
            f_e[2 * i + 1] = load[1] * share;
        }
    }

    fn recover_stress(&self, u_e: &[f64; 12]) -> MembraneStress {
        let (b, _) = lst_b_matrix(&self.coords, 1.0 / 3.0, 1.0 / 3.0);
        let mut eps = [0.0_f64; 3];
        for row in 0..3 {
            for col in 0..12 {
                eps[row] += b[row * 12 + col] * u_e[col];
            }
        }
        let mut ux_y = 0.0_f64;
        for i in 0..6 {
            ux_y += b[6 + 2 * i + 1] * u_e[2 * i];
        }
        let mut uy_x = 0.0_f64;
        for i in 0..6 {
            uy_x += b[2 * i] * u_e[2 * i + 1];
        }
        MembraneStress {
            sigma: mat3_vec3(&self.d, &eps),
            omega: (uy_x - ux_y) / 2.0,
        }
    }
}

/// LST shape-function derivative matrix (flattened 3×12) at `(r, s)` plus
/// the signed Jacobian determinant. (Moved from `fem2d.rs`.)
#[must_use]
pub fn lst_b_matrix(coords: &[[f64; 2]; 6], r: f64, s: f64) -> ([f64; 36], f64) {
    let l1 = 1.0 - r - s;
    let dn_dr = [
        1.0 - 4.0 * l1,
        4.0 * r - 1.0,
        0.0,
        4.0 * (l1 - r),
        4.0 * s,
        -4.0 * s,
    ];
    let dn_ds = [
        1.0 - 4.0 * l1,
        0.0,
        4.0 * s - 1.0,
        -4.0 * r,
        4.0 * r,
        4.0 * (l1 - s),
    ];
    let j00 = coords[1][0] - coords[0][0];
    let j01 = coords[2][0] - coords[0][0];
    let j10 = coords[1][1] - coords[0][1];
    let j11 = coords[2][1] - coords[0][1];
    let det = j00 * j11 - j01 * j10;
    let inv = if det.abs() > f64::EPSILON {
        1.0 / det
    } else {
        0.0
    };
    let mut b_flat = [0.0_f64; 36];
    for i in 0..6 {
        let dn_x = inv * (j11 * dn_dr[i] - j10 * dn_ds[i]);
        let dn_y = inv * (j00 * dn_ds[i] - j01 * dn_dr[i]);
        b_flat[2 * i] = dn_x;
        b_flat[12 + 2 * i + 1] = dn_y;
        b_flat[24 + 2 * i] = dn_y;
        b_flat[24 + 2 * i + 1] = dn_x;
    }
    (b_flat, det)
}

/// Accumulates `k += scale · Bᵀ·D·B` for a flattened row-major `B`.
fn accumulate_btb_dbb<const N: usize>(
    k: &mut [[f64; N]; N],
    b: &[f64],
    d: &[[f64; 3]; 3],
    scale: f64,
) {
    let cols = N;
    for i in 0..cols {
        for j in 0..cols {
            let mut acc = 0.0_f64;
            for r in 0..3 {
                for c in 0..3 {
                    acc += b[r * cols + i] * d[r][c] * b[c * cols + j];
                }
            }
            k[i][j] += acc * scale;
        }
    }
}

/// `D · v` for a 3×3 matrix and a 3-vector. (Moved from `fem2d.rs`.)
#[must_use]
pub(crate) fn mat3_vec3(d: &[[f64; 3]; 3], v: &[f64; 3]) -> [f64; 3] {
    let mut out = [0.0_f64; 3];
    for (r, o) in out.iter_mut().enumerate() {
        *o = d[r][0] * v[0] + d[r][1] * v[1] + d[r][2] * v[2];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kernel::ElasticMaterial;
    use approx::assert_abs_diff_eq;

    #[test]
    fn lst_lumped_mass_and_load_equal_rho_t_a_and_p_a() {
        let coords = [
            [0., 0.],
            [1., 0.],
            [0., 1.],
            [0.5, 0.],
            [0.5, 0.5],
            [0., 0.5],
        ];
        let mat = ElasticMaterial {
            e: 210e9,
            nu: 0.3,
            rho: 7850.,
        }
        .plane_stress_matrix();
        let k = LstPlaneKernel::new(coords, mat, 0.01, 7850.).unwrap();
        let mut m = [[0.0; 12]; 12];
        k.mass(&mut m);
        let tot: f64 = (0..6).map(|i| m[2 * i][2 * i]).sum();
        assert_abs_diff_eq!(tot, 7850. * 0.01 * 0.5, epsilon = 1e-9);
        for i in 0..3 {
            assert_abs_diff_eq!(m[2 * i][2 * i], 0.0, epsilon = 1e-12);
        }
        let mut f = [0.0; 12];
        k.consistent_load([1000., 0., 0.], &mut f);
        let sx: f64 = (0..6).map(|i| f[2 * i]).sum();
        assert_abs_diff_eq!(sx, 1000. * 0.5, epsilon = 1e-9);
    }

    #[test]
    fn cst_recover_stress_parity_cw_vs_ccw() {
        let d = ElasticMaterial {
            e: 210e9,
            nu: 0.3,
            rho: 7850.,
        }
        .plane_stress_matrix();
        // CCW triangle
        let c_ccw = [[0., 0.], [1., 0.], [0., 1.]];
        let k_ccw = CstPlaneKernel::new(c_ccw, d, 0.01, 7850.).unwrap();
        // CW triangle (same geometry, reversed orientation)
        let c_cw = [[0., 0.], [0., 1.], [1., 0.]];
        let k_cw = CstPlaneKernel::new(c_cw, d, 0.01, 7850.).unwrap();
        // Unit displacement field: ux = x, uy = y -> constant strain (1, 1, 0)
        let u_ccw = [0., 0., 1., 0., 0., 1.]; // node 0: (0,0), node 1: (1,0), node 2: (0,1)
        let u_cw = [0., 0., 0., 1., 1., 0.]; // node 0: (0,0), node 1: (0,1), node 2: (1,0)
        let stress_ccw = k_ccw.recover_stress(&u_ccw);
        let stress_cw = k_cw.recover_stress(&u_cw);
        // The stress should be identical (material is isotropic, strain is same)
        assert_abs_diff_eq!(stress_ccw.sigma[0], stress_cw.sigma[0], epsilon = 1e-12);
        assert_abs_diff_eq!(stress_ccw.sigma[1], stress_cw.sigma[1], epsilon = 1e-12);
        assert_abs_diff_eq!(stress_ccw.sigma[2], stress_cw.sigma[2], epsilon = 1e-12);
    }
}
