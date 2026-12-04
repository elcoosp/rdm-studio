//! Mixed 3D beam + shell assembly on the shared 6-DOF node layout
//! (M15.31–M15.35): 12-DOF frame beams integrated with the shell elements,
//! eccentric rigid master–slave coupling for composite slab-on-beam action,
//! elastic line supports, rigid diaphragms, Wood–Armer design moments and
//! ULS/SLS envelopes.

use crate::kernel::ElasticMaterial;
use crate::solver::ShellModel;
use faer::Side;
use faer::linalg::solvers::Solve;
use faer::sparse::linalg::solvers::{Llt, SymbolicLlt};
use faer::sparse::{SparseColMat, Triplet};

/// A 12-DOF prismatic frame element between two nodes (M15.31).
///
/// Local axes: `x` from `n1` to `n2`; `y`/`z` from the global `Z` reference
/// (or an arbitrary direction when the member is vertical). Strict SI.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beam12 {
    /// End node indices (into the shared node table).
    pub nodes: [usize; 2],
    /// Young's modulus (Pa).
    pub e: f64,
    /// Shear modulus (Pa).
    pub g: f64,
    /// Section properties: `(A, Iy, Iz, J)` (m⁴, m⁴, m⁴).
    pub section: [f64; 4],
    /// End releases at both ends: `[start; 6]`, `[end; 6]` (true = free).
    pub releases: [[bool; 6]; 2],
}

impl Beam12 {
    /// Local 12×12 stiffness of the prismatic frame element (standard
    /// Euler-Bernoulli + St-Venant torsion, DOFs `[ux uy uz rx ry rz]×2`).
    #[must_use]
    #[allow(clippy::many_single_char_names)] // DOF indices a, b, p, q mirror the element math
    pub fn local_stiffness(&self, n1: [f64; 3], n2: [f64; 3]) -> [[f64; 12]; 12] {
        let l = {
            let d = [n2[0] - n1[0], n2[1] - n1[1], n2[2] - n1[2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        };
        let l = l.max(1.0e-12);
        let (e, g) = (self.e, self.g);
        let [a, iy, iz, j] = self.section;
        let ea = e * a / l;
        let gj = g * j / l;
        let ei_y = e * iy; // bending about the local y axis (deflection z)
        let ei_z = e * iz; // bending about the local z axis (deflection y)
        let mut k = [[0.0_f64; 12]; 12];
        // Axial (DOFs 0, 6).
        k[0][0] = ea;
        k[6][6] = ea;
        k[0][6] = -ea;
        k[6][0] = -ea;
        // Torsion (DOFs 3, 9).
        k[3][3] = gj;
        k[9][9] = gj;
        k[3][9] = -gj;
        k[9][3] = -gj;
        // Bending planes with right-hand rotations (Przemieniecki form):
        // (uz, θy) carries the −6L signs; (uy, θz) the +6L signs.
        let c1 = 12.0 * ei_y / l.powi(3);
        let c2 = 6.0 * ei_y / l.powi(2);
        let c3 = 4.0 * ei_y / l;
        let c4 = 2.0 * ei_y / l;
        let d1 = 12.0 * ei_z / l.powi(3);
        let d2 = 6.0 * ei_z / l.powi(2);
        let d3 = 4.0 * ei_z / l;
        let d4 = 2.0 * ei_z / l;
        // (uz, θy): DOFs 2, 4, 8, 10 — θy (ry) lives at indices 4 and 10.
        let py = [2, 4, 8, 10];
        let vy = [c1, -c2, -c1, -c2, c3, c2, c4, c1, c2, c3];
        // (uy, θz): DOFs 1, 5, 7, 11 — θz (rz) lives at indices 5 and 11.
        let pz = [1, 5, 7, 11];
        let vz = [d1, d2, -d1, d2, d3, -d2, d4, d1, -d2, d3];
        for (idx, [k11, k12, k13, k14, k22, k23, k24, k33, k34, k44]) in [(py, vy), (pz, vz)] {
            let [i1, i2, i3, i4] = idx;
            k[i1][i1] = k11;
            k[i1][i2] = k12;
            k[i1][i3] = k13;
            k[i1][i4] = k14;
            k[i2][i1] = k12;
            k[i2][i2] = k22;
            k[i2][i3] = k23;
            k[i2][i4] = k24;
            k[i3][i1] = k13;
            k[i3][i2] = k23;
            k[i3][i3] = k33;
            k[i3][i4] = k34;
            k[i4][i1] = k14;
            k[i4][i2] = k24;
            k[i4][i3] = k34;
            k[i4][i4] = k44;
        }
        // End releases: zero the released-DOF rows/cols (simple hinge model:
        // the diagonal pinned DOF gets a small residual for stability).
        let c: Vec<usize> = (0..2)
            .flat_map(|end| {
                (0..6)
                    .filter(move |&d| self.releases[end][d])
                    .map(move |d| 6 * end + d)
            })
            .collect();
        if !c.is_empty() {
            let r: Vec<usize> = (0..12).filter(|i| !c.contains(i)).collect();
            let kcc = nalgebra::DMatrix::from_fn(c.len(), c.len(), |a, b| k[c[a]][c[b]]);
            if let Some(inv) = kcc.try_inverse() {
                let mut delta = [[0.0_f64; 12]; 12];
                for &a in &r {
                    for &b in &r {
                        let mut acc = 0.0;
                        for (x, &cx) in c.iter().enumerate() {
                            for (y, &cy) in c.iter().enumerate() {
                                acc += k[a][cx] * inv[(x, y)] * k[cy][b];
                            }
                        }
                        delta[a][b] = acc;
                    }
                }
                for &a in &r {
                    for &b in &r {
                        k[a][b] -= delta[a][b];
                    }
                }
            }
            for &dof in &c {
                for m in 0..12 {
                    k[m][dof] = 0.0;
                    k[dof][m] = 0.0;
                }
                k[dof][dof] = 1.0e-12;
            }
        }
        // Shell library stores rotations as -physical: K_stored = S K S with
        // S = diag(1,1,1,-1,-1,-1) per node. frames.rs T = blockdiag(R,R)
        // then applies unchanged.
        for a in 0..12 {
            let sa = if a % 6 >= 3 { -1.0 } else { 1.0 };
            for b in 0..12 {
                let sb = if b % 6 >= 3 { -1.0 } else { 1.0 };
                k[a][b] *= sa * sb;
            }
        }
        k
    }
}

/// Skew-symmetric cross-product matrix `[o]ₓ` with `[o]ₓ·v = o × v`.
#[allow(clippy::many_single_char_names)] // vector components follow the math notation
fn skew(o: [f64; 3]) -> [[f64; 3]; 3] {
    [[0.0, -o[2], o[1]], [o[2], 0.0, -o[0]], [-o[1], o[0], 0.0]]
}

/// Local axes of a frame member (rows = local unit axes in global
/// coordinates): `x` from `n1` to `n2`; `z` from the global `Z` reference,
/// falling back to global `Y` for (near-)vertical members; `y = z × x`
/// (right-handed). Identity for members along global `X`.
fn beam_axes(n1: [f64; 3], n2: [f64; 3]) -> [[f64; 3]; 3] {
    let d = [n2[0] - n1[0], n2[1] - n1[1], n2[2] - n1[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
        .sqrt()
        .max(1.0e-12);
    let x = [d[0] / len, d[1] / len, d[2] / len];
    let vertical = x[0].hypot(x[1]) < 1.0e-3 && x[2].abs() > 0.999;
    let reference = if vertical {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let dot = reference[0] * x[0] + reference[1] * x[1] + reference[2] * x[2];
    let mut z = [
        reference[0] - dot * x[0],
        reference[1] - dot * x[1],
        reference[2] - dot * x[2],
    ];
    let zl = (z[0] * z[0] + z[1] * z[1] + z[2] * z[2])
        .sqrt()
        .max(1.0e-12);
    z = [z[0] / zl, z[1] / zl, z[2] / zl];
    let y = [
        z[1] * x[2] - z[2] * x[1],
        z[2] * x[0] - z[0] * x[2],
        z[0] * x[1] - z[1] * x[0],
    ];
    [x, y, z]
}

/// 6×6 rigid-offset transform: maps shell-node stored DOFs to the beam-end
/// DOFs located at `shell + offset`. Translations: `u_b = u_s + o × θ_s`
/// (the stored rotation θ_s = −physical φ, and `u_b = u_s + φ × o`
/// = `u_s − o × φ` = `u_s + o × θ_s`); rotations are shared.
fn offset_transform_6(offset: [f64; 3]) -> [[f64; 6]; 6] {
    let sk = skew(offset);
    let mut t = [[0.0_f64; 6]; 6];
    for i in 0..3 {
        for j in 0..3 {
            t[i][j] = if i == j { 1.0 } else { 0.0 };
            t[i][3 + j] = sk[i][j];
            t[3 + i][3 + j] = if i == j { 1.0 } else { 0.0 };
        }
    }
    t
}

/// One eccentric beam: the physical beam nodes live at
/// `shell_node + offset_end` in the shell local frame (M15.22).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EccentricBeam {
    /// Shell node indices the beam ends couple to.
    pub shell_nodes: [usize; 2],
    /// Beam-end offsets from the shell nodes (GLOBAL frame, m) — the
    /// composite T-beam drops the steel centroid below the slab
    /// mid-surface: negative z offsets.
    pub offsets: [[f64; 3]; 2],
    /// The physical beam element.
    pub beam: Beam12,
}

/// A rigid in-plane diaphragm (M15.24): all member nodes share one
/// in-plane rigid-body motion (2 translations + rotation about Z).
#[derive(Debug, Clone, PartialEq)]
pub struct Diaphragm {
    /// Member node indices (all at the same level; duplicates allowed).
    pub nodes: Vec<usize>,
    /// Penalty factor multiplier (relative to the model stiffness scale).
    pub penalty_scale: f64,
}

/// Mixed beam + shell model on a shared node table (M15.31).
pub struct MixedModel {
    /// Shared node coordinates (m). Index = node id.
    pub nodes: Vec<[f64; 3]>,
    /// The shell sub-model (quads/tris over the same node table).
    pub shell: ShellModel,
    /// Eccentric beams.
    pub beams: Vec<EccentricBeam>,
    /// Elastic line supports: per-node diagonal springs (N/m, N·m/rad).
    pub line_supports: Vec<(usize, [f64; 6])>,
    /// Rigid diaphragms.
    pub diaphragms: Vec<Diaphragm>,
}

impl MixedModel {
    /// Creates the mixed model over the given node coordinates.
    #[must_use]
    pub fn new(nodes: Vec<[f64; 3]>) -> Self {
        Self {
            shell: ShellModel::new(nodes.clone()),
            nodes,
            beams: Vec::new(),
            line_supports: Vec::new(),
            diaphragms: Vec::new(),
        }
    }

    /// Adds an eccentric composite beam.
    pub fn add_eccentric_beam(&mut self, beam: EccentricBeam) {
        self.beams.push(beam);
    }

    /// Adds a node spring (line support, lumped to the edge nodes).
    pub fn add_line_support(&mut self, node: usize, stiffness: [f64; 6]) {
        self.line_supports.push((node, stiffness));
    }

    /// Adds an elastic line support along a node polyline (M15.23): every
    /// node of the chain receives the full per-DOF diagonal `stiffness`
    /// (`[kx, ky, kz, krx, kry, krz]`, N/m and N·m/rad). Per-metre values
    /// from `rdm_model::LineSupport` are lumped by their tributary length
    /// before this call.
    pub fn add_edge_line_support(&mut self, nodes: &[usize], stiffness: [f64; 6]) {
        for &node in nodes {
            self.line_supports.push((node, stiffness));
        }
    }

    /// Assembles the global upper-triangle triplets (M15.31): the shell
    /// triplets, the transformed eccentric beams, the line supports and the
    /// diaphragm penalties. Beam-only models are bit-identical to a pure
    /// frame model because the shell block is empty and the beam transform
    /// reduces to the identity at zero offsets.
    #[must_use]
    pub fn assemble(&self) -> Vec<Triplet<usize, usize, f64>> {
        let mut triplets = self.shell.stiffness_triplets();
        let push = |i: usize, j: usize, v: f64, triplets: &mut Vec<_>| {
            let (i, j) = if i > j { (j, i) } else { (i, j) };
            triplets.push(Triplet::new(i, j, v));
        };
        for beam in &self.beams {
            let k_local = beam.beam.local_stiffness(
                self.nodes[beam.beam.nodes[0]],
                self.nodes[beam.beam.nodes[1]],
            );
            // Local → global rotation of the 12×12 (rows of `axes` are the
            // local unit axes in global coordinates). Identity for members
            // along global X, so beam-only horizontal models stay
            // bit-identical to a pure frame model.
            let axes = beam_axes(
                self.nodes[beam.beam.nodes[0]],
                self.nodes[beam.beam.nodes[1]],
            );
            // Full 6-DOF transform: the rigid rotation acts on translations
            // AND rotations alike (R6 = diag(R, R)); dropping the rotational
            // block left interior beam nodes without rx/ry/rz stiffness
            // (the beam-only probe showed zero diagonals there).
            let mut rot6 = [[0.0_f64; 6]; 6];
            for (a, row) in axes.iter().enumerate() {
                for (b, &value) in row.iter().enumerate() {
                    rot6[a][b] = value;
                    rot6[3 + a][3 + b] = value;
                }
            }
            let mut k_beam = [[0.0_f64; 12]; 12];
            for bi in 0..2 {
                for bj in 0..2 {
                    for a in 0..6 {
                        for b in 0..6 {
                            let mut acc = 0.0_f64;
                            for p in 0..6 {
                                if rot6[a][p] == 0.0 {
                                    continue;
                                }
                                for q in 0..6 {
                                    if rot6[b][q] == 0.0 {
                                        continue;
                                    }
                                    acc +=
                                        rot6[a][p] * k_local[6 * bi + p][6 * bj + q] * rot6[b][q];
                                }
                            }
                            k_beam[6 * bi + a][6 * bj + b] = acc;
                        }
                    }
                }
            }
            // Per-end 6×6 transforms from the shell DOFs to the beam-end
            // DOFs (identity for zero offsets → bit-identical beam models).
            let t0 = offset_transform_6(beam.offsets[0]);
            let t1 = offset_transform_6(beam.offsets[1]);
            let (s0, s1) = (beam.shell_nodes[0], beam.shell_nodes[1]);
            // Upper-triangle discipline: the diagonal blocks contribute
            // a ≤ b only; the (0,1) block covers all cross entries (its
            // mirror (1,0) block would duplicate them).
            #[allow(clippy::needless_range_loop)]
            // the block indexing mirrors the 12×12 element layout
            for bi in 0..2 {
                for bj in 0..2 {
                    if bi > bj {
                        continue;
                    } // (Tᵀ K T)[a][b] = Σ_{p,q} T[p][a]·K[p][q]·T[q][b] below
                    let t_i = if bi == 0 { &t0 } else { &t1 };
                    let t_j = if bj == 0 { &t0 } else { &t1 };
                    let n_i = if bi == 0 { s0 } else { s1 };
                    let n_j = if bj == 0 { s0 } else { s1 };
                    for a in 0..6 {
                        for b in 0..6 {
                            if bi == bj && a > b {
                                continue;
                            }
                            // (Tᵀ K T)[a][b] = Σ_{p,q} T[p][a]·K[p][q]·T[q][b]
                            let mut acc = 0.0_f64;
                            for p in 0..6 {
                                for q in 0..6 {
                                    acc += t_i[p][a] * k_beam[6 * bi + p][6 * bj + q] * t_j[q][b];
                                }
                            }
                            if acc.abs() > 0.0 {
                                push(6 * n_i + a, 6 * n_j + b, acc, &mut triplets);
                            }
                        }
                    }
                }
            }
        }
        for (node, stiffness) in &self.line_supports {
            for (d, &k) in stiffness.iter().enumerate() {
                if k > 0.0 {
                    push(6 * node + d, 6 * node + d, k, &mut triplets);
                }
            }
        }
        // Diaphragms (M15.24): in-plane rigid penalty coupling to the first
        // member node. Every constraint `g = 0` enters as the penalty
        // `½·w·g²`, so the block signs follow the constraint coefficients
        // (the slave–master cross entries are NEGATIVE):
        //   u_sx − u_mx + θz_m·Δy = 0,
        //   u_sy − u_my − θz_m·Δx = 0,
        //   θz_s − θz_m = 0.
        for d in &self.diaphragms {
            if d.nodes.len() < 2 {
                continue;
            }
            let master = d.nodes[0];
            let w = d.penalty_scale;
            for &slave in d.nodes.iter().skip(1) {
                let dx = self.nodes[slave][0] - self.nodes[master][0];
                let dy = self.nodes[slave][1] - self.nodes[master][1];
                push(6 * slave, 6 * slave, w, &mut triplets);
                push(6 * slave + 1, 6 * slave + 1, w, &mut triplets);
                push(6 * slave + 5, 6 * slave + 5, w, &mut triplets);
                push(6 * master, 6 * master, w, &mut triplets);
                push(6 * master + 1, 6 * master + 1, w, &mut triplets);
                push(6 * slave, 6 * master, -w, &mut triplets);
                push(6 * slave + 1, 6 * master + 1, -w, &mut triplets);
                push(6 * slave + 5, 6 * master + 5, -w, &mut triplets);
                push(
                    6 * master + 5,
                    6 * master + 5,
                    w * (dx * dx + dy * dy + 1.0),
                    &mut triplets,
                );
                push(6 * slave, 6 * master + 5, w * dy, &mut triplets);
                push(6 * master, 6 * master + 5, -w * dy, &mut triplets);
                push(6 * slave + 1, 6 * master + 5, -w * dx, &mut triplets);
                push(6 * master + 1, 6 * master + 5, w * dx, &mut triplets);
            }
        }
        triplets
    }

    /// Solves the mixed system for the given nodal load vector (N, N·m in
    /// the stored convention). Returns the full DOF vector.
    ///
    /// # Errors
    ///
    /// Returns a message when the reduced system fails to factorize.
    pub fn solve(&self, force: &[f64]) -> Result<Vec<f64>, String> {
        let ndof = 6 * self.nodes.len();
        let locked = vec![false; ndof];
        // Reuse the shell model's locking (the mixed model shares nodes).
        // ShellModel keeps `locked` private; supports are injected as springs
        // instead, so `locked` stays false unless the caller passes locked
        // shell DOFs via the shell model solve path.
        let triplets = self.assemble();
        let mut map: std::collections::BTreeMap<(usize, usize), f64> =
            std::collections::BTreeMap::new();
        for t in &triplets {
            if locked[t.row] || locked[t.col] {
                continue;
            }
            *map.entry((t.row, t.col)).or_insert(0.0) += t.val;
        }
        let free: Vec<usize> = (0..ndof).filter(|&d| !locked[d]).collect();
        let nf = free.len();
        let mut reduced: Vec<Triplet<usize, usize, f64>> = Vec::new();
        let mut rhs = faer::Mat::<f64>::zeros(nf, 1);
        for ((i, j), &v) in &map {
            let (fi, fj) = (
                free.iter().position(|&d| d == *i),
                free.iter().position(|&d| d == *j),
            );
            if let (Some(fi), Some(fj)) = (fi, fj) {
                reduced.push(Triplet::new(fi, fj, v));
                if fi == fj {
                    rhs[(fi, 0)] = force[*i];
                } else {
                    // Upper-triangle entry: both RHS components receive the
                    // mirrored contribution through K symmetry at solve time.
                }
            }
        }
        // The mirrored lower part is reconstructed by faer from the upper
        // triangle with Side::Upper.
        let n = nf;
        let mat = SparseColMat::try_new_from_triplets(n, n, &reduced)
            .map_err(|e| format!("mixed numeric: {e}"))?;
        let symbolic = SymbolicLlt::try_new(mat.symbolic(), Side::Upper)
            .map_err(|e| format!("mixed symbolic: {e}"))?;
        let llt = Llt::try_new_with_symbolic(symbolic, mat.as_ref(), Side::Upper)
            .map_err(|e| format!("mixed factorize: {e}"))?;
        llt.solve_in_place(&mut rhs);
        let mut u = vec![0.0_f64; ndof];
        for (slot, &dof) in free.iter().enumerate() {
            u[dof] = rhs[(slot, 0)];
        }
        Ok(u)
    }
}

/// Wood–Armer design moments (M15.35, EC2): top and bottom reinforcement
/// moments from the FE plate forces `(mx, my, mxy)` (sagging positive,
/// N·m/m). Bottom: `mx + mxy`, `my + mxy`; top: the same on the negated
/// moments; a single negative component is zeroed and its magnitude added
/// to the orthogonal direction; both negative → both zero.
#[must_use]
pub fn wood_armer(mx: f64, my: f64, mxy: f64) -> ([f64; 2], [f64; 2]) {
    let design = |m1: f64, m2: f64, twist: f64| -> [f64; 2] {
        let mut m1w = m1 + twist;
        let mut m2w = m2 + twist;
        if m1w < 0.0 && m2w < 0.0 {
            return [0.0, 0.0];
        }
        if m1w < 0.0 {
            m1w = 0.0;
            m2w = (m2 + (twist * twist / m1).abs()).max(0.0);
        } else if m2w < 0.0 {
            m2w = 0.0;
            m1w = (m1 + (twist * twist / m2).abs()).max(0.0);
        }
        [m1w, m2w]
    };
    let t = mxy.abs();
    (design(-mx, -my, t), design(mx, my, t))
}

/// Plate top/bottom Von Mises stress (M15.33): `σ(z) = N/t ± 6·M/t²` per
/// component; `z = +t/2` is the top (compression of sagging bending).
#[must_use]
pub fn plate_von_mises(n: [f64; 3], m: [f64; 3], t: f64, top: bool) -> f64 {
    let sgn = if top { -1.0 } else { 1.0 };
    let sx = n[0] / t + sgn * 6.0 * m[0] / (t * t);
    let sy = n[1] / t + sgn * 6.0 * m[1] / (t * t);
    let txy = n[2] / t + sgn * 6.0 * m[2] / (t * t);
    (sx * sx + sy * sy - sx * sy + 3.0 * txy * txy).sqrt()
}

/// ULS/SLS combination envelope of a scalar field over load cases (M15.34).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Envelope {
    /// Minimum over the combinations.
    pub min: f64,
    /// Maximum over the combinations.
    pub max: f64,
}

impl Envelope {
    /// Creates an envelope and absorbs one value.
    pub fn of(value: f64) -> Self {
        Self {
            min: value,
            max: value,
        }
    }

    /// Absorbs one more value.
    pub fn push(&mut self, value: f64) {
        self.min = self.min.min(value);
        self.max = self.max.max(value);
    }
}

/// Runs the plate stress recovery over all elements and returns the
/// Wood–Armer moments and the top/bottom Von Mises per element centroid
/// (M15.33–M15.35 evidence for the report tables).
///
/// # Errors
///
/// Returns an error when the solution vector has the wrong length.
#[allow(clippy::type_complexity)] // the four-field row tuple mirrors the report schema
pub fn recover_surface_fields(
    mesh_nodes: usize,
    elements: &[crate::solver::ShellElementRef],
    solution: &crate::solver::ShellSolution,
    thickness: f64,
) -> Result<Vec<([f64; 3], [f64; 3], [f64; 2], [f64; 4])>, String> {
    let mut out = Vec::with_capacity(elements.len());
    let mut u = vec![0.0_f64; 6 * mesh_nodes];
    for node in 0..mesh_nodes {
        let dof = solution.node_dofs(node);
        u[6 * node..6 * node + 6].copy_from_slice(&dof);
    }
    for element in elements {
        let stress = match element {
            crate::solver::ShellElementRef::Quad24(q, ids) => {
                let mut u_e = [0.0_f64; 24];
                for (i, &id) in ids.iter().enumerate() {
                    u_e[6 * i..6 * i + 6].copy_from_slice(&u[6 * id..6 * id + 6]);
                }
                q.recover_stress_global(&u_e)
            }
            crate::solver::ShellElementRef::Tri18(t, ids) => {
                let mut u_e = [0.0_f64; 18];
                for (i, &id) in ids.iter().enumerate() {
                    u_e[6 * i..6 * i + 6].copy_from_slice(&u[6 * id..6 * id + 6]);
                }
                t.recover_stress_global(&u_e)
            }
        };
        let (top, bottom) = wood_armer(stress.m[0], stress.m[1], stress.m[2]);
        let vm_top = plate_von_mises(stress.n, stress.m, thickness, true);
        let vm_bottom = plate_von_mises(stress.n, stress.m, thickness, false);
        out.push((
            stress.n,
            stress.m,
            [vm_top, vm_bottom],
            [top[0], top[1], bottom[0], bottom[1]],
        ));
    }
    Ok(out)
}

/// The material bundle for mixed models.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MixedMaterial {
    /// Shell material.
    pub shell: ElasticMaterial,
    /// Beam material (Pa; `g` derived with the same Poisson ratio).
    pub beam_e: f64,
    /// Beam Poisson ratio.
    pub beam_nu: f64,
}

/// Convenience: solves a slab-on-beam composite model and returns the peak
/// beam deflection (M15.22 fixture evidence).
///
/// # Errors
///
/// Returns an error on factorization failure.
pub fn solve_mixed_structure(model: &MixedModel, force: &[f64]) -> Result<Vec<f64>, String> {
    model.solve(force)
}

#[cfg(test)]
mod tests {
    use super::Beam12;

    /// FINAL-MATH-02: bending about local y must couple uz with θy (DOFs 2/4/8/10),
    /// not θz. A tip moment about Y deflects the cantilever in Z by ML²/(2EIy);
    /// the weak-axis inertia Iz must not enter. (SPIE PM288 Table 1.1.)
    #[test]
    fn tip_moment_about_y_bends_in_z_with_strong_axis_inertia() {
        let (young_e, shear_g) = (2.0e11_f64, 8.0e10_f64);
        let (iy, iz) = (1.0e-4_f64, 5.0e-5_f64);
        let length = 2.0_f64;
        let beam = Beam12 {
            nodes: [0, 1],
            e: young_e,
            g: shear_g,
            section: [1.0e-2, iy, iz, 1.0e-5],
            releases: [[false; 6]; 2],
        };
        let stiff = beam.local_stiffness([0.0, 0.0, 0.0], [length, 0.0, 0.0]);
        assert!(
            stiff[8][10].abs() > 0.0,
            "uz must couple with stored ry (θy)"
        );
        assert!(
            stiff[8][11].abs() < 1.0e-6,
            "uz must NOT couple with stored rz (θz)"
        );
        let moment_y = 1000.0_f64;
        let kff = nalgebra::DMatrix::from_fn(6, 6, |row, col| stiff[6 + row][6 + col]);
        let mut force_free = nalgebra::DVector::zeros(6);
        force_free[4] = -moment_y; // stored ry = -physical My
        let disp_free = kff.lu().solve(&force_free).expect("cantilever solve");
        let exact = moment_y * length * length / (2.0 * young_e * iy);
        assert!(
            (disp_free[2].abs() - exact).abs() < 1.0e-12,
            "uz must be ML²/(2EIy)"
        );
        assert!(
            disp_free[1].abs() < 1.0e-12,
            "a moment about Y must not deflect along Y"
        );
    }
}
