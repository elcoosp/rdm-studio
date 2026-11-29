//! 18-DOF triangular shell element (M15.15): DKT bending + drilling CST
//! membrane.
//!
//! Per node `(ux, uy, uz, θx, θy, θz)` in the element LOCAL frame — the
//! same layout and rotation convention as [`crate::shell24::ShellQuad24`].
//! The bending part is the extracted M13 DKT kernel (9 DOF), the membrane
//! part is the constant-strain triangle (6 DOF) enriched with a drilling
//! rotation `θz` tied to the field rotation `ω = (∂uy/∂x − ∂ux/∂y)/2`
//! through the Hughes–Brezzi penalty `α·∫(ω + ΣNi·θz_i)² dA` (the stored
//! rotation convention is the negative of the physical one, hence the `+`;
//! `α = κ_drill · E · t` with the documented [`crate::membrane::DRILL_STABILISATION`]).
//! The choice "DKT + CST drilling" over a genuine MITC3 is recorded with
//! test evidence in `docs/adr/0002-shell-kernels.md`.

use crate::dkt::DktKernel;
use crate::frames::{
    ShellFrame, rotate_shell_dofs_to_global, rotate_shell_dofs_to_local, transform_shell_to_global,
};
use crate::kernel::{ElasticMaterial, ElementKernel, MembraneStress, ShellStress};
use crate::plane::{CstPlaneKernel, KernelError, doubled_area};

/// Local membrane DOF slots of one node inside the 6-DOF node layout.
const MEMBRANE_SLOTS: [usize; 2] = [0, 1];
/// Local bending DOF slots of one node inside the 6-DOF node layout.
const BENDING_SLOTS: [usize; 3] = [2, 3, 4];
/// Drilling slot of one node inside the 6-DOF node layout.
const DRILL_SLOT: usize = 5;

/// 18-DOF flat shell triangle (3 nodes × 6 DOF, global frame).
#[derive(Debug, Clone, PartialEq)]
pub struct ShellTri18 {
    /// Global node coordinates (m).
    pub nodes: [[f64; 3]; 3],
    /// Shell thickness (m).
    pub thickness: f64,
    membrane: CstPlaneKernel,
    bending: DktKernel,
    frame: ShellFrame,
    rho: f64,
    /// Drilling penalty `κ_drill · E · t` (N/m).
    alpha_drill: f64,
}

impl ShellTri18 {
    /// Builds the shell triangle from global coordinates, material,
    /// thickness and the user reference direction for e1.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::Degenerate`] for degenerate triangles or a
    /// reference direction parallel to the normal.
    pub fn new(
        nodes: [[f64; 3]; 3],
        material: ElasticMaterial,
        thickness: f64,
        reference: [f64; 3],
    ) -> Result<Self, KernelError> {
        let d12 = [
            nodes[1][0] - nodes[0][0],
            nodes[1][1] - nodes[0][1],
            nodes[1][2] - nodes[0][2],
        ];
        let d13 = [
            nodes[2][0] - nodes[0][0],
            nodes[2][1] - nodes[0][1],
            nodes[2][2] - nodes[0][2],
        ];
        let cross = [
            d12[1] * d13[2] - d12[2] * d13[1],
            d12[2] * d13[0] - d12[0] * d13[2],
            d12[0] * d13[1] - d12[1] * d13[0],
        ];
        let frame = ShellFrame::from_normal_and_reference(cross, reference).map_err(|e| {
            KernelError::Degenerate {
                message: e.to_string(),
            }
        })?;
        let planar = Self::planar_coords(&nodes, &frame);
        let membrane = CstPlaneKernel::new(
            planar,
            material.plane_stress_matrix(),
            thickness,
            material.rho,
        )?;
        let bending = DktKernel::new(planar, material, thickness)?;
        Ok(Self {
            nodes,
            thickness,
            membrane,
            bending,
            frame,
            rho: material.rho,
            alpha_drill: crate::membrane::DRILL_STABILISATION * material.e * thickness,
        })
    }

    /// The element local frame `(e1, e2, n)`.
    #[must_use]
    pub fn frame(&self) -> &ShellFrame {
        &self.frame
    }

    /// Planar (projected) coordinates in the local frame, origin at node 0.
    fn planar_coords(nodes: &[[f64; 3]; 3], frame: &ShellFrame) -> [[f64; 2]; 3] {
        let mut planar = [[0.0_f64; 2]; 3];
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
        planar
    }

    /// Local 18×18 stiffness: CST membrane + DKT bending + drilling penalty.
    fn local_stiffness(&self) -> [[f64; 18]; 18] {
        let mut k_membrane = [[0.0_f64; 6]; 6];
        self.membrane.stiffness(&mut k_membrane);
        let mut k_bending = [[0.0_f64; 9]; 9];
        self.bending.stiffness(&mut k_bending);
        let mut k_local = [[0.0_f64; 18]; 18];
        for (bi, slot_i) in MEMBRANE_SLOTS.iter().enumerate() {
            for (bj, slot_j) in MEMBRANE_SLOTS.iter().enumerate() {
                for node_i in 0..3 {
                    for node_j in 0..3 {
                        k_local[6 * node_i + slot_i][6 * node_j + slot_j] +=
                            k_membrane[2 * node_i + bi][2 * node_j + bj];
                    }
                }
            }
        }
        for (bi, slot_i) in BENDING_SLOTS.iter().enumerate() {
            for (bj, slot_j) in BENDING_SLOTS.iter().enumerate() {
                for node_i in 0..3 {
                    for node_j in 0..3 {
                        k_local[6 * node_i + slot_i][6 * node_j + slot_j] +=
                            k_bending[3 * node_i + bi][3 * node_j + bj];
                    }
                }
            }
        }
        self.scatter_drilling(&mut k_local);
        k_local
    }

    /// Drilling block: `α·∫(ω + ΣNi·θz_i)² dA` with the CST rotation
    /// `ω = Σ(bx_i·uy_i − by_i·ux_i)/(2·2A)` constant over the triangle.
    fn scatter_drilling(&self, k_local: &mut [[f64; 18]; 18]) {
        let coords = Self::planar_coords(&self.nodes, &self.frame);
        let doubled = doubled_area(coords[0], coords[1], coords[2]);
        if doubled.abs() <= f64::EPSILON {
            return;
        }
        let bx = [
            coords[1][1] - coords[2][1],
            coords[2][1] - coords[0][1],
            coords[0][1] - coords[1][1],
        ];
        let by = [
            coords[2][0] - coords[1][0],
            coords[0][0] - coords[2][0],
            coords[1][0] - coords[0][0],
        ];
        let area = doubled.abs() / 2.0;
        // Residual row of ω on the membrane slots (signed doubled-area form):
        // c[2i] (ux) = −by/(2·2A), c[2i+1] (uy) = +bx/(2·2A).
        let mut c_row = [0.0_f64; 6];
        for i in 0..3 {
            c_row[2 * i] = -by[i] / (2.0 * doubled);
            c_row[2 * i + 1] = bx[i] / (2.0 * doubled);
        }
        let alpha = self.alpha_drill;
        // θz–θz block: ∫Ni·Nj dA (linear triangle basis).
        for i in 0..3 {
            for j in 0..3 {
                let integral = if i == j { area / 6.0 } else { area / 12.0 };
                k_local[6 * i + DRILL_SLOT][6 * j + DRILL_SLOT] += alpha * integral;
            }
        }
        // ω–θz coupling: the quadratic form (c·u + N·θz)² has cross term
        // 2α·(c·u)·∫N dA·Σθz = 2α·(A/3)·(c·u)·Σθz, so the symmetric matrix
        // entry (contributing 2·K[u_i][θz_j]·u_i·θz_j to the form) is
        // K[u_i][θz_j] = α·(A/3)·c_i.
        for i in 0..3 {
            for j in 0..3 {
                let coupling_ux = alpha * (area / 3.0) * c_row[2 * i];
                let coupling_uy = alpha * (area / 3.0) * c_row[2 * i + 1];
                k_local[6 * i + MEMBRANE_SLOTS[0]][6 * j + DRILL_SLOT] += coupling_ux;
                k_local[6 * j + DRILL_SLOT][6 * i + MEMBRANE_SLOTS[0]] += coupling_ux;
                k_local[6 * i + MEMBRANE_SLOTS[1]][6 * j + DRILL_SLOT] += coupling_uy;
                k_local[6 * j + DRILL_SLOT][6 * i + MEMBRANE_SLOTS[1]] += coupling_uy;
            }
        }
        // Rank-1 ω self term: α·A·c_i·c_j on the membrane slots.
        for i in 0..6 {
            for j in 0..6 {
                k_local[6 * (i / 2) + MEMBRANE_SLOTS[i % 2]]
                    [6 * (j / 2) + MEMBRANE_SLOTS[j % 2]] += alpha * area * c_row[i] * c_row[j];
            }
        }
    }

    /// Global 18×18 stiffness (`K_g = Tᵀ · K_l · T`).
    #[must_use]
    pub fn stiffness_global(&self) -> [[f64; 18]; 18] {
        let rotation = self.frame.rotation();
        transform_shell_to_global(&self.local_stiffness(), &rotation)
    }

    /// Global 18×18 consistent mass matrix.
    #[must_use]
    pub fn mass_global(&self) -> [[f64; 18]; 18] {
        let mut m_membrane = [[0.0_f64; 6]; 6];
        self.membrane.mass(&mut m_membrane);
        let mut m_bending = [[0.0_f64; 9]; 9];
        self.bending.mass(&mut m_bending);
        let mut m_local = [[0.0_f64; 18]; 18];
        for (bi, slot_i) in MEMBRANE_SLOTS.iter().enumerate() {
            for (bj, slot_j) in MEMBRANE_SLOTS.iter().enumerate() {
                for node_i in 0..3 {
                    for node_j in 0..3 {
                        m_local[6 * node_i + slot_i][6 * node_j + slot_j] +=
                            m_membrane[2 * node_i + bi][2 * node_j + bj];
                    }
                }
            }
        }
        for (bi, slot_i) in BENDING_SLOTS.iter().enumerate() {
            for (bj, slot_j) in BENDING_SLOTS.iter().enumerate() {
                for node_i in 0..3 {
                    for node_j in 0..3 {
                        m_local[6 * node_i + slot_i][6 * node_j + slot_j] +=
                            m_bending[3 * node_i + bi][3 * node_j + bj];
                    }
                }
            }
        }
        // Drilling rotational inertia ρ·t³/12·∫Ni·Nj.
        let coords = Self::planar_coords(&self.nodes, &self.frame);
        let area = (doubled_area(coords[0], coords[1], coords[2]).abs() / 2.0).max(f64::EPSILON);
        for i in 0..3 {
            for j in 0..3 {
                let integral = if i == j { area / 6.0 } else { area / 12.0 };
                m_local[6 * i + DRILL_SLOT][6 * j + DRILL_SLOT] +=
                    self.rho * self.thickness.powi(3) / 12.0 * integral;
            }
        }
        let rotation = self.frame.rotation();
        transform_shell_to_global(&m_local, &rotation)
    }

    /// Global consistent nodal load vector for a surface load (N/m², the
    /// GLOBAL frame components): the in-plane part feeds the membrane, the
    /// normal part the bending.
    ///
    /// # Errors
    /// Errors cannot occur (the geometry is validated at construction).
    #[must_use]
    pub fn surface_load_global(&self, load_per_area: [f64; 3]) -> [f64; 18] {
        let rotation = self.frame.rotation();
        let local = crate::frames::rotate_to_local(&rotation, load_per_area);
        let mut f_membrane = [0.0_f64; 6];
        self.membrane
            .consistent_load([local[0], local[1], 0.0], &mut f_membrane);
        let mut f_bending = [0.0_f64; 9];
        self.bending
            .consistent_load([0.0, 0.0, local[2]], &mut f_bending);
        let mut f_local = [0.0_f64; 18];
        for (bi, slot_i) in MEMBRANE_SLOTS.iter().enumerate() {
            for node_i in 0..3 {
                f_local[6 * node_i + slot_i] += f_membrane[2 * node_i + bi];
            }
        }
        for (bi, slot_i) in BENDING_SLOTS.iter().enumerate() {
            for node_i in 0..3 {
                f_local[6 * node_i + slot_i] += f_bending[3 * node_i + bi];
            }
        }
        rotate_shell_dofs_to_global(&f_local, &rotation)
    }

    /// Global consistent nodal load vector for a pressure `p` (Pa) along
    /// the element normal (local +z).
    #[must_use]
    pub fn pressure_load_global(&self, pressure: f64) -> [f64; 18] {
        let mut f_membrane = [0.0_f64; 6];
        self.membrane
            .consistent_load([0.0, 0.0, 0.0], &mut f_membrane);
        let mut f_bending = [0.0_f64; 9];
        self.bending
            .consistent_load([0.0, 0.0, pressure], &mut f_bending);
        let mut f_local = [0.0_f64; 18];
        for (bi, slot_i) in MEMBRANE_SLOTS.iter().enumerate() {
            for node_i in 0..3 {
                f_local[6 * node_i + slot_i] += f_membrane[2 * node_i + bi];
            }
        }
        for (bi, slot_i) in BENDING_SLOTS.iter().enumerate() {
            for node_i in 0..3 {
                f_local[6 * node_i + slot_i] += f_bending[3 * node_i + bi];
            }
        }
        let rotation = self.frame.rotation();
        rotate_shell_dofs_to_global(&f_local, &rotation)
    }

    /// Global consistent nodal moment loads of a constant bending-moment
    /// field `m0_local = (mx, my, mxy)` (N·m/m, element LOCAL frame):
    /// `f = ∫ B_bᵀ·m0 dA` (M15.28 thermal-gradient assembly).
    #[must_use]
    pub fn thermal_moment_load_global(&self, m0_local: [f64; 3]) -> [f64; 18] {
        let f_bending = self.bending.thermal_moment_load(m0_local);
        let mut f_local = [0.0_f64; 18];
        for (bi, slot_i) in BENDING_SLOTS.iter().enumerate() {
            for node_i in 0..3 {
                f_local[6 * node_i + slot_i] += f_bending[3 * node_i + bi];
            }
        }
        let rotation = self.frame.rotation();
        rotate_shell_dofs_to_global(&f_local, &rotation)
    }

    /// Global element stress state from the global DOF vector (moments and
    /// shears follow the extracted M13 DKT convention).
    #[must_use]
    pub fn recover_stress_global(&self, u_global: &[f64; 18]) -> ShellStress {
        let rotation = self.frame.rotation();
        let u_local = rotate_shell_dofs_to_local(u_global, &rotation);
        let mut u_membrane = [0.0_f64; 6];
        let mut u_bending = [0.0_f64; 9];
        for (bi, slot_i) in MEMBRANE_SLOTS.iter().enumerate() {
            for node_i in 0..3 {
                u_membrane[2 * node_i + bi] = u_local[6 * node_i + slot_i];
            }
        }
        for (bi, slot_i) in BENDING_SLOTS.iter().enumerate() {
            for node_i in 0..3 {
                u_bending[3 * node_i + bi] = u_local[6 * node_i + slot_i];
            }
        }
        let membrane: MembraneStress = self.membrane.recover_stress(&u_membrane);
        let bending = self.bending.recover_stress(&u_bending);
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
