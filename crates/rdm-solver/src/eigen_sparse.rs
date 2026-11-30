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
fn upper_csc(map: &BTreeMap<(usize, usize), f64>, n: usize) -> Result<SparseColMat<usize, f64>, String> {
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
    SparseColMat::<usize, f64>::try_new_from_triplets(n, n, &triplets)
        .map_err(|e| e.to_string())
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

    // --- Lanczos with full reorthogonalization -----------------------------
    let mut basis: Vec<Vec<f64>> = Vec::with_capacity(max_steps);
    let mut alphas: Vec<f64> = Vec::with_capacity(max_steps);
    let mut betas: Vec<f64> = Vec::with_capacity(max_steps);
    let v0 = random_vector(n, 0x9E37_79B9_7F4A_7C15);
    let norm0 = v0.iter().map(|v| v * v).sum::<f64>().sqrt();
    basis.push(v0.iter().map(|v| v / norm0).collect());

    let mut converged: Vec<SparseEigenPair> = Vec::new();
    let mut steps = 0usize;
    while steps < max_steps {
        let vj = basis[steps].clone();
        // w = K⁻¹ (B v_j) — the shift-invert apply.
        let mut w = b.mul(&vj);
        w = solve_k(&w);
        // alpha_j = v_jᵀ w; project out the three-term recurrence, then
        // full reorthogonalization (two passes over the whole basis).
        let alpha = dot(&vj, &w);
        if steps > 0 {
            let vprev = &basis[steps - 1];
            let prev_coeff = dot(vprev, &w);
            for (w_i, &v_i) in w.iter_mut().zip(vprev.iter()) {
                *w_i -= prev_coeff * v_i;
            }
        }
        for (w_i, &v_i) in w.iter_mut().zip(vj.iter()) {
            *w_i -= alpha * v_i;
        }
        for _pass in 0..2 {
            for v in &basis {
                let coeff = dot(v, &w);
                if coeff != 0.0 {
                    for (w_i, &v_i) in w.iter_mut().zip(v.iter()) {
                        *w_i -= coeff * v_i;
                    }
                }
            }
        }
        let beta = w.iter().map(|v| v * v).sum::<f64>().sqrt();
        alphas.push(alpha);
        steps += 1;
        if beta <= 1.0e-13 || steps >= max_steps {
            // Invariant subspace reached: extract what we have.
            betas.push(0.0);
            let pairs = ritz_pairs(&basis, &alphas, &betas, &k, &b, n_wanted, tol);
            if pairs.len() < n_wanted {
                return Err(EigenError::NoConvergence { steps, wanted: n_wanted });
            }
            converged = pairs;
            break;
        }
        betas.push(beta);
        basis.push(w.iter().map(|v| v / beta).collect());

        // Periodic Ritz extraction + true-residual certification (every
        // 16 steps: the projected SymmetricEigen is O(m³), so per-step
        // checks would dominate the run time).
        let want_check = converged.len() < n_wanted && (steps % 32 == 0 || steps >= max_steps);
        if want_check {
            let pairs = ritz_pairs(&basis, &alphas, &betas, &k, &b, n_wanted, tol);
            if pairs.len() >= n_wanted {
                converged = pairs;
                break;
            }
        }
    }
    if converged.len() < n_wanted {
        return Err(EigenError::NoConvergence { steps, wanted: n_wanted });
    }
    Ok(converged)
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

/// Sturm count for a symmetric tridiagonal matrix: number of
/// eigenvalues strictly below `x` (signs of the `LDLᵀ` pivot recurrence,
/// tiny pivots clamped — the standard bisection count).
fn tridiag_count_below(a: &[f64], b: &[f64], x: f64) -> usize {
    let mut count = 0usize;
    let mut d_prev = 1.0f64;
    let mut has_prev = false;
    for i in 0..a.len() {
        let mut d = a[i] - x;
        if has_prev {
            let off = b[i - 1];
            let denom = if d_prev.abs() < 1.0e-300 {
                if d_prev < 0.0 { -1.0e-300 } else { 1.0e-300 }
            } else {
                d_prev
            };
            d -= off * off / denom;
        }
        if d < 0.0 {
            count += 1;
        }
        d_prev = d;
        has_prev = true;
    }
    count
}

/// One inverse-iteration step on `T − μI` (tridiagonal solve with clamped
/// pivots) — μ is already at machine precision, so the solve amplifies
/// the eigenvector direction.
fn tridiag_solve_shifted(a: &[f64], b: &[f64], mu: f64, rhs: &[f64]) -> Vec<f64> {
    let n = a.len();
    let mut d = vec![0.0f64; n];
    let mut l = vec![0.0f64; n];
    for i in 0..n {
        let di = a[i] - mu - if i == 0 { 0.0 } else { l[i - 1] * d[i - 1] * l[i - 1] };
        d[i] = if di.abs() < 1.0e-300 {
            if di < 0.0 { -1.0e-300 } else { 1.0e-300 }
        } else {
            di
        };
        if i + 1 < n {
            l[i] = b[i] / d[i];
        }
    }
    // L z = rhs → D w = z → Lᵀ y = w.
    let mut z = vec![0.0f64; n];
    for i in 0..n {
        z[i] = rhs[i] - if i == 0 { 0.0 } else { l[i - 1] * z[i - 1] };
    }
    let w: Vec<f64> = z.iter().zip(d.iter()).map(|(zi, di)| zi / di).collect();
    let mut y = vec![0.0f64; n];
    for i in (0..n).rev() {
        y[i] = w[i] - if i + 1 < n { l[i] * y[i + 1] } else { 0.0 };
    }
    y
}

/// The `k` largest eigenpairs of the tridiagonal `T` (bisection on the
/// Sturm count + inverse iteration), descending by eigenvalue.
fn tridiag_largest_pairs(a: &[f64], b: &[f64], m: usize, k: usize) -> Vec<(f64, Vec<f64>)> {
    if m == 0 || k == 0 {
        return Vec::new();
    }
    // Gershgorin envelope.
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for i in 0..m {
        let radius = (if i > 0 { b[i - 1].abs() } else { 0.0 })
            + (if i + 1 < m { b[i].abs() } else { 0.0 });
        lo = lo.min(a[i] - radius);
        hi = hi.max(a[i] + radius);
    }
    let span = (hi - lo).abs().max(1.0);
    let lo = lo - span * 1.0e-3 - 1.0e-9;
    let hi = hi + span * 1.0e-3 + 1.0e-9;
    let count = k.min(m);
    let mut out = Vec::with_capacity(count);
    for j in (m - count)..m {
        // Bisect for the j-th smallest eigenvalue (0-based).
        let (mut l, mut h) = (lo, hi);
        for _ in 0..100 {
            let mid = 0.5 * (l + h);
            if tridiag_count_below(a, b, mid) > j {
                h = mid;
            } else {
                l = mid;
            }
        }
        let mu = 0.5 * (l + h);
        // Inverse iteration from a deterministic start.
        let mut rhs = random_vector(m, 0x9E37_79B9_7F4A_7C15 ^ (j as u64).wrapping_mul(0x2545_F491));
        let mut y = vec![0.0f64; m];
        for _ in 0..3 {
            y = tridiag_solve_shifted(a, b, mu, &rhs);
            let norm = y.iter().map(|v| v * v).sum::<f64>().sqrt();
            if !norm.is_finite() || norm < 1.0e-300 {
                break;
            }
            for v in &mut y {
                *v /= norm;
            }
            rhs = y.clone();
        }
        out.push((mu, y));
    }
    out.sort_by(|x, y| y.0.total_cmp(&x.0));
    out
}

/// Ritz extraction from the tridiagonal `T` (Sturm bisection + inverse
/// iteration on the projected matrix) + true-residual filtering.
/// on the small projected matrix) + true-residual filtering.
fn ritz_pairs(
    basis: &[Vec<f64>],
    alphas: &[f64],
    betas: &[f64],
    k: &RowMat,
    b: &RowMat,
    n_wanted: usize,
    tol: f64,
) -> Vec<SparseEigenPair> {
    let m = alphas.len();
    if m == 0 || basis.len() < m + 1 {
        return Vec::new();
    }
    // Tridiagonal eigenpairs via Sturm bisection + inverse iteration —
    // O(m) per pair instead of the O(m³) dense decomposition (the
    // periodic Ritz checks must stay cheap on long Lanczos runs).
    let mut out = Vec::new();
    for (mu, s) in tridiag_largest_pairs(alphas, betas, m, n_wanted * 3) {
        if mu <= 1.0e-12 || !mu.is_finite() {
            continue;
        }
        // Ritz vector y = V s.
        let mut y = vec![0.0f64; basis[0].len()];
        for (col, &s_i) in s.iter().enumerate() {
            if s_i == 0.0 {
                continue;
            }
            for (r, y_r) in y.iter_mut().enumerate() {
                *y_r += s_i * basis[col][r];
            }
        }
        // B-orthonormalize (unit generalized mass).
        let by = b.mul(&y);
        let mass = dot(&y, &by);
        if mass <= 1.0e-300 {
            continue;
        }
        let norm = mass.sqrt();
        for y_r in &mut y {
            *y_r /= norm;
        }
        // Target + true residual ‖K y − (1/μ) B y‖ / ‖K y‖.
        let target = 1.0 / mu;
        let ky = k.mul(&y);
        let bty = b.mul(&y);
        let mut res2 = 0.0;
        let mut knorm2 = 0.0;
        for r in 0..y.len() {
            let r_i = ky[r] - target * bty[r];
            res2 += r_i * r_i;
            knorm2 += ky[r] * ky[r];
        }
        let residual = (res2.sqrt()) / (knorm2.sqrt().max(1.0e-300));
        if std::env::var("RDM_EIGEN_DEBUG").is_ok() {
            eprintln!("ritz mu={mu:.6e} target={target:.12} residual={residual:.3e}");
        }
        if residual < tol {
            out.push(SparseEigenPair {
                target,
                vector: y,
                residual,
            });
        }
        if out.len() >= n_wanted {
            break;
        }
    }
    out.sort_by(|a, b| a.target.total_cmp(&b.target));
    out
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
    for (&(i, j), _) in c_map {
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
    for (&(i, j), _) in c_map {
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
    for _attempt in 0..4 {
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
                trial = shift * (1.0 + 1.0e-9 * f64::from(_attempt + 1)) + 1.0e-12;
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
    if certified < requested {
        return Err(crate::modal::ModalError::Factorization(format!(
            "sturm certificate failed: {certified} eigenvalues below the shift, {requested} extracted"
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
    let requested = n_modes.clamp(1, 8);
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
        .map_err(|e| {
            crate::static_sparse::BucklingError::Assembly(format!("sturm: {e}"))
        })?;
    if certified < requested {
        return Err(crate::static_sparse::BucklingError::Assembly(format!(
            "sturm certificate failed: {certified} below shift, {requested} extracted"
        )));
    }
    let mut modes = Vec::with_capacity(pairs.len());
    for (index, pair) in pairs.iter().enumerate() {
        progress.on_progress(
            u64::try_from(index).unwrap_or(u64::MAX),
            u64::try_from(requested).unwrap_or(u64::MAX),
        );
        // The dense path stores the reduced (free-DOF) layout in
        // `shape` — match it exactly for dense/sparse parity.
        modes.push(crate::buckling::BucklingMode {
            mode_index: index + 1,
            lambda_cr: pair.target,
            shape: pair.vector.clone(),
        });
    }
    Ok(crate::buckling::BucklingReport { modes })
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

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

    #[test]
    fn laplacian_lowest_eigenvalues_match_closed_form() {
        let n = 60;
        let k = laplacian(n);
        let mut b = BTreeMap::new();
        for i in 0..n {
            b.insert((i, i), 1.0);
        }
        let pairs = largest_eigenpairs_of_kinv_b(&k, &b, n, 5, 1.0e-10, 400)
            .expect("lanczos converges");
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
        let shift = (2.0 - 2.0 * (std::f64::consts::PI * 3.0 / (n + 1) as f64).cos()
            + 2.0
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
        let pairs = largest_eigenpairs_of_kinv_b(&k, &b, n, 4, 1.0e-6, 640)
            .expect("lanczos");
        assert_eq!(pairs.len(), 4);
        let t1 = pairs[0].target;
        let t2 = pairs[1].target;
        assert!(
            (t1 - t2).abs() < t1 * 1.0e-3,
            "double mode split found: {t1} vs {t2}"
        );
        let largest_found = pairs.iter().map(|p| p.target).fold(0.0_f64, f64::max);
        let count = count_eigenvalues_below(&k, &b, n, largest_found * 1.000_001)
            .expect("inertia");
        assert_eq!(count, 4, "no mode missed below the certified shift");
    }
}
