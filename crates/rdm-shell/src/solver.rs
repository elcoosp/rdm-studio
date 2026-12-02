//! Shell model assembly & sparse solve (strict SI, faer `LLᵀ`).
//!
//! Assembles [`crate::shell24::ShellQuad24`] and [`crate::tri18::ShellTri18`]
//! elements over a shared node table with the 6-DOF-per-node layout, locks
//! DOFs, applies nodal loads / element pressures and solves the reduced
//! system with the same sparse Cholesky pipeline as the M13 2D solver.

use faer::Side;
use faer::linalg::solvers::Solve;
use faer::sparse::linalg::solvers::{Llt, SymbolicLlt};
use faer::sparse::{SparseColMat, Triplet};

use crate::kernel::ElasticMaterial;
use crate::plane::KernelError;
use crate::shell24::ShellQuad24;
use crate::tri18::ShellTri18;

/// Shell solving errors.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ShellSolveError {
    /// The model has no free DOF or is insufficiently restrained.
    #[error("unstable shell model: {message}")]
    Unstable {
        /// Explanation.
        message: String,
    },
    /// Sparse factorization failure.
    #[error("shell sparse error: {message}")]
    Sparse {
        /// Underlying faer message.
        message: String,
    },
    /// Element construction failure (degenerate geometry / frame).
    #[error("shell element error: {message}")]
    Element {
        /// Explanation.
        message: String,
    },
}

impl From<KernelError> for ShellSolveError {
    fn from(value: KernelError) -> Self {
        Self::Element {
            message: value.to_string(),
        }
    }
}

/// One assembled shell element (typed reference into the model).
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)] // the element payloads are the point of the enum
pub enum ShellElementRef {
    /// 4-node quadrilateral shell.
    Quad24(ShellQuad24, [usize; 4]),
    /// 3-node triangular shell.
    Tri18(ShellTri18, [usize; 3]),
}

impl ShellElementRef {
    /// The element's global node ids.
    #[must_use]
    pub fn node_ids(&self) -> Vec<usize> {
        match self {
            Self::Quad24(_, nodes) => nodes.to_vec(),
            Self::Tri18(_, nodes) => nodes.to_vec(),
        }
    }
}

/// Per-element metadata for stress smoothing (M15.34): groups elements by
/// `(surface_id, material_id, thickness_quantized)` so that nodal averaging
/// does not smear stress jumps across material or thickness boundaries.
#[derive(Debug, Clone, PartialEq)]
pub struct ElementMeta {
    /// Logical surface identifier (e.g. slab name).
    pub surface_id: u32,
    /// Material identifier (e.g. "C30/37", "S355").
    pub material_id: String,
    /// Element thickness (m), quantized to 1 mm buckets for grouping.
    pub thickness: f64,
}

impl ElementMeta {
    /// Quantization bucket for thickness (1 mm = 1e-3 m).
    #[must_use]
    pub fn thickness_bucket(&self) -> i32 {
        (self.thickness / 1e-3).round() as i32
    }

    /// Grouping key: (surface_id, material_id, thickness_bucket).
    #[must_use]
    pub fn smoothing_key(&self) -> (u32, String, i32) {
        (
            self.surface_id,
            self.material_id.clone(),
            self.thickness_bucket(),
        )
    }
}

/// A shell finite-element model (6 DOF per node: `ux, uy, uz, θx, θy, θz`).
///
/// Rotational DOFs follow the shell library convention (negative of the
/// physical right-hand rotation); loads given through [`ShellModel::point_load`]
/// are physical global forces/moments and are transformed accordingly.
#[derive(Debug, Clone, Default)]
pub struct ShellModel {
    /// Global node coordinates (m).
    pub nodes: Vec<[f64; 3]>,
    /// Assembled elements.
    pub elements: Vec<ShellElementRef>,
    /// Per-element metadata for stress smoothing (M15.34).
    pub element_meta: Vec<ElementMeta>,
    /// Locked global DOFs (per node: `[bool; 6]`).
    locked: Vec<[bool; 6]>,
    /// Nodal forces (fx, fy, fz) and moments (mx, my, mz) in the global
    /// frame, indexed by node.
    forces: Vec<[f64; 6]>,
    /// Element pressures (Pa, along the element normal) indexed by element.
    pressures: Vec<f64>,
    /// Element surface loads (N/m², global components) indexed by element.
    surface_loads: Vec<[f64; 3]>,
    /// Line loads along node polylines (M15.29): `(node chain, q per unit
    /// length, global components)` — consistently integrated in
    /// [`ShellModel::assemble`].
    edge_line_loads: Vec<(Vec<usize>, [f64; 3])>,
}

impl ShellModel {
    /// Creates a model over the given node coordinates.
    #[must_use]
    pub fn new(nodes: Vec<[f64; 3]>) -> Self {
        let n = nodes.len();
        Self {
            nodes,
            elements: Vec::new(),
            element_meta: Vec::new(),
            locked: vec![[false; 6]; n],
            forces: vec![[0.0_f64; 6]; n],
            pressures: Vec::new(),
            surface_loads: Vec::new(),
            edge_line_loads: Vec::new(),
        }
    }

    /// Adds a quadrilateral shell element; returns its element index.
    ///
    /// # Errors
    ///
    /// Returns [`ShellSolveError::Element`] on degenerate geometry.
    pub fn add_quad24(
        &mut self,
        node_ids: [usize; 4],
        material: ElasticMaterial,
        thickness: f64,
        reference: [f64; 3],
    ) -> Result<usize, ShellSolveError> {
        let mut coords = [[0.0_f64; 3]; 4];
        for (slot, &id) in coords.iter_mut().zip(node_ids.iter()) {
            *slot = self.nodes[id];
        }
        let element = ShellQuad24::new(coords, material, thickness, reference)?;
        self.pressures.push(0.0);
        self.surface_loads.push([0.0; 3]);
        self.element_meta.push(ElementMeta {
            surface_id: 0,
            material_id: "default".to_owned(),
            thickness,
        });
        self.elements
            .push(ShellElementRef::Quad24(element, node_ids));
        Ok(self.elements.len() - 1)
    }

    /// Adds a triangular shell element; returns its element index.
    ///
    /// # Errors
    ///
    /// Returns [`ShellSolveError::Element`] on degenerate geometry.
    pub fn add_tri18(
        &mut self,
        node_ids: [usize; 3],
        material: ElasticMaterial,
        thickness: f64,
        reference: [f64; 3],
    ) -> Result<usize, ShellSolveError> {
        let mut coords = [[0.0_f64; 3]; 3];
        for (slot, &id) in coords.iter_mut().zip(node_ids.iter()) {
            *slot = self.nodes[id];
        }
        let element = ShellTri18::new(coords, material, thickness, reference)?;
        self.pressures.push(0.0);
        self.surface_loads.push([0.0; 3]);
        self.element_meta.push(ElementMeta {
            surface_id: 0,
            material_id: "default".to_owned(),
            thickness,
        });
        self.elements
            .push(ShellElementRef::Tri18(element, node_ids));
        Ok(self.elements.len() - 1)
    }

    /// Locks DOFs of one node (`ux, uy, uz, θx, θy, θz` — physical
    /// meanings; rotations follow the stored convention).
    pub fn lock_node(&mut self, node: usize, locked: [bool; 6]) {
        for d in 0..6 {
            self.locked[node][d] |= locked[d];
        }
    }

    /// Applies a nodal load: forces (N) and moments (N·m) in the GLOBAL
    /// frame with physical signs.
    pub fn point_load(&mut self, node: usize, forces: [f64; 3], moments: [f64; 3]) {
        for (d, value) in forces.iter().enumerate() {
            self.forces[node][d] += *value;
        }
        // Moments negate under the stored-rotation convention.
        for (d, value) in moments.iter().enumerate() {
            self.forces[node][3 + d] -= *value;
        }
    }

    /// Sets the pressure (Pa) of one element (positive pushes along the
    /// element normal).
    pub fn set_pressure(&mut self, element_index: usize, pressure: f64) {
        self.pressures[element_index] = pressure;
    }

    /// Returns the pressure (Pa) of one element.
    pub fn pressure_of(&self, element_index: usize) -> f64 {
        self.pressures[element_index]
    }

    /// Adds one component to a nodal force (M15.26 surface-load assembly).
    pub fn add_nodal_force(&mut self, node: usize, dof: usize, value: f64) {
        self.forces[node][dof] += value;
    }

    /// Total assembled nodal force vector `Σf` (N / N·m) — the M15.26
    /// `ΣF = p·A` evidence.
    #[must_use]
    pub fn report_load_total(&self) -> [f64; 3] {
        let (_, force) = self.assemble();
        let mut total = [0.0_f64; 3];
        for (node, _) in self.nodes.iter().enumerate() {
            for d in 0..3 {
                total[d] += force[6 * node + d];
            }
        }
        total
    }

    /// Sets a global-frame surface load (N/m² per component) of one
    /// element (e.g. gravity-driven roof loads on curved shells).
    pub fn set_surface_load(&mut self, element_index: usize, load_per_area: [f64; 3]) {
        self.surface_loads[element_index] = load_per_area;
    }

    /// Returns the global-frame surface load (N/m² per component) of one element.
    pub fn surface_load_of(&self, element_index: usize) -> [f64; 3] {
        self.surface_loads[element_index]
    }

    /// Adds a line load `q` (N/m, GLOBAL components) along the node
    /// polyline `nodes` (M15.29). Every straight segment between consecutive
    /// nodes receives the consistent split `q·len/2` at each end node, so
    /// `ΣF = q · Σlen` exactly for constant `q` on straight segments.
    ///
    /// # Errors
    ///
    /// Returns [`ShellSolveError::Element`] when fewer than two nodes are
    /// given (nothing to load along).
    pub fn add_edge_line_load(
        &mut self,
        nodes: &[usize],
        load_per_length: [f64; 3],
    ) -> Result<(), ShellSolveError> {
        if nodes.len() < 2 {
            return Err(ShellSolveError::Element {
                message: "an edge line load needs at least two nodes".to_owned(),
            });
        }
        self.edge_line_loads.push((nodes.to_vec(), load_per_length));
        Ok(())
    }

    /// Total DOF count.
    #[must_use]
    pub fn dof_count(&self) -> usize {
        6 * self.nodes.len()
    }

    /// Assembled global load vector (N, N·m in the stored convention) from
    /// the element pressures, surface loads, nodal forces and edge line
    /// loads — the exposed half of [`ShellModel::assemble`] used by the
    /// mixed beam–shell model and the load-based tests.
    #[must_use]
    pub fn load_vector(&self) -> Vec<f64> {
        let (_, force) = self.assemble();
        force
    }

    /// Assembles the global stiffness triplets (upper triangle) and the
    /// load vector.
    fn assemble(&self) -> (Vec<Triplet<usize, usize, f64>>, Vec<f64>) {
        let ndof = self.dof_count();
        let mut triplets: Vec<Triplet<usize, usize, f64>> = Vec::new();
        let mut force = vec![0.0_f64; ndof];
        for (element_index, element) in self.elements.iter().enumerate() {
            match element {
                ShellElementRef::Quad24(quad, ids) => {
                    let k_global = quad.stiffness_global();
                    for (i, &ni) in ids.iter().enumerate() {
                        for (j, &nj) in ids.iter().enumerate() {
                            for a in 0..6 {
                                for b in 0..6 {
                                    let gi = 6 * ni + a;
                                    let gj = 6 * nj + b;
                                    if gi > gj {
                                        continue;
                                    }
                                    triplets.push(Triplet::new(
                                        gi,
                                        gj,
                                        k_global[6 * i + a][6 * j + b],
                                    ));
                                }
                            }
                        }
                    }
                    let pressure = self.pressures[element_index];
                    if pressure.abs() > f64::EPSILON {
                        let f_global = quad.pressure_load_global(pressure);
                        for (i, &ni) in ids.iter().enumerate() {
                            for a in 0..6 {
                                force[6 * ni + a] += f_global[6 * i + a];
                            }
                        }
                    }
                    let surface = self.surface_loads[element_index];
                    if surface[0].abs() + surface[1].abs() + surface[2].abs() > f64::EPSILON {
                        let f_global = quad.surface_load_global(surface);
                        for (i, &ni) in ids.iter().enumerate() {
                            for a in 0..6 {
                                force[6 * ni + a] += f_global[6 * i + a];
                            }
                        }
                    }
                }
                ShellElementRef::Tri18(tri, ids) => {
                    let k_global = tri.stiffness_global();
                    for (i, &ni) in ids.iter().enumerate() {
                        for (j, &nj) in ids.iter().enumerate() {
                            for a in 0..6 {
                                for b in 0..6 {
                                    let gi = 6 * ni + a;
                                    let gj = 6 * nj + b;
                                    if gi > gj {
                                        continue;
                                    }
                                    triplets.push(Triplet::new(
                                        gi,
                                        gj,
                                        k_global[6 * i + a][6 * j + b],
                                    ));
                                }
                            }
                        }
                    }
                    let pressure = self.pressures[element_index];
                    if pressure.abs() > f64::EPSILON {
                        let f_global = tri.pressure_load_global(pressure);
                        for (i, &ni) in ids.iter().enumerate() {
                            for a in 0..6 {
                                force[6 * ni + a] += f_global[6 * i + a];
                            }
                        }
                    }
                    let surface = self.surface_loads[element_index];
                    if surface[0].abs() + surface[1].abs() + surface[2].abs() > f64::EPSILON {
                        let f_global = tri.surface_load_global(surface);
                        for (i, &ni) in ids.iter().enumerate() {
                            for a in 0..6 {
                                force[6 * ni + a] += f_global[6 * i + a];
                            }
                        }
                    }
                }
            }
        }
        for (node, f_node) in self.forces.iter().enumerate() {
            for d in 0..6 {
                force[6 * node + d] += f_node[d];
            }
        }
        // Edge line loads (M15.29): the consistent split q·len/2 per segment
        // end (exact for constant q on straight segments).
        for (chain, q) in &self.edge_line_loads {
            for pair in chain.windows(2) {
                let a = self.nodes[pair[0]];
                let b = self.nodes[pair[1]];
                let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                for &end in pair {
                    for (k, &qk) in q.iter().enumerate() {
                        force[6 * end + k] += qk * len / 2.0;
                    }
                }
            }
        }
        (triplets, force)
    }

    /// Assembles the global stiffness triplets (upper triangle, stored
    /// rotation convention). Exposed for load-based patch tests and for
    /// the M15.31 mixed beam–shell assembly.
    #[must_use]
    pub fn stiffness_triplets(&self) -> Vec<Triplet<usize, usize, f64>> {
        let (triplets, _) = self.assemble();
        triplets
    }

    /// Reduces over the free DOFs, factorizes (`LLᵀ`) and solves.
    ///
    /// # Errors
    ///
    /// Returns [`ShellSolveError`] when the restraint pattern is unstable
    /// or the factorization fails.
    pub fn solve(&self) -> Result<ShellSolution, ShellSolveError> {
        let ndof = self.dof_count();
        let (triplets, force) = self.assemble();
        let locked_flat: Vec<bool> = self.locked.iter().flat_map(|l| l.iter().copied()).collect();
        let free: Vec<usize> = (0..ndof).filter(|&d| !locked_flat[d]).collect();
        if free.is_empty() {
            return Err(ShellSolveError::Unstable {
                message: "every shell DOF is restrained".to_owned(),
            });
        }
        let mut free_index = vec![usize::MAX; ndof];
        for (slot, &dof) in free.iter().enumerate() {
            free_index[dof] = slot;
        }
        let mut reduced: Vec<Triplet<usize, usize, f64>> = Vec::new();
        for t in &triplets {
            let (i, j, v) = (t.row, t.col, t.val);
            if locked_flat[i] || locked_flat[j] {
                continue;
            }
            let (fi, fj) = (free_index[i], free_index[j]);
            if fi == usize::MAX || fj == usize::MAX || fi > fj {
                continue;
            }
            reduced.push(Triplet::new(fi, fj, v));
        }
        let n_free = free.len();
        let matrix = SparseColMat::<usize, f64>::try_new_from_triplets(n_free, n_free, &reduced)
            .map_err(|e| ShellSolveError::Sparse {
                message: e.to_string(),
            })?;
        let symbolic = SymbolicLlt::try_new(matrix.symbolic(), Side::Upper).map_err(|e| {
            ShellSolveError::Unstable {
                message: format!("symbolic factorization failed: {e}"),
            }
        })?;
        let llt =
            Llt::try_new_with_symbolic(symbolic, matrix.as_ref(), Side::Upper).map_err(|e| {
                ShellSolveError::Unstable {
                    message: format!("the restrained shell model is unstable ({e})"),
                }
            })?;
        let mut rhs = faer::Mat::<f64>::zeros(n_free, 1);
        for (slot, &dof) in free.iter().enumerate() {
            rhs[(slot, 0)] = force[dof];
        }
        llt.solve_in_place(&mut rhs);
        let mut dof_values = vec![0.0_f64; ndof];
        for (slot, &dof) in free.iter().enumerate() {
            dof_values[dof] = rhs[(slot, 0)];
        }
        Ok(ShellSolution { dof_values })
    }
}

/// Solved shell model: global DOF values per node (`ux, uy, uz, θx, θy, θz`).
#[derive(Debug, Clone)]
pub struct ShellSolution {
    /// Flat DOF values, 6 entries per node.
    pub dof_values: Vec<f64>,
}

impl ShellSolution {
    /// 6-DOF displacement vector of one node (global frame, shell rotation
    /// convention).
    #[must_use]
    pub fn node_dofs(&self, node: usize) -> [f64; 6] {
        let base = 6 * node;
        [
            self.dof_values[base],
            self.dof_values[base + 1],
            self.dof_values[base + 2],
            self.dof_values[base + 3],
            self.dof_values[base + 4],
            self.dof_values[base + 5],
        ]
    }
}

/// Nodal membrane stress (σxx, σyy, τxy in Pa) after discontinuity-aware
/// smoothing (M15.34). Elements are grouped by
/// `(surface_id, material_id, thickness_quantized)` so that averaging
/// does not cross material or thickness boundaries.
#[derive(Debug, Clone, Default)]
pub struct NodalMembraneStress {
    /// Accumulated stress components per node.
    pub sig_xx: Vec<f64>,
    pub sig_yy: Vec<f64>,
    pub tau_xy: Vec<f64>,
    /// Number of elements contributing to each node (per smoothing group).
    pub count: Vec<usize>,
}

/// Recovers and smooths membrane stresses to nodes, respecting material and
/// thickness discontinuities (M15.34).
///
/// # Arguments
/// * `model` - The shell model with element metadata.
/// * `solution` - The solved displacements.
///
/// # Returns
/// A `NodalMembraneStress` struct containing the averaged membrane stresses
/// (σxx, σyy, τxy) at each node. Elements in different smoothing groups
/// (different surface_id, material_id, or thickness bucket) do NOT average
/// together at shared nodes.
pub fn smooth_nodal_membrane_stress(
    model: &ShellModel,
    solution: &ShellSolution,
) -> NodalMembraneStress {
    let n_nodes = model.nodes.len();
    let mut result = NodalMembraneStress {
        sig_xx: vec![0.0; n_nodes],
        sig_yy: vec![0.0; n_nodes],
        tau_xy: vec![0.0; n_nodes],
        count: vec![0; n_nodes],
    };

    // Build global DOF vector.
    let mut u_global = vec![0.0_f64; 6 * n_nodes];
    for node in 0..n_nodes {
        let dof = solution.node_dofs(node);
        u_global[6 * node..6 * node + 6].copy_from_slice(&dof);
    }

    // Accumulate element stresses per node, grouped by smoothing key.
    // We use a map: (node, smoothing_key) -> (sum_sxx, sum_syy, sum_txy, count).
    use std::collections::HashMap;
    type SmoothingKey = (u32, String, i32);
    type StressAcc = (f64, f64, f64, usize);
    let mut acc: HashMap<(usize, SmoothingKey), StressAcc> = HashMap::new();

    for (elem_idx, element) in model.elements.iter().enumerate() {
        let meta = &model.element_meta[elem_idx];
        let key = meta.smoothing_key();

        // Extract element DOFs.
        let node_ids = element.node_ids();
        let n_elem_nodes = node_ids.len();
        let mut u_e = vec![0.0_f64; 6 * n_elem_nodes];
        for (i, &nid) in node_ids.iter().enumerate() {
            u_e[6 * i..6 * i + 6].copy_from_slice(&u_global[6 * nid..6 * nid + 6]);
        }

        // Recover element stress at centroid. The element node count is
        // statically known (Quad24 → 24 DOF, Tri18 → 18 DOF) so the slice→array
        // conversion is infallible by construction; a length mismatch would be
        // a programming error and the element is skipped defensively rather
        // than panicking the WASM shell.
        let stress = match element {
            ShellElementRef::Quad24(q, _) => {
                let Ok(u_fixed) = u_e.as_slice().try_into() else {
                    continue;
                };
                q.recover_stress_global(u_fixed)
            }
            ShellElementRef::Tri18(t, _) => {
                let Ok(u_fixed) = u_e.as_slice().try_into() else {
                    continue;
                };
                t.recover_stress_global(u_fixed)
            }
        };

        // Add to each node's accumulator for this smoothing group.
        for &nid in &node_ids {
            let entry = acc.entry((nid, key.clone())).or_insert((0.0, 0.0, 0.0, 0));
            entry.0 += stress.n[0]; // σxx
            entry.1 += stress.n[1]; // σyy
            entry.2 += stress.n[2]; // τxy
            entry.3 += 1;
        }
    }

    // Compute averages per node (sum over smoothing groups).
    for ((nid, _), (sxx, syy, txy, cnt)) in acc {
        result.sig_xx[nid] += sxx / cnt as f64;
        result.sig_yy[nid] += syy / cnt as f64;
        result.tau_xy[nid] += txy / cnt as f64;
        result.count[nid] += cnt;
    }

    result
}

/// Computes Von Mises stress from nodal membrane stresses.
#[must_use]
pub fn nodal_von_mises(stress: &NodalMembraneStress) -> Vec<f64> {
    let n = stress.sig_xx.len();
    let mut vm = vec![0.0; n];
    for i in 0..n {
        let sx = stress.sig_xx[i];
        let sy = stress.sig_yy[i];
        let txy = stress.tau_xy[i];
        vm[i] = (sx * sx + sy * sy - sx * sy + 3.0 * txy * txy).sqrt();
    }
    vm
}
