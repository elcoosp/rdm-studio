//! 24-DOF flat shell element (M15.08): drilling membrane + MITC4 bending.
//!
//! Per node `(ux, uy, uz, θx, θy, θz)` in the element LOCAL frame; the
//! element is built from [`crate::membrane::MembraneQ4Kernel`] (in-plane,
//! slots 0/1/5 of each node) and [`crate::mitc4::Mitc4Kernel`] (out-of-plane
//! bending + transverse shear, slots 2/3/4). The two blocks share no
//! coupling terms in the local isotropic flat frame, which is exact for an
//! isotropic flat shell.
//!
//! The local frame comes from [`crate::frames::ShellFrame::from_normal_and_reference`]
//! (normal from the diagonal cross products of the quad, in-plane e1 from
//! the user reference direction); the 24×24 stiffness, mass and load
//! vectors are transformed to the global frame with the block-diagonal
//! per-node transform `T = blockdiag(R_u, R_θ)` where translations use `R`
//! and rotations use `−R` (the shell library stores rotations in the
//! extracted M13 slope convention — see `docs/adr/0002-shell-kernels.md`).
//!
//! Warped quads (curved-surface meshes) are projected onto the best-fit
//! local plane: the out-of-plane node offsets are dropped, which is the
//! standard flat-shell faceting practice and converges with mesh size.

use crate::frames::{
    ShellFrame, rotate_shell_dofs_to_global, rotate_shell_dofs_to_local, transform_shell_to_global,
};
use crate::kernel::{ElasticMaterial, ElementKernel, ShellStress};
use crate::membrane::MembraneQ4Kernel;
use crate::mitc4::Mitc4Kernel;
use crate::plane::KernelError;

/// Local membrane DOF slots of one node inside the 6-DOF node layout.
const MEMBRANE_SLOTS: [usize; 3] = [0, 1, 5];
/// Local bending DOF slots of one node inside the 6-DOF node layout.
const BENDING_SLOTS: [usize; 3] = [2, 3, 4];

/// 24-DOF flat shell quadrilateral (4 nodes × 6 DOF, global frame).
#[derive(Debug, Clone, PartialEq)]
pub struct ShellQuad24 {
    /// Global node coordinates (m).
    pub nodes: [[f64; 3]; 4],
    /// Shell thickness (m).
    pub thickness: f64,
    membrane: MembraneQ4Kernel,
    bending: Mitc4Kernel,
    frame: ShellFrame,
}

impl ShellQuad24 {
    /// Builds the shell element from global coordinates, material,
    /// thickness (m) and the user reference direction for the local e1
    /// axis.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::Degenerate`] when the quad is degenerate or
    /// the reference direction is parallel to the element normal.
    pub fn new(
        nodes: [[f64; 3]; 4],
        material: ElasticMaterial,
        thickness: f64,
        reference: [f64; 3],
    ) -> Result<Self, KernelError> {
        // Normal from the diagonal cross products (best-fit for warped quads).
        let d13 = [
            nodes[2][0] - nodes[0][0],
            nodes[2][1] - nodes[0][1],
            nodes[2][2] - nodes[0][2],
        ];
        let d24 = [
            nodes[3][0] - nodes[1][0],
            nodes[3][1] - nodes[1][1],
            nodes[3][2] - nodes[1][2],
        ];
        let cross = [
            d13[1] * d24[2] - d13[2] * d24[1],
            d13[2] * d24[0] - d13[0] * d24[2],
            d13[0] * d24[1] - d13[1] * d24[0],
        ];
        let frame = ShellFrame::from_normal_and_reference(cross, reference).map_err(|e| {
            KernelError::Degenerate {
                message: e.to_string(),
            }
        })?;
        // Projected planar coordinates (origin at node 0, axes e1/e2).
        let mut planar = [[0.0_f64; 2]; 4];
        for (i, node) in nodes.iter().enumerate() {
            let rel = [
                node[0] - nodes[0][0],
                node[1] - nodes[0][1],
                node[2] - nodes[0][2],
            ];
            planar[i] = [
                rel[0] * frame.e1[0] + rel[1] * frame.e1[1] + rel[2] * frame.e1[2],
                rel[0] * frame.e2[0] + rel[1] * frame.e2[1] + rel[2] * frame.e2[2],
            ];
        }
        let membrane = MembraneQ4Kernel::new(planar, material, thickness)?;
        let bending = Mitc4Kernel::new(planar, material, thickness)?;
        Ok(Self {
            nodes,
            thickness,
            membrane,
            bending,
            frame,
        })
    }

    /// The element local frame `(e1, e2, n)`.
    #[must_use]
    pub fn frame(&self) -> &ShellFrame {
        &self.frame
    }

    /// Scatters the membrane (12) and bending (12) blocks into the local
    /// 24×24 layout.
    fn local_stiffness(&self) -> [[f64; 24]; 24] {
        let mut k_membrane = [[0.0_f64; 12]; 12];
        self.membrane.stiffness(&mut k_membrane);
        let mut k_bending = [[0.0_f64; 12]; 12];
        self.bending.stiffness(&mut k_bending);
        let mut k_local = [[0.0_f64; 24]; 24];
        for (bi, slot_i) in MEMBRANE_SLOTS.iter().enumerate() {
            for (bj, slot_j) in MEMBRANE_SLOTS.iter().enumerate() {
                for node_i in 0..4 {
                    for node_j in 0..4 {
                        k_local[6 * node_i + slot_i][6 * node_j + slot_j] +=
                            k_membrane[3 * node_i + bi][3 * node_j + bj];
                    }
                }
            }
        }
        for (bi, slot_i) in BENDING_SLOTS.iter().enumerate() {
            for (bj, slot_j) in BENDING_SLOTS.iter().enumerate() {
                for node_i in 0..4 {
                    for node_j in 0..4 {
                        k_local[6 * node_i + slot_i][6 * node_j + slot_j] +=
                            k_bending[3 * node_i + bi][3 * node_j + bj];
                    }
                }
            }
        }
        k_local
    }

    /// Global 24×24 stiffness (`K_g = Tᵀ · K_l · T`).
    #[must_use]
    pub fn stiffness_global(&self) -> [[f64; 24]; 24] {
        let rotation = self.frame.rotation();
        transform_shell_to_global(&self.local_stiffness(), &rotation)
    }

    /// Global 24×24 consistent mass matrix.
    #[must_use]
    pub fn mass_global(&self) -> [[f64; 24]; 24] {
        let mut m_membrane = [[0.0_f64; 12]; 12];
        self.membrane.mass(&mut m_membrane);
        let mut m_bending = [[0.0_f64; 12]; 12];
        self.bending.mass(&mut m_bending);
        let mut m_local = [[0.0_f64; 24]; 24];
        for (bi, slot_i) in MEMBRANE_SLOTS.iter().enumerate() {
            for (bj, slot_j) in MEMBRANE_SLOTS.iter().enumerate() {
                for node_i in 0..4 {
                    for node_j in 0..4 {
                        m_local[6 * node_i + slot_i][6 * node_j + slot_j] +=
                            m_membrane[3 * node_i + bi][3 * node_j + bj];
                    }
                }
            }
        }
        for (bi, slot_i) in BENDING_SLOTS.iter().enumerate() {
            for (bj, slot_j) in BENDING_SLOTS.iter().enumerate() {
                for node_i in 0..4 {
                    for node_j in 0..4 {
                        m_local[6 * node_i + slot_i][6 * node_j + slot_j] +=
                            m_bending[3 * node_i + bi][3 * node_j + bj];
                    }
                }
            }
        }
        let rotation = self.frame.rotation();
        transform_shell_to_global(&m_local, &rotation)
    }

    /// Global consistent nodal load vector for a pressure `p` (Pa) acting
    /// along the element normal (local +z; positive pushes along `n`).
    #[must_use]
    pub fn pressure_load_global(&self, pressure: f64) -> [f64; 24] {
        let mut f_membrane = [0.0_f64; 12];
        self.membrane
            .consistent_load([0.0, 0.0, 0.0], &mut f_membrane);
        let mut f_bending = [0.0_f64; 12];
        self.bending
            .consistent_load([0.0, 0.0, pressure], &mut f_bending);
        let mut f_local = [0.0_f64; 24];
        for (bi, slot_i) in MEMBRANE_SLOTS.iter().enumerate() {
            for node_i in 0..4 {
                f_local[6 * node_i + slot_i] += f_membrane[3 * node_i + bi];
            }
        }
        for (bi, slot_i) in BENDING_SLOTS.iter().enumerate() {
            for node_i in 0..4 {
                f_local[6 * node_i + slot_i] += f_bending[3 * node_i + bi];
            }
        }
        let rotation = self.frame.rotation();
        rotate_shell_dofs_to_global(&f_local, &rotation)
    }

    /// Global consistent nodal load vector for a surface load
    /// `load_per_area` (N/m² components in the GLOBAL frame: px, py, pz).
    #[must_use]
    pub fn surface_load_global(&self, load_per_area: [f64; 3]) -> [f64; 24] {
        let rotation = self.frame.rotation();
        let local = crate::frames::rotate_to_local(&rotation, load_per_area);
        let mut f_membrane = [0.0_f64; 12];
        self.membrane
            .consistent_load([local[0], local[1], 0.0], &mut f_membrane);
        let mut f_bending = [0.0_f64; 12];
        self.bending
            .consistent_load([0.0, 0.0, local[2]], &mut f_bending);
        let mut f_local = [0.0_f64; 24];
        for (bi, slot_i) in MEMBRANE_SLOTS.iter().enumerate() {
            for node_i in 0..4 {
                f_local[6 * node_i + slot_i] += f_membrane[3 * node_i + bi];
            }
        }
        for (bi, slot_i) in BENDING_SLOTS.iter().enumerate() {
            for node_i in 0..4 {
                f_local[6 * node_i + slot_i] += f_bending[3 * node_i + bi];
            }
        }
        rotate_shell_dofs_to_global(&f_local, &rotation)
    }

    /// Global consistent nodal moment loads of a constant bending-moment
    /// field `m0_local = (mx, my, mxy)` (N·m/m, element LOCAL frame):
    /// `f = ∫ B_bᵀ·m0 dA` (M15.28 thermal-gradient assembly). The field is
    /// local because a through-thickness gradient acts on the element
    /// thickness direction.
    #[must_use]
    pub fn thermal_moment_load_global(&self, m0_local: [f64; 3]) -> [f64; 24] {
        let f_bending = self.bending.thermal_moment_load(m0_local);
        let mut f_local = [0.0_f64; 24];
        for (bi, slot_i) in BENDING_SLOTS.iter().enumerate() {
            for node_i in 0..4 {
                f_local[6 * node_i + slot_i] += f_bending[3 * node_i + bi];
            }
        }
        let rotation = self.frame.rotation();
        rotate_shell_dofs_to_global(&f_local, &rotation)
    }

    /// Global element stress state from the global DOF vector.
    #[must_use]
    pub fn recover_stress_global(&self, u_global: &[f64; 24]) -> ShellStress {
        let rotation = self.frame.rotation();
        let u_local = rotate_shell_dofs_to_local(u_global, &rotation);
        let mut u_membrane = [0.0_f64; 12];
        let mut u_bending = [0.0_f64; 12];
        for (bi, slot_i) in MEMBRANE_SLOTS.iter().enumerate() {
            for node_i in 0..4 {
                u_membrane[3 * node_i + bi] = u_local[6 * node_i + slot_i];
            }
        }
        for (bi, slot_i) in BENDING_SLOTS.iter().enumerate() {
            for node_i in 0..4 {
                u_bending[3 * node_i + bi] = u_local[6 * node_i + slot_i];
            }
        }
        let membrane = self.membrane.recover_stress(&u_membrane);
        let bending = self.bending.recover_stress(&u_bending);
        // Membrane forces n = σ·t (N/m); bending moments in N·m/m.
        ShellStress {
            n: [
                membrane.sigma[0] * self.thickness,
                membrane.sigma[1] * self.thickness,
                membrane.sigma[2] * self.thickness,
            ],
            m: bending.m,
            v: bending.v,
        }
    }
}
