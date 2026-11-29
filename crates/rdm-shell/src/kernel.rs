//! Element kernel contracts for the RDM Studio shell library (M15.03).
//!
//! Every element in [`crate`] implements [`ElementKernel`] as a set of pure
//! functions over fixed-size arrays: no `Vec`, no `Box`, no heap allocation
//! inside element assembly loops. The DOF count is a compile-time const
//! generic, so callers keep their own `[[f64; N]; N]` scratch buffers on the
//! stack and the optimizer sees fully static loop bounds.

/// Isotropic linear-elastic material with density (strict SI).
///
/// `e` in Pa, `nu` dimensionless, `rho` in kg/m³ (mass kernels; `0.0` is
/// allowed for pure stiffness use cases such as the M13 2D solvers).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElasticMaterial {
    /// Young's modulus (Pa).
    pub e: f64,
    /// Poisson's ratio (–).
    pub nu: f64,
    /// Mass density (kg/m³, `0` when mass is not needed).
    pub rho: f64,
}

impl ElasticMaterial {
    /// Bending (moment-curvature) matrix `D_b` of the Kirchhoff/Mindlin
    /// plate: `m = D_b · κ` with `m` in N·m/m and κ in 1/m.
    #[must_use]
    pub fn bending_matrix(self, thickness: f64) -> [[f64; 3]; 3] {
        let factor = self.e * thickness.powi(3) / (12.0 * (1.0 - self.nu * self.nu));
        let nu = self.nu;
        [
            [factor, factor * nu, 0.0],
            [factor * nu, factor, 0.0],
            [0.0, 0.0, factor * (1.0 - nu) / 2.0],
        ]
    }

    /// Plane-stress membrane matrix (Pa): `σ = D_m · ε`.
    #[must_use]
    pub fn plane_stress_matrix(self) -> [[f64; 3]; 3] {
        let f = self.e / (1.0 - self.nu * self.nu);
        [
            [f, f * self.nu, 0.0],
            [f * self.nu, f, 0.0],
            [0.0, 0.0, f * (1.0 - self.nu) / 2.0],
        ]
    }

    /// Transverse-shear rigidity `D_s = κs · G · t · I` (N/m) of the
    /// Reissner–Mindlin plate with the standard shear correction `κs = 5/6`.
    #[must_use]
    pub fn shear_rigidity(self, thickness: f64) -> [[f64; 2]; 2] {
        let g_modulus = self.e / (2.0 * (1.0 + self.nu));
        let rigidity = 5.0 / 6.0 * g_modulus * thickness;
        [[rigidity, 0.0], [0.0, rigidity]]
    }
}

/// Recovered element stress state at the evaluation point.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PlateStress {
    /// Bending moments `(mx, my, mxy)` in N·m/m.
    pub m: [f64; 3],
    /// Transverse shear forces `(vx, vy)` in N/m.
    pub v: [f64; 2],
}

/// Recovered membrane (plane) stress state at the evaluation point.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MembraneStress {
    /// Plane stresses `(σxx, σyy, τxy)` in Pa.
    pub sigma: [f64; 3],
    /// In-plane rotation `ω = (∂uy/∂x − ∂ux/∂y)/2` (rad) at the point.
    pub omega: f64,
}

/// Recovered flat-shell stress state (membrane + bending + shear).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShellStress {
    /// Membrane forces `(nxx, nyy, nxy)` in N/m.
    pub n: [f64; 3],
    /// Bending moments `(mxx, myy, mxy)` in N·m/m.
    pub m: [f64; 3],
    /// Transverse shear forces `(vx, vy)` in N/m.
    pub v: [f64; 2],
}

/// Pure fixed-size-array element kernel (M15.03).
///
/// Implementations are pure functions of the immutable kernel state (the
/// element geometry/material snapshot built once at construction time) plus
/// caller-provided output buffers. DOF ordering is node-major: node `i`
/// owns DOFs `[N_DOF·i .. N_DOF·i + N_DOF)`.
pub trait ElementKernel<const N_DOF: usize> {
    /// Writes the symmetric element stiffness (row-major `N_DOF × N_DOF`).
    ///
    /// `k_e` is overwritten (not accumulated).
    fn stiffness(&self, k_e: &mut [[f64; N_DOF]; N_DOF]);

    /// Writes the consistent element mass matrix (row-major).
    fn mass(&self, m_e: &mut [[f64; N_DOF]; N_DOF]);

    /// Writes the consistent load vector for a distributed surface load
    /// `load = (px, py, pz)` per unit area expressed in the element LOCAL
    /// frame (plane elements use in-plane components, plate elements the
    /// transverse component).
    fn consistent_load(&self, load: [f64; 3], f_e: &mut [f64; N_DOF]);

    /// Recovers the element stress state at the centroid/evaluation point.
    fn recover_stress(&self, u_e: &[f64; N_DOF]) -> Self::Stress;

    /// The recovered stress payload of this kernel.
    type Stress: Default + Copy;
}
