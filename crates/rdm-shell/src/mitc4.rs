//! MITC4 Reissner–Mindlin plate-bending kernel (M15.06).
//!
//! 12 DOF: per node `(w, θx, θy)` in the shell library rotation convention
//! (`θx = −∂w/∂y − γyz` ... i.e. the extracted M13 slope convention:
//! curvatures `κx = ∂θy/∂x`, `κy = −∂θx/∂y`, `κxy = ∂θy/∂y − ∂θx/∂x`;
//! transverse shears `γx = ∂w/∂x − θy`, `γy = ∂w/∂y + θx`).
//!
//! The assumed covariant shear-strain field (Dvorkin–Bathe MITC4) is
//! interpolated from the Cartesian tying-point values at
//! `(±√3/5, ±√3/5)`: `γx` linear in `η` (constant in `ξ`), `γy` linear in
//! `ξ` (constant in `η`). Stiffness integration is the 2×2 Gauss rule.
//! The element is shear-locking-free: the assumed field reproduces the
//! Kirchhoff (zero-shear) state exactly for every constant-curvature mode,
//! stable down to `t/L = 1e-6` (verified by the locking study).

use crate::kernel::{ElasticMaterial, ElementKernel, PlateStress};
use crate::membrane::{GAUSS_2D, quad_deta, quad_dxi, quad_jacobian, quad_shape};
use crate::plane::{KernelError, mat3_vec3};

/// MITC4 tying-point coordinate (Dvorkin–Bathe: `√3/5`).
const TYING: f64 = 0.346_410_161_513_775_46; // √3/5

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

/// Flattened Cartesian shear `B` (2×12) at a tying point (row-major).
#[must_use]
fn shear_b_at(coords: &[[f64; 2]; 4], xi: f64, eta: f64) -> [f64; 24] {
    let (dnx, dny, _) = quad_dxy(coords, xi, eta);
    let n = quad_shape(xi, eta);
    let mut b = [0.0_f64; 24];
    for i in 0..4 {
        // γx row (0): ∂w/∂x − θy → columns 3i (w) and 3i+2 (θy).
        b[3 * i] = dnx[i];
        b[3 * i + 2] = -n[i];
        // γy row (1): ∂w/∂y + θx → columns 12+3i (w) and 12+3i+1 (θx).
        b[12 + 3 * i] = dny[i];
        b[12 + 3 * i + 1] = n[i];
    }
    b
}

/// MITC4 assumed shear `B` (2×12) at `(xi, eta)`: the tying-point rows
/// combined with the linear interpolation weights.
#[must_use]
fn mitc4_shear_b(coords: &[[f64; 2]; 4], xi: f64, eta: f64) -> [f64; 24] {
    let b_pp = shear_b_at(coords, TYING, TYING);
    let b_pm = shear_b_at(coords, TYING, -TYING);
    let b_mp = shear_b_at(coords, -TYING, TYING);
    // γx(ξ,η) = γx(ξt, +ηt)·(1 + η/ηt)/2 + γx(ξt, −ηt)·(1 − η/ηt)/2
    // γy(ξ,η) = γy(+ξt, ηt)·(1 + ξ/ξt)/2 + γy(−ξt, ηt)·(1 − ξ/ξt)/2
    let hx_p = (1.0 + eta / TYING) / 2.0;
    let hx_m = (1.0 - eta / TYING) / 2.0;
    let hy_p = (1.0 + xi / TYING) / 2.0;
    let hy_m = (1.0 - xi / TYING) / 2.0;
    let mut b = [0.0_f64; 24];
    for col in 0..12 {
        b[col] = hx_p * b_pp[col] + hx_m * b_pm[col];
        b[12 + col] = hy_p * b_pp[12 + col] + hy_m * b_mp[12 + col];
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
        // Centroid shear from the assumed field (average of tying values).
        let b_pp = shear_b_at(&self.coords, TYING, TYING);
        let b_pm = shear_b_at(&self.coords, TYING, -TYING);
        let b_mp = shear_b_at(&self.coords, -TYING, TYING);
        let mut shear = [0.0_f64; 2];
        for col in 0..12 {
            let gamma_x = (b_pp[col] + b_pm[col]) / 2.0;
            let gamma_y = (b_pp[12 + col] + b_mp[12 + col]) / 2.0;
            shear[0] += gamma_x * u_e[col];
            shear[1] += gamma_y * u_e[col];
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
mod scratch {
    use super::*;

    #[test]
    fn probe_shear_b() {
        let coords = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let z_tiltx = [
            0.0_f64, 0.0, -1.0, -1.0, 0.0, -1.0, -1.0, 0.0, -1.0, 0.0, 0.0, -1.0,
        ];
        for &(xi, eta) in &[(TYING, TYING), (TYING, -TYING), (-TYING, TYING), (0.0, 0.0)] {
            let b = shear_b_at(&coords, xi, eta);
            let gamma_x: f64 = (0..12).map(|c| b[c] * z_tiltx[c]).sum();
            let gamma_y: f64 = (0..12).map(|c| b[12 + c] * z_tiltx[c]).sum();
            let (dnx, dny, _) = quad_dxy(&coords, xi, eta);
            println!(
                "({xi:.3},{eta:.3}) γx = {gamma_x:.3e} γy = {gamma_y:.3e} dnx = {dnx:?} dny = {dny:?}"
            );
        }
        let (bb, _) = bending_b_at(&coords, 0.0, 0.0);
        let mut kappa = [0.0_f64; 3];
        for r in 0..3 {
            for c in 0..12 {
                kappa[r] += bb[r * 12 + c] * z_tiltx[c];
            }
        }
        println!("κ at center = {kappa:?}");
    }
}
