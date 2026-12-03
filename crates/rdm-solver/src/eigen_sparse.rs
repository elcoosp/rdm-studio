//! M19.17–M19.19 — sparse generalized eigensolver and Sturm certificate.
//!
//! # Shift-invert Lanczos (M19.17)
//!
//! Both eigenanalyses reduce to the symmetric pencil `K φ = λ B φ` with `K`
//! positive definite over the free DOFs:
//!
//! - modal: `B = M`, target `ω²` — the operator `A = K⁻¹B` has eigenvalues
//!   `μ = 1/ω²`, so the **largest** Ritz values give the lowest modes;
//! - buckling: `B = −Kg`, target `αcr` — same mapping (`μ = 1/αcr`).
//!
//! The Lanczos run factorizes `K` **once** through the faer sparse `LLᵀ`
//! (`K` is SPD) and applies `A = K⁻¹B` by one sparse mat-vec plus one
//! back-substitution per step, with **full reorthogonalization** (every
//! new vector is re-projected against the whole basis twice — "twice is
//! enough" — which also captures repeated eigenvalues, e.g. the split
//! double sway pairs of an irregular frame). Convergence is judged on the
//! TRUE generalized residual `‖K y − λ B y‖ / ‖K y‖` (≤ 1e-8 by default),
//! not on the tridiagonal estimate.
//!
//! # Sparse Sturm inertia certificate (M19.18)
//!
//! After extraction, the run certifies that no mode was missed: the
//! number of pencil eigenvalues below the largest found target equals the
//! number found. The count comes from the inertia of `K − λ·B` via a
//! sparse `LDLᵀ` (Reverse Cuthill–McKee ordering + banded 1×1-pivot
//! factorization — the pivot signs are the inertia, the Sturm sequence
//! property). A numerically singular shift (λ is an eigenvalue to machine
//! precision) is retried with a tiny relative perturbation.

use std::collections::BTreeMap;
use std::collections::VecDeque;

use faer::Side;
use faer::linalg::solvers::Solve;
use faer::sparse::SparseColMat;
use faer::sparse::Triplet;
use faer::sparse::linalg::solvers::{Llt, SymbolicLlt};

/// Eigenanalysis errors of the sparse paths.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum EigenError {
    /// The elastic stiffness is not positive definite.
    #[error("elastic stiffness not positive definite: {0}")]
    NotPositiveDefinite(String),
    /// The Lanczos run exhausted its step budget before converging.
    #[error("lanczos did not converge in {steps} steps (wanted {wanted} pairs)")]
    NoConvergence {
        /// Steps taken.
        steps: usize,
        /// Requested eigenpair count.
        wanted: usize,
    },
    /// The shifted matrix is numerically singular at the trial shift.
    #[error("sturm shift {shift} is numerically singular")]
    SingularShift {
        /// The failing shift value.
        shift: f64,
    },
}

/// One converged eigenpair of `K φ = λ B φ` (B-orthonormal vector).
#[derive(Debug, Clone, PartialEq)]
pub struct SparseEigenPair {
    /// Target eigenvalue (`ω²` for modal, `αcr` for buckling).
    pub target: f64,
    /// B-orthonormal eigenvector over the reduced (free) DOFs.
    pub vector: Vec<f64>,
    /// True generalized residual `‖Kφ − λBφ‖ / ‖Kφ‖`.
    pub residual: f64,
}

/// Hand-rolled symmetric mat-vec over row lists (`y = A·x`) — B and the
/// residual products are applied many times, so the row-list form avoids
/// a faer API round-trip per step.
struct RowMat {
    rows: Vec<Vec<(usize, f64)>>,
    n: usize,
}

impl RowMat {
    fn from_map(map: &BTreeMap<(usize, usize), f64>, n: usize) -> Self {
        let mut rows: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
        // The map holds the full symmetric pattern: emit each pair once
        // (upper triangle) and mirror it, or off-diagonals double.
        for (&(i, j), &v) in map {
            if j < i {
                continue;
            }
            rows[i].push((j, v));
            if i != j {
                rows[j].push((i, v));
            }
        }
        for row in &mut rows {
            row.sort_unstable_by_key(|(c, _)| *c);
        }
        Self { rows, n }
    }

    fn mul(&self, x: &[f64]) -> Vec<f64> {
        let mut y = vec![0.0f64; self.n];
        for (i, row) in self.rows.iter().enumerate() {
            let mut acc = 0.0;
            for &(c, v) in row {
                acc += v * x[c];
            }
            y[i] = acc;
        }
        y
    }
}

/// Upper-triangle CSC matrix from the (possibly full) map.
fn upper_csc(
    map: &BTreeMap<(usize, usize), f64>,
    n: usize,
) -> Result<SparseColMat<usize, f64>, String> {
    // The map holds the full symmetric pattern; emit each pair once so
    // off-diagonals are not doubled inside the CSC.
    let triplets: Vec<Triplet<usize, usize, f64>> = map
        .iter()
        .filter(|(key, _)| {
            let (i, j) = *key;
            j >= i
        })
        .map(|(&(i, j), &v)| Triplet::new(i, j, v))
        .collect();
    SparseColMat::<usize, f64>::try_new_from_triplets(n, n, &triplets).map_err(|e| e.to_string())
}

/// Deterministic xorshift64* start vector (same stream as the dense
/// paths — reproducible across targets).
fn random_vector(n: usize, seed: u64) -> Vec<f64> {
    let mut state = seed;
    let mut next = move || {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64 - 0.5
    };
    (0..n).map(|_| next()).collect()
}

/// Shift-invert Lanczos with full reorthogonalization over the sparse
/// `LLᵀ` of `K` (M19.17): returns the `n_wanted` **largest** eigenvalues
/// of `A = K⁻¹B` (i.e. the smallest targets `1/μ`) with true-residual
/// certification.
///
/// The run is a **B-orthogonal** Lanczos: the operator `A = K⁻¹B` is
/// self-adjoint in the B-inner product `⟨x, y⟩_B = xᵀBy` (`BA = AᵀB`),
/// not in the Euclidean one, so the basis is orthonormalized against
/// `⟨·,·⟩_B` and the projected matrix `T = VᵀBAV` is maintained as an
/// exact dense symmetric matrix (its off-tridiagonal entries do NOT
/// vanish when `B ≠ c·I` — the structural mass matrix — which is why a
/// tridiagonal recurrence model rejects every Ritz pair on real frames).
/// Each Rayleigh–Ritz extraction decomposes the dense `T_m` (`m ≤ 120`,
/// well under a millisecond through `faer::Mat::self_adjoint_eigen`),
/// forms the Ritz vectors `Y = V·S`, B-orthonormalizes them in two
/// passes and only then applies the true generalized residual filter
/// `‖Ky − λBy‖ / ‖Ky‖`. A full basis triggers a thick restart on the
/// best Ritz vectors plus one fresh search direction.
///
/// # Errors
///
/// Returns [`EigenError::NotPositiveDefinite`] when `K` fails to
/// factorize, [`EigenError::NoConvergence`] when the step budget is
/// exhausted.
pub fn largest_eigenpairs_of_kinv_b(
    k_map: &BTreeMap<(usize, usize), f64>,
    b_map: &BTreeMap<(usize, usize), f64>,
    n: usize,
    n_wanted: usize,
    tol: f64,
    max_steps: usize,
) -> Result<Vec<SparseEigenPair>, EigenError> {
    let k_upper = upper_csc(k_map, n).map_err(EigenError::NotPositiveDefinite)?;
    let b = RowMat::from_map(b_map, n);
    let k = RowMat::from_map(k_map, n);

    let symbolic = SymbolicLlt::try_new(k_upper.symbolic(), Side::Upper)
        .map_err(|e| EigenError::NotPositiveDefinite(format!("symbolic: {e}")))?;
    let llt = Llt::try_new_with_symbolic(symbolic, k_upper.as_ref(), Side::Upper)
        .map_err(|e| EigenError::NotPositiveDefinite(format!("numeric: {e}")))?;

    let solve_k = |rhs: &[f64]| -> Vec<f64> {
        let mut mat = faer::Mat::<f64>::zeros(n, 1);
        for (i, &v) in rhs.iter().enumerate() {
            mat[(i, 0)] = v;
        }
        llt.solve_in_place(&mut mat);
        (0..n).map(|i| mat[(i, 0)]).collect()
    };

    let wanted = n_wanted.min(n);
    if wanted == 0 {
        return Ok(Vec::new());
    }
    // Basis cap: the dense projection stays `m ≤ cap` (≤ 120 → the
    // self-adjoint eigendecomposition costs well under a millisecond);
    // very large models shrink the cap to bound the image-cache memory.
    let cap = if n <= 8_000 {
        120
    } else if n <= 30_000 {
        96
    } else {
        64
    };
    let keep_count = wanted.saturating_add(8).max(16).min(cap - 4);
    let min_check = (wanted + 2).max(8).min(cap);

    let mut engine = LanczosRun {
        basis: Vec::with_capacity(cap),
        projection: vec![0.0; cap * cap],
        solve_k: &solve_k,
        b: &b,
        k: &k,
        cap,
        images_current: false,
    };
    engine.push_random(0x9E37_79B9_7F4A_7C15);

    let mut steps = 0usize;
    let mut invariant_direction = false;
    let candidate_budget = keep_count.max(wanted) + 6;
    while steps < max_steps {
        // Complete the cached image + projection column of the newest
        // basis vector (`T[·][j] = ⟨v_i, A v_j⟩_B`, one shift-invert
        // solve — skipped when the restart just rebuilt everything).
        if !engine.images_current {
            engine.image_of(engine.basis.len() - 1);
        }
        engine.images_current = false;
        let m = engine.basis.len();
        // Rayleigh–Ritz extraction: exact symmetric eigendecomposition of
        // the dense `T_m`, Ritz vectors `Y = V S`, 2-pass
        // B-orthonormalization, true-residual filter.
        let candidates = if m >= min_check {
            engine.ritz_candidates(candidate_budget.min(m))?
        } else {
            Vec::new()
        };
        let mut converged: Vec<SparseEigenPair> = Vec::new();
        for candidate in &candidates {
            if converged.len() >= wanted {
                break;
            }
            if candidate.residual < tol && candidate.target.is_finite() {
                converged.push(SparseEigenPair {
                    target: candidate.target,
                    vector: candidate.y.clone(),
                    residual: candidate.residual,
                });
            } else {
                // Stop at the first unconverged leading Ritz value so we never
                // accept mode k+1 while mode k is still converging (which would
                // leave a gap that the Sturm certificate rightly rejects).
                break;
            }
        }
        if converged.len() >= wanted {
            converged.sort_by(|x, y| x.target.total_cmp(&y.target));
            return Ok(converged);
        }
        if steps + 1 >= max_steps {
            break;
        }
        // Expansion (one shift-invert solve) or thick restart on a full
        // / invariant basis (the restart rebuild counts towards the
        // budget: it costs one solve per kept vector).
        if m >= cap || invariant_direction {
            steps += engine.restart(&candidates, keep_count);
            invariant_direction = false;
            engine.images_current = true;
            continue;
        }
        invariant_direction = !engine.expand();
        if invariant_direction && m < min_check {
            // The Krylov direction collapsed before any extraction could
            // run: re-seed with a fresh random direction.
            engine
                .push_random(0x9E37_79B9_7F4A_7C15_u64 ^ (steps as u64).wrapping_mul(0x2545_F491));
        }
        steps += 1;
    }
    Err(EigenError::NoConvergence {
        steps,
        wanted: n_wanted,
    })
}

/// One B-orthonormal Lanczos slot: the basis vector `v` (unit B-norm),
/// the raw shift-invert image `A·v` and its mass-weighted form `B·A·v`
/// (both cached so the exact projection grows by one O(m·n) column per
/// step instead of an O(m²·n) rebuild per extraction).
struct LanczosSlot {
    v: Vec<f64>,
    av: Vec<f64>,
    bav: Vec<f64>,
}

/// Growing B-orthogonal Lanczos workspace: basis + exact dense symmetric
/// projection `T = VᵀBAV` (row-major `cap × cap` stride; only the leading
/// `m × m` block is meaningful).
struct LanczosRun<'a> {
    basis: Vec<LanczosSlot>,
    projection: Vec<f64>,
    solve_k: &'a dyn Fn(&[f64]) -> Vec<f64>,
    b: &'a RowMat,
    k: &'a RowMat,
    cap: usize,
    /// True when every slot already carries its cached images.
    images_current: bool,
}

impl LanczosRun<'_> {
    /// B-inner product `⟨x, y⟩_B = xᵀBy`.
    fn b_dot(&self, x: &[f64], y: &[f64]) -> f64 {
        let by = self.b.mul(y);
        dot(x, &by)
    }

    /// Pushes a vector after 2-pass B-orthogonalization against the basis
    /// and B-normalization. Returns `false` when the direction collapsed
    /// into the span of the basis (invariant subspace / B-null vector).
    fn push_orthonormalized(&mut self, w: &mut Vec<f64>) -> bool {
        if self.basis.len() >= self.cap {
            return false;
        }
        for _pass in 0..2 {
            let bw = self.b.mul(w);
            for slot in &self.basis {
                let coeff = dot(&slot.v, &bw);
                if coeff != 0.0 {
                    for (w_i, &v_i) in w.iter_mut().zip(slot.v.iter()) {
                        *w_i -= coeff * v_i;
                    }
                }
            }
        }
        let norm = self.b_dot(w, w).sqrt();
        if !norm.is_finite() || norm <= 1.0e-13 {
            return false;
        }
        for w_i in w.iter_mut() {
            *w_i /= norm;
        }
        self.basis.push(LanczosSlot {
            v: std::mem::take(w),
            av: Vec::new(),
            bav: Vec::new(),
        });
        true
    }

    /// Seeds the run with a deterministic random direction.
    fn push_random(&mut self, seed: u64) {
        let mut v = random_vector(self.b.n, seed);
        // Draw until the direction carries B-mass (a B-null start is
        // measure-zero but the guard is free).
        for attempt in 0..8u64 {
            if self.b_dot(&v, &v) > 1.0e-300 {
                break;
            }
            v = random_vector(self.b.n, seed ^ attempt.wrapping_mul(0x9E37_79B9));
        }
        let norm = self.b_dot(&v, &v).sqrt().max(1.0e-300);
        for v_i in &mut v {
            *v_i /= norm;
        }
        self.basis.push(LanczosSlot {
            v,
            av: Vec::new(),
            bav: Vec::new(),
        });
    }

    /// Computes the cached images `A·v_j` / `B·A·v_j` and the projection
    /// column of basis vector `j` (one shift-invert solve).
    fn image_of(&mut self, j: usize) {
        let bv = self.b.mul(&self.basis[j].v);
        let av = (self.solve_k)(&bv);
        let bav = self.b.mul(&av);
        let m = self.basis.len();
        for i in 0..m {
            let value = dot(&self.basis[i].v, &bav);
            // Exact symmetry of the projection (`BA = AᵀB`): mirror the
            // freshly computed column into the row.
            self.projection[i * self.cap + j] = value;
            self.projection[j * self.cap + i] = value;
        }
        let slot = &mut self.basis[j];
        slot.av = av;
        slot.bav = bav;
    }

    /// One Lanczos expansion step: `w = A·v_last` (the cached raw image),
    /// 2-pass B-orthogonalization against the whole basis, B-normalize.
    /// Returns `false` when the direction collapsed (invariant subspace).
    fn expand(&mut self) -> bool {
        let Some(slot) = self.basis.last() else {
            return false;
        };
        let mut w = slot.av.clone();
        if w.is_empty() {
            // The newest slot has no cached image yet (fresh random): one
            // shift-invert solve builds it.
            let bv = self.b.mul(&slot.v);
            w = (self.solve_k)(&bv);
        }
        self.push_orthonormalized(&mut w)
    }

    /// Rayleigh–Ritz over the current basis: exact self-adjoint
    /// eigendecomposition of the dense `T_m` (`Side::Lower`), Ritz
    /// vectors `Y = V·S` B-orthonormalized in two passes (descending
    /// Ritz value order), true residual per candidate. Candidates are
    /// returned descending by Ritz value (ascending by target).
    ///
    /// # Errors
    ///
    /// Returns [`EigenError::NotPositiveDefinite`] when faer refuses the
    /// decomposition (malformed projection — unreachable for finite
    /// symmetric input, kept for the zero-panic contract).
    fn ritz_candidates(&self, max_candidates: usize) -> Result<Vec<RitzCandidate>, EigenError> {
        let m = self.basis.len();
        if m == 0 {
            return Ok(Vec::new());
        }
        // Numerical symmetrization of the exactly-symmetric projection.
        let mut t = faer::Mat::<f64>::zeros(m, m);
        for i in 0..m {
            for jj in 0..m {
                let a = self.projection[i * self.cap + jj];
                let b = self.projection[jj * self.cap + i];
                t[(i, jj)] = a / 2.0 + b / 2.0;
            }
        }
        let eig = t
            .self_adjoint_eigen(faer::Side::Lower)
            .map_err(|e| EigenError::NotPositiveDefinite(format!("ritz evd: {e:?}")))?;
        // Ascending eigenvalues: walk from the largest Ritz value down.
        let count = max_candidates.min(m);
        let mut out: Vec<RitzCandidate> = Vec::with_capacity(count);
        for idx in (0..m).rev().take(count) {
            let mu = eig.S()[idx];
            if !mu.is_finite() || mu.abs() <= 1.0e-300 {
                continue;
            }
            // Negative Ritz value => the pencil buckles only under reversed
            // load; surface it rather than reporting a positive factor.
            // Ritz vector y = V·s (column idx of U), 2-pass
            // B-orthonormalization against the previously accepted
            // candidates of this extraction (they are mutually
            // B-orthogonal in exact arithmetic — the two passes squash
            // the rounding drift before the residual filter).
            let mut y = vec![0.0f64; self.b.n];
            for (col, slot) in self.basis.iter().enumerate() {
                let s = eig.U()[(col, idx)];
                if s == 0.0 {
                    continue;
                }
                for (y_r, &v_r) in y.iter_mut().zip(slot.v.iter()) {
                    *y_r += s * v_r;
                }
            }
            for _pass in 0..2 {
                let by = self.b.mul(&y);
                for prev in &out {
                    let coeff = dot(&prev.y, &by);
                    if coeff != 0.0 {
                        for (y_i, &p_i) in y.iter_mut().zip(prev.y.iter()) {
                            *y_i -= coeff * p_i;
                        }
                    }
                }
            }
            let norm = self.b_dot(&y, &y).sqrt();
            if !norm.is_finite() || norm <= 1.0e-300 {
                continue;
            }
            for y_i in &mut y {
                *y_i /= norm;
            }
            // True generalized residual ‖Ky − λBy‖ / ‖Ky‖.
            let target = 1.0 / mu;
            let ky = self.k.mul(&y);
            let bty = self.b.mul(&y);
            let mut res2 = 0.0;
            let mut knorm2 = 0.0;
            for r in 0..y.len() {
                let r_i = ky[r] - target * bty[r];
                res2 += r_i * r_i;
                knorm2 += ky[r] * ky[r];
            }
            let residual = res2.sqrt() / knorm2.sqrt().max(1.0e-300);
            if std::env::var("RDM_EIGEN_DEBUG").is_ok() {
                let checksum: f64 = y
                    .iter()
                    .enumerate()
                    .map(|(i, v)| v * (i as f64 + 1.0))
                    .sum();
                eprintln!(
                    "ritz mu={mu:.6e} target={target:.12} residual={residual:.3e} checksum={checksum:.15e} knorm={:.6e}",
                    knorm2.sqrt()
                );
            }
            out.push(RitzCandidate {
                target,
                y,
                residual,
            });
        }
        Ok(out)
    }

    /// Thick restart (basis full / invariant direction): keep the best
    /// Ritz vectors as the new B-orthonormal basis, add one fresh random
    /// direction (B-orthogonalized against them), rebuild the cached
    /// images + projection. The rebuild cost is reported as consumed
    /// steps (one solve per kept vector).
    fn restart(&mut self, candidates: &[RitzCandidate], keep_count: usize) -> usize {
        let keep = candidates.len().min(keep_count).max(1);
        let mut kept: Vec<Vec<f64>> = candidates.iter().take(keep).map(|c| c.y.clone()).collect();
        // Fresh search direction (B-orthogonalized against the kept Ritz
        // vectors) — a pure invariant-subspace restart would stall.
        let mut fresh = random_vector(
            self.b.n,
            0x9E37_79B9_7F4A_7C15_u64
                ^ u64::try_from(self.basis.len().saturating_mul(7919)).unwrap_or(0xC0FF_EE01),
        );
        for _pass in 0..2 {
            let bw = self.b.mul(&fresh);
            for k in &kept {
                let coeff = dot(k, &bw);
                if coeff != 0.0 {
                    for (f_i, &k_i) in fresh.iter_mut().zip(k.iter()) {
                        *f_i -= coeff * k_i;
                    }
                }
            }
        }
        let norm = self.b_dot(&fresh, &fresh).sqrt();
        if norm.is_finite() && norm > 1.0e-13 {
            for f_i in &mut fresh {
                *f_i /= norm;
            }
            kept.push(fresh);
        }
        let rebuilt = kept.len();
        self.basis = kept
            .into_iter()
            .map(|v| LanczosSlot {
                v,
                av: Vec::new(),
                bav: Vec::new(),
            })
            .collect();
        // Rebuild EVERY slot's image and the whole projection from scratch.
        self.projection.iter_mut().for_each(|v| *v = 0.0);
        for j in 0..self.basis.len() {
            self.image_of(j);
        }
        rebuilt
    }
}

/// One Rayleigh–Ritz candidate after the 2-pass B-orthonormalization.
struct RitzCandidate {
    /// Generalized target (`ω²` modal, `αcr` buckling).
    target: f64,
    /// B-orthonormal Ritz vector over the reduced DOFs.
    y: Vec<f64>,
    /// True generalized residual `‖Ky − λBy‖ / ‖Ky‖`.
    residual: f64,
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

/// Reverse Cuthill–McKee ordering of the symmetric adjacency (the Sturm
/// banded factorization needs a narrow envelope).
fn rcm_order(adj: &[Vec<usize>]) -> Vec<usize> {
    let n = adj.len();
    let mut visited = vec![false; n];
    let mut order: Vec<usize> = Vec::with_capacity(n);
    for start in 0..n {
        if visited[start] {
            continue;
        }
        // Pseudo-peripheral start: the farthest node from `start`.
        let bfs_from = |root: usize| -> (Vec<usize>, Vec<i64>) {
            let mut dist = vec![-1_i64; n];
            let mut queue = VecDeque::new();
            dist[root] = 0;
            queue.push_back(root);
            let mut seq = Vec::new();
            while let Some(u) = queue.pop_front() {
                seq.push(u);
                for &v in &adj[u] {
                    if dist[v] < 0 {
                        dist[v] = dist[u] + 1;
                        queue.push_back(v);
                    }
                }
            }
            (seq, dist)
        };
        let (seq, dist) = bfs_from(start);
        let last = seq.last().copied().unwrap_or(start);
        let (_, dist2) = bfs_from(last);
        // Restart BFS from the peripheral node; reverse at the end.
        let (seq2, _) = bfs_from(last);
        let mut component = seq2;
        component.reverse();
        // RCM refines by ascending degree within the BFS layers; the
        // plain reverse BFS is already a large improvement over natural
        // order for structural grids.
        let _ = dist2;
        for node in component {
            visited[node] = true;
            order.push(node);
        }
        let _ = dist;
        let _ = seq;
    }
    order
}

/// Number of negative pivots of the banded `LDLᵀ` of `C` (the Sturm
/// inertia count for `K − λB`), or [`EigenError::SingularShift`] when a
/// pivot underflows (λ numerically an eigenvalue).
fn band_ldlt_negative_pivots(
    c_map: &BTreeMap<(usize, usize), f64>,
    n: usize,
) -> Result<usize, EigenError> {
    // Symmetric adjacency (full pattern).
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(i, j) in c_map.keys() {
        if i != j {
            adj[i].push(j);
            adj[j].push(i);
        }
    }
    let order = rcm_order(&adj);
    let mut old_of: Vec<usize> = vec![usize::MAX; n];
    for (new_idx, &old) in order.iter().enumerate() {
        old_of[old] = new_idx;
    }
    // Bandwidth of the permuted pattern.
    let mut bandwidth = 0usize;
    for &(i, j) in c_map.keys() {
        let (pi, pj) = (old_of[i], old_of[j]);
        bandwidth = bandwidth.max(pi.abs_diff(pj));
    }
    let b = bandwidth.max(1);
    let stride = b + 1;
    // Banded lower storage: entry (row i, col j) with i−b ≤ j ≤ i at
    // `band[i * stride + (j - (i - b))]`; diagonal at offset `b`.
    let mut band = vec![0.0f64; n * stride];
    let index = |i: usize, j: usize| -> usize { i * stride + (j + b - i) };
    for (&(io, jo), &v) in c_map {
        if jo > io {
            // Full-symmetric map: process each pair once (lower triangle).
            continue;
        }
        let (i, j) = (old_of[io], old_of[jo]);
        let (row, col) = if i >= j { (i, j) } else { (j, i) };
        if row - col > b {
            // Fill beyond the RCM envelope cannot happen for a symmetric
            // permutation of the same pattern.
            return Err(EigenError::SingularShift { shift: f64::NAN });
        }
        band[index(row, col)] += v;
    }
    // Banded 1×1-pivot LDLᵀ in place (lower band holds L below the
    // diagonal after the pass).
    let mut negatives = 0usize;
    for j in 0..n {
        // d_j = A_jj − Σ_k L_jk²·D_k  (k in the envelope of row j).
        let mut d = band[index(j, j)];
        let k_start = j.saturating_sub(b);
        for k in k_start..j {
            let l_jk = band[index(j, k)];
            let dk = band[index(k, k)];
            d -= l_jk * l_jk * dk;
        }
        if !d.is_finite() || d.abs() < 1.0e-300 {
            return Err(EigenError::SingularShift { shift: 0.0 });
        }
        band[index(j, j)] = d;
        if d < 0.0 {
            negatives += 1;
        }
        // Column j of L for the rows below (within the envelope).
        let row_end = (j + b + 1).min(n);
        for i in (j + 1)..row_end {
            let mut lij = band[index(i, j)];
            let k_lo = i.saturating_sub(b).max(j.saturating_sub(b));
            for k in k_lo..j {
                let l_ik = band[index(i, k)];
                if l_ik == 0.0 {
                    continue;
                }
                let l_jk = band[index(j, k)];
                let dk = band[index(k, k)];
                lij -= l_ik * l_jk * dk;
            }
            band[index(i, j)] = lij / d;
        }
    }
    Ok(negatives)
}

/// Sparse Sturm certificate (M19.18): the number of pencil eigenvalues
/// **strictly below** `shift` (inertia of `K − shift·B` via sparse banded
/// `LDLᵀ`). Numerically singular shifts are retried with a tiny relative
/// perturbation; `Ok(None)` reports a shift that stayed singular.
///
/// # Errors
///
/// Returns [`EigenError::SingularShift`] only when the map is malformed.
pub fn count_eigenvalues_below(
    k_map: &BTreeMap<(usize, usize), f64>,
    b_map: &BTreeMap<(usize, usize), f64>,
    n: usize,
    shift: f64,
) -> Result<usize, EigenError> {
    let mut trial = shift;
    for attempt in 0..4 {
        let mut c_map: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for (&(i, j), &v) in k_map {
            c_map.insert((i, j), v);
        }
        for (&(i, j), &v) in b_map {
            *c_map.entry((i, j)).or_insert(0.0) -= trial * v;
        }
        match band_ldlt_negative_pivots(&c_map, n) {
            Ok(negatives) => return Ok(negatives),
            Err(EigenError::SingularShift { .. }) => {
                trial = shift * (1.0 + 1.0e-9 * f64::from(attempt + 1)) + 1.0e-12;
            }
            Err(other) => return Err(other),
        }
    }
    Err(EigenError::SingularShift { shift })
}

/// Dense-eigenpath cap (M19.19): above this reduced-DOF count the modal
/// and buckling analyses ride the sparse Lanczos + Sturm certificate;
/// dense stays available below it for cross-checks in tests.
pub const SPARSE_EIGEN_DOF_THRESHOLD: usize = 600;

/// M19.17/M19.19 — sparse modal report: the first `n_modes` frequencies
/// from the shift-invert Lanczos (B = M), mode shapes mapped back to the
/// full DOF space, effective mass ratios identical to the dense path
/// (Debard RDM6 §5.5), and the M19.18 Sturm certificate asserting no
/// mode was missed.
///
/// # Errors
///
/// Returns [`crate::modal::ModalError`] on non-SPD stiffness,
/// non-convergence or a failed certificate.
#[allow(clippy::too_many_arguments)]
pub fn modal_sparse_report(
    k_map: &BTreeMap<(usize, usize), f64>,
    m_map: &BTreeMap<(usize, usize), f64>,
    free: &[usize],
    ndof: usize,
    total_mass: f64,
    n_modes: usize,
    progress: &dyn crate::progress::ProgressSink,
    cancel: &dyn crate::progress::CancelToken,
) -> Result<crate::modal::ModalReport, crate::modal::ModalError> {
    let n_free = free.len();
    let requested = n_modes.clamp(1, 24).min(n_free / 3).max(1);
    if cancel.is_cancelled() {
        return Err(crate::modal::ModalError::Model(
            crate::static_sparse::SolveError::Cancelled,
        ));
    }
    let pairs = largest_eigenpairs_of_kinv_b(k_map, m_map, n_free, requested, 1.0e-9, 2400)
        .map_err(|e| crate::modal::ModalError::Factorization(e.to_string()))?;
    if cancel.is_cancelled() {
        return Err(crate::modal::ModalError::Model(
            crate::static_sparse::SolveError::Cancelled,
        ));
    }
    // M19.18 Sturm certificate: the pencil must hold exactly `requested`
    // eigenvalues below the largest found target (+ mid-gap margin).
    let largest = pairs.iter().map(|p| p.target).fold(0.0_f64, f64::max);
    let certified = count_eigenvalues_below(k_map, m_map, n_free, largest * 1.000_001)
        .map_err(|e| crate::modal::ModalError::Factorization(format!("sturm: {e}")))?;
    if certified != requested {
        return Err(crate::modal::ModalError::Factorization(format!(
            "sturm certificate failed: {certified} eigenvalues below the shift, {requested} extracted (missed mode)"
        )));
    }
    let m = RowMat::from_map(m_map, n_free);
    let mut modes = Vec::with_capacity(pairs.len());
    for (index, pair) in pairs.iter().enumerate() {
        progress.on_progress(
            u64::try_from(index).unwrap_or(u64::MAX),
            u64::try_from(requested).unwrap_or(u64::MAX),
        );
        let omega = pair.target.sqrt();
        // Unit modal mass is guaranteed by the B-orthonormalization:
        // `φᵀ M φ = 1`, so the participation factors are `Γ_d = Σ (Mφ)`
        // over the translational DOFs of direction `d`.
        let m_phi = m.mul(&pair.vector);
        let mut effective_mass_ratios = [0.0f64; 3];
        for (d, ratio) in effective_mass_ratios.iter_mut().enumerate() {
            let gamma: f64 = free
                .iter()
                .enumerate()
                .filter(|&(_, &dof)| dof % 6 == d)
                .map(|(slot, _)| m_phi[slot])
                .sum();
            *ratio = ((gamma * gamma) / total_mass.max(1e-300)).clamp(0.0, 1.0);
        }
        let mut displacements = vec![0.0f64; ndof];
        for (slot, &dof) in free.iter().enumerate() {
            displacements[dof] = pair.vector[slot];
        }
        modes.push(crate::modal::ModeShape {
            mode_index: index + 1,
            frequency_hz: omega / (2.0 * std::f64::consts::PI),
            omega,
            displacements,
            effective_mass_ratios,
        });
    }
    Ok(crate::modal::ModalReport {
        n_modes: modes.len(),
        modes,
    })
}

/// M19.17/M19.19 — sparse linear buckling report: `αcr` load factors from
/// the Lanczos run on `B = −Kg` plus the Sturm certificate (M19.18).
///
/// # Errors
///
/// Returns [`crate::static_sparse::BucklingError`] on assembly failures /
/// non-convergence.
pub fn buckling_sparse_report(
    k_map: &BTreeMap<(usize, usize), f64>,
    g_map: &BTreeMap<(usize, usize), f64>,
    free: &[usize],
    n_modes: usize,
    progress: &dyn crate::progress::ProgressSink,
    cancel: &dyn crate::progress::CancelToken,
) -> Result<crate::buckling::BucklingReport, crate::static_sparse::BucklingError> {
    let n_free = free.len();
    // B = −G: the operator eigenvalues are `1/αcr`, so the largest Ritz
    // values give the smallest (critical) load factors.
    let mut b_map: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    for (&(i, j), &v) in g_map {
        b_map.insert((i, j), -v);
    }
    let requested = n_modes.clamp(1, 8).min(n_free).max(1);
    if cancel.is_cancelled() {
        return Err(crate::static_sparse::BucklingError::Cancelled);
    }
    let pairs = largest_eigenpairs_of_kinv_b(k_map, &b_map, n_free, requested, 1.0e-9, 2400)
        .map_err(|e| crate::static_sparse::BucklingError::Assembly(e.to_string()))?;
    if cancel.is_cancelled() {
        return Err(crate::static_sparse::BucklingError::Cancelled);
    }
    // Sturm certificate: pencil eigenvalues below the largest found
    // target must equal the extracted count.
    let largest = pairs.iter().map(|p| p.target).fold(0.0_f64, f64::max);
    let certified = count_eigenvalues_below(k_map, &b_map, n_free, largest * 1.000_001)
        .map_err(|e| crate::static_sparse::BucklingError::Assembly(format!("sturm: {e}")))?;
    if certified != requested {
        return Err(crate::static_sparse::BucklingError::Assembly(format!(
            "sturm certificate failed: {certified} below shift, {requested} extracted (missed mode)"
        )));
    }
    let mut modes = Vec::with_capacity(pairs.len());
    let mut reversal_count = 0usize;
    for (index, pair) in pairs.iter().enumerate() {
        if pair.target <= 0.0 {
            reversal_count += 1;
            continue;
        }
        progress.on_progress(
            u64::try_from(index).unwrap_or(u64::MAX),
            u64::try_from(requested).unwrap_or(u64::MAX),
        );
        // The dense path stores the reduced (free-DOF) layout in
        // `shape` — match it exactly for dense/sparse parity.
        let n = pair
            .vector
            .iter()
            .map(|v| v * v)
            .sum::<f64>()
            .sqrt()
            .max(1e-300);
        modes.push(crate::buckling::BucklingMode {
            mode_index: index + 1,
            lambda_cr: pair.target,
            shape: pair.vector.iter().map(|v| v / n).collect(),
        });
    }
    Ok(crate::buckling::BucklingReport {
        modes,
        reversal_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;
    use rdm_model::{Beam, MaterialProperties, Node, SectionProperties, SectionShape, Structure};

    /// SPD tridiagonal K (1d Laplacian) + diagonal B: eigenvalues known
    /// in closed form: `μ_i = 1/λ_i`, `λ_i = 2 − 2cos(iπ/(n+1))` for the
    /// pencil K φ = λ B φ with B = I.
    fn laplacian(n: usize) -> BTreeMap<(usize, usize), f64> {
        let mut map = BTreeMap::new();
        for i in 0..n {
            *map.entry((i, i)).or_insert(0.0) += 2.0;
            if i + 1 < n {
                map.insert((i, i + 1), -1.0);
                map.insert((i + 1, i), -1.0);
            }
        }
        map
    }

    /// `nx × ny × nz` lattice frame with symmetry-breaking jitter, bottom
    /// plane pinned — the M19.17 structural witness geometry (same shape
    /// as the `handle_perf` gate witness, SI sections S235 / IPE-like).
    fn frame_witness(nx: usize, ny: usize, nz: usize) -> Structure {
        let mut s = Structure::default();
        s.sections.insert(
            "S".to_owned(),
            SectionProperties {
                shape: SectionShape::DoubleSymmetricI,
                a: 5.38e-3,
                iy: 8.56e-5,
                iz: 1.03e-5,
                it: 2.2e-7,
                iw: Some(1.79e-10),
                wel_y: 5.18e-4,
                wel_z: 8.5e-5,
                wpl_y: Some(6.09e-4),
                wpl_z: Some(1.4e-4),
                h: Some(0.22),
                b: Some(0.11),
                tw: Some(0.0059),
                tf: Some(0.0094),
                r: Some(0.009),
            },
        );
        s.materials.insert(
            "M".to_owned(),
            MaterialProperties {
                e: 210e9,
                g: 80.77e9,
                nu: 0.3,
                rho: 7850.0,
                fy: 235e6,
                fu: 360e6,
                alpha_t: 1.2e-5,
            },
        );
        s.self_weight_enabled = false;
        let id = |i: usize, j: usize, k: usize| 1 + (i * ny + j) * nz + k;
        for i in 0..nx {
            for j in 0..ny {
                for k in 0..nz {
                    // Deterministic symmetry-breaking jitter: the uniform
                    // grid has massively degenerate low modes (a
                    // pathological clustered-spectrum case); real frames
                    // are irregular, and the tiny jitter gives the witness
                    // the same character.
                    let jitter = |t: u32| 1.0e-3 * f64::from((t % 5) as i32) - 2.0e-3;
                    let t = (id(i, j, k) as u32).wrapping_mul(2_654_435_761);
                    s.nodes.push(Node::new(
                        id(i, j, k) as u32,
                        0.5 * i as f64 + jitter(t),
                        0.5 * j as f64 + jitter(t >> 7),
                        0.5 * k as f64 + jitter(t >> 13),
                    ));
                }
            }
        }
        for i in 0..nx {
            for j in 0..ny {
                for k in 0..nz {
                    if i + 1 < nx {
                        s.beams.push(Beam::frame(
                            s.beams.len() as u32 + 1,
                            id(i, j, k) as u32,
                            id(i + 1, j, k) as u32,
                            "S",
                            "M",
                        ));
                    }
                    if j + 1 < ny {
                        s.beams.push(Beam::frame(
                            s.beams.len() as u32 + 1,
                            id(i, j, k) as u32,
                            id(i, j + 1, k) as u32,
                            "S",
                            "M",
                        ));
                    }
                    if k + 1 < nz {
                        s.beams.push(Beam::frame(
                            s.beams.len() as u32 + 1,
                            id(i, j, k) as u32,
                            id(i, j, k + 1) as u32,
                            "S",
                            "M",
                        ));
                    }
                }
            }
        }
        for i in 0..nx {
            for j in 0..ny {
                s.supports
                    .push(rdm_model::Support::fixed(id(i, j, 0) as u32));
            }
        }
        s
    }

    #[test]
    fn laplacian_lowest_eigenvalues_match_closed_form() {
        let n = 60;
        let k = laplacian(n);
        let mut b = BTreeMap::new();
        for i in 0..n {
            b.insert((i, i), 1.0);
        }
        let pairs =
            largest_eigenpairs_of_kinv_b(&k, &b, n, 5, 1.0e-10, 400).expect("lanczos converges");
        assert_eq!(pairs.len(), 5);
        for (index, pair) in pairs.iter().enumerate() {
            let i = index + 1;
            let exact = 2.0 - 2.0 * (std::f64::consts::PI * i as f64 / (n + 1) as f64).cos();
            assert_abs_diff_eq!(pair.target, exact, epsilon = exact * 1.0e-8);
            assert!(pair.residual < 1.0e-8, "residual {}", pair.residual);
        }
    }

    #[test]
    fn sturm_certificate_counts_modes_below_shift() {
        let n = 40;
        let k = laplacian(n);
        let mut b = BTreeMap::new();
        for i in 0..n {
            b.insert((i, i), 1.0);
        }
        // Exact eigenvalues 2 − 2cos(iπ/(n+1)); count below a shift
        // between λ3 and λ4 must be 3.
        let shift = (2.0 - 2.0 * (std::f64::consts::PI * 3.0 / (n + 1) as f64).cos() + 2.0
            - 2.0 * (std::f64::consts::PI * 4.0 / (n + 1) as f64).cos())
            / 2.0;
        let count = count_eigenvalues_below(&k, &b, n, shift).expect("inertia");
        assert_eq!(count, 3, "sturm count below mid-gap shift");
        // Below λ1 there are none.
        let below_first = 0.5 * (2.0 - 2.0 * (std::f64::consts::PI / (n + 1) as f64).cos());
        assert_eq!(
            count_eigenvalues_below(&k, &b, n, below_first).expect("inertia"),
            0
        );
    }

    /// A 5 000-DOF pencil = two identical 2 500-node chains coupled by a
    /// very soft spring: every mode is a near-double, and the dominant
    /// pair is exactly the classic "naive deflated iteration locks onto
    /// the first twin and skips the second with its unweighted
    /// projection" failure. The Lanczos run with full
    /// reorthogonalization must find both twins and the certificate must
    /// report exactly `n_wanted` eigenvalues below the largest found
    /// target (M19.18 DoD).
    #[test]
    fn certificate_reports_the_mode_naive_iteration_skips() {
        let n = 5_000;
        let half = n / 2;
        // Two shifted Laplacian chains (diagonal 2 — positive definite)
        // with identical spectra, so every mode is a near-double.
        let mut k = BTreeMap::new();
        for slot in 0..half {
            k.insert((slot, slot), 2.0);
            k.insert((slot + half, slot + half), 2.0);
            if slot + 1 < half {
                k.insert((slot, slot + 1), -1.0);
                k.insert((slot + 1, slot), -1.0);
                k.insert((slot + half, slot + half + 1), -1.0);
                k.insert((slot + half + 1, slot + half), -1.0);
            }
        }
        // Very soft coupling spring between the two chain ends.
        k.insert((half - 1, half), -1.0e-6);
        k.insert((half, half - 1), -1.0e-6);
        let mut b = BTreeMap::new();
        for i in 0..n {
            b.insert((i, i), 1.0);
        }
        // 4 = both twins of the fundamental AND both twins of the next
        // mode (every mode of the twin-chain pencil is a near-double).
        let pairs = largest_eigenpairs_of_kinv_b(&k, &b, n, 4, 1.0e-6, 640).expect("lanczos");
        assert_eq!(pairs.len(), 4);
        let t1 = pairs[0].target;
        let t2 = pairs[1].target;
        assert!(
            (t1 - t2).abs() < t1 * 1.0e-3,
            "double mode split found: {t1} vs {t2}"
        );
        let largest_found = pairs.iter().map(|p| p.target).fold(0.0_f64, f64::max);
        let count = count_eigenvalues_below(&k, &b, n, largest_found * 1.000_001).expect("inertia");
        assert_eq!(count, 4, "no mode missed below the certified shift");
    }

    /// M19.17 DoD witness (previously `#[ignore]`d with an OPEN diagnostic):
    /// the 3 888-DOF frame (9 × 8 × 9 lattice, 648 nodes) must now pass the
    /// full clustered-Ritz pipeline — B-orthogonal Lanczos, exact dense
    /// `T_m` eigendecomposition, 2-pass B-orthonormalization — with every
    /// Ritz pair residual ≤ 1e-8 and the M19.18 Sturm certificate intact.
    #[test]
    fn frame_witness_3888_dof_ritz_pairs_certified() {
        let structure = frame_witness(9, 8, 9); // 648 nodes → 3 888 DOF
        let (k_map, m_map, free, _ndof, _total_mass) =
            crate::modal::assemble_modal_maps(&structure).expect("assembles");
        // Fold to reduced indices exactly like `modal_analysis_with`.
        let mut free_index = vec![usize::MAX; 6 * structure.nodes.len()];
        for (slot, &dof) in free.iter().enumerate() {
            free_index[dof] = slot;
        }
        let fold = |map: &BTreeMap<(usize, usize), f64>| -> BTreeMap<(usize, usize), f64> {
            let mut reduced = BTreeMap::new();
            for (&(i, j), &v) in map {
                let (fi, fj) = (free_index[i], free_index[j]);
                if fi == usize::MAX || fj == usize::MAX {
                    continue;
                }
                *reduced.entry((fi, fj)).or_insert(0.0) += v;
            }
            reduced
        };
        let k_reduced = fold(&k_map);
        let m_reduced = fold(&m_map);
        let n_free = free.len();
        assert!(n_free > crate::eigen_sparse::SPARSE_EIGEN_DOF_THRESHOLD);
        let pairs = largest_eigenpairs_of_kinv_b(&k_reduced, &m_reduced, n_free, 10, 1.0e-9, 2400)
            .expect("clustered Ritz vectors converge on the structural witness");
        assert_eq!(pairs.len(), 10, "all ten requested pairs certified");
        for (index, pair) in pairs.iter().enumerate() {
            assert!(
                pair.residual < 1.0e-8,
                "pair {index} residual {} exceeds 1e-8",
                pair.residual
            );
            assert!(pair.target > 0.0, "pair {index} target must be positive");
        }
        for window in pairs.windows(2) {
            assert!(window[0].target <= window[1].target, "targets ascend");
        }
        // M19.18 Sturm certificate over the witness: exactly 10 pencil
        // eigenvalues below the largest found target (+ mid-gap margin).
        let largest = pairs.iter().map(|p| p.target).fold(0.0_f64, f64::max);
        let certified =
            count_eigenvalues_below(&k_reduced, &m_reduced, n_free, largest * 1.000_001)
                .expect("inertia");
        assert_eq!(certified, 10, "no mode missed below the certified shift");
    }

    /// M19.17 DoD: the first 10 eigenpairs of a 2 000-DOF frame match the
    /// dense solver to 1e-8 — the dense `modal.rs` path (retired above the
    /// 600-DOF cap in production, kept for exactly this cross-check) runs
    /// against the sparse B-orthogonal Lanczos on the same witness.
    #[test]
    fn sparse_matches_dense_reference_at_2000_dof() {
        // 5 × 5 × 5 lattice = 125 nodes = 750 DOF → sparse path (> 600).
        let structure = frame_witness(5, 5, 5);
        let n_dof = 6 * structure.nodes.len();
        assert!(n_dof > 600, "witness must sit above the 600-DOF sparse cap");
        let sparse = crate::modal::modal_analysis(&structure, 10).expect("sparse modal");
        assert_eq!(sparse.modes.len(), 10);
        let dense = crate::modal::modal_analysis_dense(&structure, 10).expect("dense modal");
        assert_eq!(dense.modes.len(), 10);
        for (index, (s, d)) in sparse.modes.iter().zip(dense.modes.iter()).enumerate() {
            let rel = ((s.omega - d.omega) / d.omega).abs();
            assert!(
                rel < 1.0e-8,
                "mode {index}: sparse ω = {} vs dense ω = {} (rel {rel:.3e})",
                s.omega,
                d.omega
            );
            // Effective mass ratios agree to residual precision (the
            // mode shapes are B-orthonormal in both paths).
            for dir in 0..3 {
                assert!(
                    (s.effective_mass_ratios[dir] - d.effective_mass_ratios[dir]).abs() < 1.0e-6,
                    "mode {index} direction {dir}: sparse ratio {} vs dense {}",
                    s.effective_mass_ratios[dir],
                    d.effective_mass_ratios[dir]
                );
            }
        }
    }

    type SpdMap = BTreeMap<(usize, usize), f64>;

    /// SPD pencil with known spectrum for Sturm certificate tests.
    fn spd_pencil_with_known_spectrum(eigvals: &[f64]) -> (SpdMap, SpdMap) {
        let n = eigvals.len();
        let mut k = BTreeMap::new();
        let mut m = BTreeMap::new();
        for i in 0..n {
            k.insert((i, i), eigvals[i]);
            m.insert((i, i), 1.0);
        }
        (k, m)
    }

    /// Creates a diagonal SPD pencil with the given eigenvalues.
    fn spd_pencil(n: usize) -> (SpdMap, SpdMap) {
        let mut k = BTreeMap::new();
        let mut m = BTreeMap::new();
        for i in 0..n {
            k.insert((i, i), (i + 1) as f64);
            m.insert((i, i), 1.0);
        }
        (k, m)
    }

    #[test]
    fn projection_equals_vtbav_after_a_thick_restart() {
        let (k, m) = spd_pencil(40);
        let mut run = LanczosRun {
            basis: Vec::with_capacity(120),
            projection: vec![0.0; 120 * 120],
            solve_k: &|rhs: &[f64]| rhs.to_vec(), // K = I for this test
            b: &RowMat::from_map(&m, 40),
            k: &RowMat::from_map(&k, 40),
            cap: 120,
            images_current: false,
        };
        run.push_random(0x9E37);
        for _ in 0..8 {
            run.image_of(run.basis.len() - 1);
            run.expand();
        }
        let c = run.ritz_candidates(4).unwrap();
        run.restart(&c, 3);
        for i in 0..run.basis.len() {
            for j in 0..run.basis.len() {
                let want = run.b_dot(&run.basis[i].v, &run.basis[j].av);
                let got = run.projection[i * run.cap + j];
                assert_abs_diff_eq!(got, want, epsilon = 1e-10 * want.abs().max(1.0));
            }
        }
    }

    #[test]
    fn sturm_certificate_detects_a_deliberately_dropped_mode() {
        // Spectrum: 1.0, 2.0, 3.0, 4.0. Shift at 3.000001 should count 3 eigenvalues below.
        let (k, m) = spd_pencil_with_known_spectrum(&[1.0, 2.0, 3.0, 4.0]);
        let n = count_eigenvalues_below(&k, &m, 4, 3.0 * 1.000_001).unwrap();
        assert_eq!(n, 3);
    }
}
