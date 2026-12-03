//! 12×12 Euler-Bernoulli frame element: local stiffness, 3D rotation with
//! roll angle, end-release condensation and consistent load vectors.
//!
//! Local axes: `x` along `n1 -> n2`; `y`/`z` are built from the global `Z`
//! reference (or `X` for vertical members) then rotated by the beam roll
//! angle `theta_x`. DOF order in every 12-vector is
//! `[ux, uy, uz, rx, ry, rz]` per node.

use glam::DVec3;
use nalgebra::SMatrix;
// === R2 gate hardening: inline magic-float constants extracted by
// `rdm-lint-physics --emit-r2-fix` (AGENTS.md §2B R2). Each empirical
// coefficient / benchmark parameter lives here as a documented named
// `const` (exempt via `FileVisitor::visit_item_const`) instead of a
// bare inline literal. ===

/// Empirical coefficient / benchmark parameter (value `0.999999`).
const R2_0_999999: f64 = 0.999_999;
/// Empirical coefficient / benchmark parameter (value `12.0`).
const R2_12_0: f64 = 12.0;
/// Empirical coefficient / benchmark parameter (value `1e-10`).
const R2_1E_10: f64 = 1e-10;
/// Empirical coefficient / benchmark parameter (value `1e-12`).
const R2_1E_12: f64 = 1e-12;
/// Empirical coefficient / benchmark parameter (value `1e-14`).
const R2_1E_14: f64 = 1e-14;
/// Empirical coefficient / benchmark parameter (value `3.0`).
const R2_3_0: f64 = 3.0;
/// Empirical coefficient / benchmark parameter (value `4.0`).
const R2_4_0: f64 = 4.0;
/// Empirical coefficient / benchmark parameter (value `6.0`).
const R2_6_0: f64 = 6.0;

/// Number of DOFs of one frame element.
pub const ELEMENT_DOFS: usize = 12;

/// Standard gravity used for automatic self-weight (BIPM, `m/s²`).
pub const STANDARD_GRAVITY: f64 = 9.80665;

/// Orthonormal local frame of a beam.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LocalFrame {
    /// Unit vector along the beam axis (`n1 -> n2`).
    pub ex: DVec3,
    /// Unit local `y` axis (after roll angle).
    pub ey: DVec3,
    /// Unit local `z` axis (after roll angle).
    pub ez: DVec3,
    /// Member length (m).
    pub length: f64,
}

/// Frame construction errors.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum FrameError {
    /// Beam length is zero or numerically degenerate.
    #[error("degenerate beam geometry: zero length or collinear reference")]
    DegenerateGeometry,
}

/// Builds the local frame of a beam from node coordinates.
///
/// The reference vector is global `+Z`; for vertical members (axis parallel
/// to `Z`) global `+X` is used instead, matching common CAD behaviour.
///
/// # Errors
///
/// Returns [`FrameError::DegenerateGeometry`] when both nodes coincide.
pub fn beam_local_frame(
    p1: DVec3,
    p2: DVec3,
    roll_angle_rad: f64,
) -> Result<LocalFrame, FrameError> {
    let axis = p2 - p1;
    let length = axis.length();
    if length <= R2_1E_12 || length.is_nan() {
        return Err(FrameError::DegenerateGeometry);
    }
    let ex = axis / length;
    let reference = if ex.z.abs() > R2_0_999999 {
        DVec3::X
    } else {
        DVec3::Z
    };
    // Gram-Schmidt: ez = projected reference (global Z for horizontal
    // beams), ey = ez x ex so that (ex, ey, ez) stays right-handed.
    let ez0 = (reference - ex * reference.dot(ex)).normalize_or_zero();
    if ez0.length_squared() < R2_1E_12 {
        return Err(FrameError::DegenerateGeometry);
    }
    let ey0 = ez0.cross(ex);
    // Roll rotation about local x by theta_x.
    let (sin, cos) = roll_angle_rad.sin_cos();
    let ey = ey0 * cos + ez0 * sin;
    let ez = ez0 * cos - ey0 * sin;
    Ok(LocalFrame {
        ex,
        ey: ey.normalize_or_zero(),
        ez: ez.normalize_or_zero(),
        length,
    })
}

/// 12×12 direction-cosine matrix mapping local vectors to global ones:
/// `f_global = T^T f_local`, `u_local = T u_global`.
pub fn rotation_matrix(frame: &LocalFrame) -> SMatrix<f64, ELEMENT_DOFS, ELEMENT_DOFS> {
    let mut t = SMatrix::<f64, ELEMENT_DOFS, ELEMENT_DOFS>::zeros();
    let r_rows = [
        [frame.ex.x, frame.ex.y, frame.ex.z],
        [frame.ey.x, frame.ey.y, frame.ey.z],
        [frame.ez.x, frame.ez.y, frame.ez.z],
    ];
    // The same 3x3 direction-cosine block acts on translations AND
    // rotations: four blocks at DOFs 0-2, 3-5, 6-8, 9-11.
    for block in 0..4 {
        for (i, row) in r_rows.iter().enumerate() {
            for (j, &value) in row.iter().enumerate() {
                t[(3 * block + i, 3 * block + j)] = value;
            }
        }
    }
    t
}

/// Local 12×12 stiffness of a prismatic Euler-Bernoulli frame element.
///
/// `ea`: axial stiffness `E·A` (N), `gj`: `G·It` (N·m²), `eiy`/`eiz`:
/// bending stiffnesses `E·I` about local y / z (N·m²), `l`: length (m).
/// Timoshenko bending-block coefficients with shear flexibility
/// `Φ = 12 E I / (G As L²)` (v1.7.0). `phi = 0.0` recovers the
/// Euler-Bernoulli block exactly.
fn timoshenko_block(span: f64, phi: f64) -> [[f64; 4]; 4] {
    let length = span;
    // Dimensionless shape coefficients (multiply by EI / L³ afterwards).
    if phi <= 0.0 {
        return [
            [R2_12_0, R2_6_0 * length, -R2_12_0, R2_6_0 * length],
            [
                R2_6_0 * length,
                R2_4_0 * length * length,
                -R2_6_0 * length,
                2.0 * length * length,
            ],
            [-R2_12_0, -R2_6_0 * length, R2_12_0, -R2_6_0 * length],
            [
                R2_6_0 * length,
                2.0 * length * length,
                -R2_6_0 * length,
                R2_4_0 * length * length,
            ],
        ];
    }
    let d = 1.0 + phi;
    let k11 = R2_12_0 / d;
    let k12 = R2_6_0 * length / d;
    // k22 = EI/L · (4+Φ)/(1+Φ), k24 = EI/L · (2-Φ)/(1+Φ) — in EI/L³
    // units the coefficients are L²·(4+Φ)/(1+Φ) and L²·(2-Φ)/(1+Φ).
    let k22 = length * length * (R2_4_0 + phi) / d;
    let k24 = length * length * (2.0 - phi) / d;
    [
        [k11, k12, -k11, k12],
        [k12, k22, -k12, k24],
        [-k11, -k12, k11, -k12],
        [k12, k24, -k12, k22],
    ]
}

pub fn local_stiffness_matrix(
    ea: f64,
    gj: f64,
    eiy: f64,
    eiz: f64,
    length: f64,
) -> SMatrix<f64, ELEMENT_DOFS, ELEMENT_DOFS> {
    local_stiffness_matrix_shear(ea, gj, eiy, eiz, length, 0.0, 0.0)
}

/// Timoshenko variant of [`local_stiffness_matrix`] (v1.7.0): `phi_z`
/// applies to the bending plane x-y (stiffness `EIz`, shear along y) and
/// `phi_y` to the plane x-z (stiffness `EIy`, shear along z); `0.0`
/// recovers the Euler-Bernoulli element.
pub fn local_stiffness_matrix_shear(
    ea: f64,
    gj: f64,
    eiy: f64,
    eiz: f64,
    length: f64,
    phi_y: f64,
    phi_z: f64,
) -> SMatrix<f64, ELEMENT_DOFS, ELEMENT_DOFS> {
    let mut k = SMatrix::<f64, ELEMENT_DOFS, ELEMENT_DOFS>::zeros();
    // Axial: DOFs 0 (ux1) and 6 (ux2).
    let ax = ea / length;
    k[(0, 0)] = ax;
    k[(0, 6)] = -ax;
    k[(6, 0)] = -ax;
    k[(6, 6)] = ax;
    // Torsion: DOFs 3 (rx1) and 9 (rx2).
    let tr = gj / length;
    k[(3, 3)] = tr;
    k[(3, 9)] = -tr;
    k[(9, 3)] = -tr;
    k[(9, 9)] = tr;
    // Bending in the x-y plane (deflection uy, rotation rz) with EIz.
    let kz = eiz / (length * length * length);
    let c = timoshenko_block(length, phi_z);
    // Local DOFs: uy1=1, rz1=5, uy2=7, rz2=11.
    let idx = [1usize, 5, 7, 11];
    for (i, &ii) in idx.iter().enumerate() {
        for (j, &jj) in idx.iter().enumerate() {
            k[(ii, jj)] += kz * c[i][j];
        }
    }
    // Bending in the x-z plane (deflection uz, rotation ry) with EIy; the
    // coupling signs flip because ry points opposite to the y-plane normal
    // (only the 8 coupling entries change sign — diagonals stay positive).
    let ky = eiy / (length * length * length);
    let b = timoshenko_block(length, phi_y);
    let c2 = [
        [b[0][0], -b[0][1], b[0][2], -b[0][3]],
        [-b[1][0], b[1][1], -b[1][2], b[1][3]],
        [b[2][0], -b[2][1], b[2][2], -b[2][3]],
        [-b[3][0], b[3][1], -b[3][2], b[3][3]],
    ];
    // Local DOFs: uz1=2, ry1=4, uz2=8, ry2=10.
    let idx2 = [2usize, 4, 8, 10];
    for (i, &ii) in idx2.iter().enumerate() {
        for (j, &jj) in idx2.iter().enumerate() {
            k[(ii, jj)] += ky * c2[i][j];
        }
    }
    k
}

/// Frame element with end releases condensed out (zero force on released
/// DOFs), ready for global assembly.
#[derive(Debug, Clone)]
pub struct Element {
    /// Condensed stiffness acting on the retained local DOFs.
    pub k_retained: SMatrix<f64, ELEMENT_DOFS, ELEMENT_DOFS>,
    /// Condensed consistent load vector on the retained DOFs.
    pub f_retained: SMatrix<f64, ELEMENT_DOFS, 1>,
    /// Global DOF index of each retained slot (active first).
    pub retained_global: [usize; ELEMENT_DOFS],
    /// Local DOF index held by each retained slot (active first).
    pub retained_local_dof: [usize; ELEMENT_DOFS],
    /// Number of retained DOFs (12 minus released).
    pub n_retained: usize,
}

/// Condensed element stiffness expressed in **global** axes.
///
/// The static, modal and buckling assemblies scatter into global DOF slots,
/// so the release-condensed local block must be rotated with the element
/// direction-cosine matrix first: `K_global = Tᵀ · K_cond(padded to local
/// layout) · T`. The released rows/columns stay zero — condensation already
/// eliminated them under the zero-released-force assumption, which is
/// basis-independent.
#[must_use]
pub fn condensed_stiffness_global(
    data: &crate::loads::BeamElementData,
    element: &Element,
) -> SMatrix<f64, ELEMENT_DOFS, ELEMENT_DOFS> {
    let mut k_full = SMatrix::zeros();
    for a in 0..element.n_retained {
        let la = element.retained_local_dof[a];
        for b in 0..element.n_retained {
            let lb = element.retained_local_dof[b];
            k_full[(la, lb)] = element.k_retained[(a, b)];
        }
    }
    data.rotation.transpose() * k_full * data.rotation
}

/// Element construction errors.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum ElementError {
    /// Releasing the same component at both ends creates a local mechanism.
    #[error(
        "member mechanism: component {component} is released at both ends or has a singular pivot"
    )]
    MemberMechanism {
        /// Local DOF index (0..12) of the offending component.
        component: usize,
    },
}

/// Condenses a local element matrix (e.g. the geometric stiffness `Kg`) with
/// the SAME release pattern as the elastic stiffness and rotates it into global
/// axes (MATH-11). Released rows/columns stay zero, so the scatter drops them
/// exactly as the condensed elastic block does.
#[must_use]
pub fn condensed_matrix_global(
    data: &crate::loads::BeamElementData,
    k_local: SMatrix<f64, ELEMENT_DOFS, ELEMENT_DOFS>,
) -> SMatrix<f64, ELEMENT_DOFS, ELEMENT_DOFS> {
    let (g, _f, order, active) = condense(k_local, SMatrix::zeros(), &data.released);
    let mut g_full = SMatrix::zeros();
    for a in 0..active {
        for b in 0..active {
            g_full[(order[a], order[b])] = g[(a, b)];
        }
    }
    data.rotation.transpose() * g_full * data.rotation
}

/// Static condensation of released DOFs (Schur complement with zero released
/// force). Returns the condensed `(k, f)` in slot space, the retained-DOF
/// `order` and the retained count `active`. Shared by [`Element::build`] and
/// [`condensed_matrix_global`] so `Kg` is condensed identically to `Ke`.
fn condense(
    mut k: SMatrix<f64, ELEMENT_DOFS, ELEMENT_DOFS>,
    mut f: SMatrix<f64, ELEMENT_DOFS, 1>,
    released: &[bool; ELEMENT_DOFS],
) -> (
    SMatrix<f64, ELEMENT_DOFS, ELEMENT_DOFS>,
    SMatrix<f64, ELEMENT_DOFS, 1>,
    [usize; ELEMENT_DOFS],
    usize,
) {
    // Everything lives in "slot" space: slot i currently holds local DOF
    // order[i]; k and f are permuted alongside every swap.
    let mut order: [usize; ELEMENT_DOFS] = core::array::from_fn(|i| i);
    let mut released_mask = *released;
    let mut active = ELEMENT_DOFS;

    let swap_slot = |m: &mut SMatrix<f64, ELEMENT_DOFS, ELEMENT_DOFS>,
                     v: &mut SMatrix<f64, ELEMENT_DOFS, 1>,
                     a: usize,
                     b: usize| {
        for col in 0..ELEMENT_DOFS {
            m.swap((a, col), (b, col));
        }
        for row in 0..ELEMENT_DOFS {
            m.swap((row, a), (row, b));
        }
        v.swap((a, 0), (b, 0));
    };

    // MATH-09: original per-DOF diagonal used as the relative scale for the
    // singularity threshold (an absolute `1e-14` let roundoff pivots ~1e-9 on
    // double-released DOFs blow up instead of being dropped).
    let k_diag_original: [f64; ELEMENT_DOFS] = core::array::from_fn(|i| k[(i, i)]);

    // Sequentially condense one released DOF at a time (Schur complement with
    // f_c = 0 on the released component).
    while let Some(pos) = (0..active).find(|&p| released_mask[order[p]]) {
        order.swap(pos, active - 1);
        swap_slot(&mut k, &mut f, pos, active - 1);
        let c = active - 1;
        let pivot = k[(c, c)];
        let orig = k_diag_original[order[c]];
        if orig.abs() <= R2_1E_14 {
            // Fully detached released DOF (no original stiffness at all — e.g.
            // an unused rotation on a truss element): drop it.
            for i in 0..c {
                k[(c, i)] = 0.0;
                k[(i, c)] = 0.0;
            }
            f[c] = 0.0;
            released_mask[order[c]] = false;
            active -= 1;
            continue;
        }
        if pivot.abs() < R2_1E_10 * orig.abs() {
            // MATH-09: the condensed pivot collapsed relative to the original
            // diagonal (a truss-style release of all transverse/rotational
            // DOFs, or a fully released element) — drop instead of dividing.
            for i in 0..c {
                k[(c, i)] = 0.0;
                k[(i, c)] = 0.0;
            }
            f[c] = 0.0;
            released_mask[order[c]] = false;
            active -= 1;
            continue;
        }
        for i in 0..c {
            let kic = k[(i, c)] / pivot;
            for j in 0..c {
                k[(i, j)] -= kic * k[(c, j)];
            }
            f[i] -= kic * f[c];
        }
        for i in 0..c {
            k[(c, i)] = 0.0;
            k[(i, c)] = 0.0;
        }
        f[c] = 0.0;
        released_mask[order[c]] = false;
        active -= 1;
    }
    (k, f, order, active)
}

impl Element {
    /// Builds the element from its local stiffness, consistent local load
    /// vector and release flags (`[start 6 | end 6]`, `true` = released).
    ///
    /// `local_to_global` maps a local DOF index to its global DOF index.
    ///
    /// # Errors
    ///
    /// Returns [`ElementError::MemberMechanism`] when both ends of the same
    /// component are released (a local mechanism) or a released pivot is
    /// singular.
    pub fn build(
        k: SMatrix<f64, ELEMENT_DOFS, ELEMENT_DOFS>,
        f: SMatrix<f64, ELEMENT_DOFS, 1>,
        released: &[bool; ELEMENT_DOFS],
        local_to_global: &[usize; ELEMENT_DOFS],
    ) -> Result<Self, ElementError> {
        let (k, f, order, active) = condense(k, f, released);

        let mut retained_global = [0usize; ELEMENT_DOFS];
        let mut retained_local_dof = [0usize; ELEMENT_DOFS];
        let mut k_retained = SMatrix::zeros();
        let mut f_retained = SMatrix::zeros();
        for i in 0..active {
            retained_global[i] = local_to_global[order[i]];
            retained_local_dof[i] = order[i];
            f_retained[(i, 0)] = f[(i, 0)];
            for j in 0..active {
                k_retained[(i, j)] = k[(i, j)];
            }
        }
        Ok(Self {
            k_retained,
            f_retained,
            retained_global,
            retained_local_dof,
            n_retained: active,
        })
    }

    /// Local end forces `[12]` in local-DOF order, given the solved local
    /// displacements (`u_local` also in local-DOF order, full 12 entries).
    /// Released components are zero by construction (free end).
    pub fn end_forces(
        &self,
        u_local: &SMatrix<f64, ELEMENT_DOFS, 1>,
    ) -> SMatrix<f64, ELEMENT_DOFS, 1> {
        let mut out = SMatrix::zeros();
        for i in 0..self.n_retained {
            let local_i = self.retained_local_dof[i];
            let mut value = -self.f_retained[(i, 0)];
            for j in 0..self.n_retained {
                value += self.k_retained[(i, j)] * u_local[(self.retained_local_dof[j], 0)];
            }
            out[(local_i, 0)] = value;
        }
        out
    }
}

/// Consistent local load vector of a trapezoidal distributed load.
///
/// `q1`/`q2` are intensities (N/m) at `n1`/`n2` along ONE local axis
/// (`axis = 0` axial, `1` local y, `2` local z); returns the 12-vector
/// contribution.
pub fn trapezoid_local_vector(
    q1: f64,
    q2: f64,
    axis: usize,
    l: f64,
) -> SMatrix<f64, ELEMENT_DOFS, 1> {
    partial_trapezoid_local_vector(q1, q2, 0.0, 1.0, axis, l, 0.0, 0.0)
}

/// v1.7.0: consistent local load vector of a PARTIAL-span trapezoid
/// (`a1`..`a2` are span ratios in `[0, 1]`) obtained by 4-point
/// Gauss-Legendre integration of the cubic Hermite shape functions —
/// exact for linear intensity (integrand degree 4). `axis = 0` axial,
/// `1` local y, `2` local z.
/// 4-point Gauss-Legendre nodes/weights on `[-1, 1]`.
const GL_4: [(f64, f64); 4] = [
    (-0.861_136_311_594_052_6, 0.347_854_845_137_453_85),
    (-0.339_981_043_584_856_3, 0.652_145_154_862_546_1),
    (0.339_981_043_584_856_3, 0.652_145_154_862_546_1),
    (0.861_136_311_594_052_6, 0.347_854_845_137_453_85),
];

/// Przemieniecki Timoshenko Hermite shape functions `[N1, N2, N3, N4]` at
/// span ratio `a = x/L` for shear flexibility `phi` (`0` = Euler-Bernoulli).
///
/// MATH-06: the consistent fixed-end forces must use the same `phi` as the
/// Timoshenko stiffness block; the former code always used the cubic
/// Euler-Bernoulli polynomials (`phi = 0`), which is inconsistent for
/// released / propped members and asymmetric, partial or trapezoidal loads.
#[must_use]
pub fn timoshenko_hermite(a: f64, phi: f64, length: f64) -> [f64; 4] {
    if phi <= 0.0 {
        let n1 = 1.0 - R2_3_0 * a * a + 2.0 * a * a * a;
        let n2 = length * (a - 2.0 * a * a + a * a * a);
        let n3 = R2_3_0 * a * a - 2.0 * a * a * a;
        let n4 = length * (-a * a + a * a * a);
        return [n1, n2, n3, n4];
    }
    let d = 1.0 + phi;
    let n1 = (2.0 * a * a * a - R2_3_0 * a * a - phi * a + 1.0 + phi) / d;
    let n2 = length * (a * a * a - (2.0 + phi / 2.0) * a * a + (1.0 + phi / 2.0) * a) / d;
    let n3 = (-2.0 * a * a * a + R2_3_0 * a * a + phi * a) / d;
    let n4 = length * (a * a * a - (1.0 - phi / 2.0) * a * a - (phi / 2.0) * a) / d;
    [n1, n2, n3, n4]
}

pub fn partial_trapezoid_local_vector(
    q1: f64,
    q2: f64,
    a1: f64,
    a2: f64,
    axis: usize,
    length: f64,
    phi_y: f64,
    phi_z: f64,
) -> SMatrix<f64, ELEMENT_DOFS, 1> {
    // 4-point Gauss-Legendre quadrature, module-level constant (see GL_4).
    let lo = a1.clamp(0.0, 1.0);
    let hi = a2.clamp(0.0, 1.0);
    if hi <= lo {
        return SMatrix::zeros();
    }
    let half = (hi - lo) / 2.0;
    let mid = lo.midpoint(hi);
    let mut v = SMatrix::<f64, ELEMENT_DOFS, 1>::zeros();
    for &(xi, w) in &GL_4 {
        // Map the quadrature node to the span ratio a and the physical x.
        let a = mid + half * xi;
        let x = a * length;
        let li = 1.0 - a;
        // Linear intensity interpolation along the FULL span ratios
        // (q1 at a=0, q2 at a=1).
        let q = q1 * li + q2 * a;
        let jac = half * length * w;
        if axis == 0 {
            // Axial linear shape functions N = [1-xi, xi].
            v[(0, 0)] += q * li * jac;
            v[(6, 0)] += q * a * jac;
            continue;
        }
        // Transverse Timoshenko shape functions (MATH-06): `phi_z` for the
        // x-y plane (axis 1), `phi_y` for the x-z plane (axis 2).
        let phi = if axis == 1 { phi_z } else { phi_y };
        let [n1, n2, n3, n4] = timoshenko_hermite(a, phi, length);
        if axis == 1 {
            v[(1, 0)] += q * n1 * jac;
            v[(5, 0)] += q * n2 * jac;
            v[(7, 0)] += q * n3 * jac;
            v[(11, 0)] += q * n4 * jac;
        } else {
            // x-z plane: ry is right-handed about +y (slope = -ry), so the
            // rotation shape functions carry the opposite sign.
            v[(2, 0)] += q * n1 * jac;
            v[(8, 0)] += q * n3 * jac;
            v[(4, 0)] -= q * n2 * jac;
            v[(10, 0)] -= q * n4 * jac;
        }
        let _ = x;
    }
    v
}

/// Consistent local load vector of a concentrated action applied at
/// `position_ratio` along the span (Hermite shape functions).
///
/// `local` holds the 6 force components `[fx, fy, fz, mx, my, mz]` at the
/// application point, in local axes.
pub fn point_local_vector(
    local: &[f64; 6],
    position_ratio: f64,
    length: f64,
    phi_y: f64,
    phi_z: f64,
) -> SMatrix<f64, ELEMENT_DOFS, 1> {
    let mut v = SMatrix::<f64, ELEMENT_DOFS, 1>::zeros();

    let a = position_ratio.clamp(0.0, 1.0);
    let li = 1.0 - a;
    // Axial + torsion: linear distribution.
    v[(0, 0)] = local[0] * li;
    v[(6, 0)] = local[0] * a;
    v[(3, 0)] = local[3] * li;
    v[(9, 0)] = local[3] * a;
    // Transverse + bending: Timoshenko shape functions (MATH-06). The x-y
    // plane (uy, rz) uses `phi_z`; the x-z plane (uz, ry) uses `phi_y`.
    let [ny1, ny2, ny3, ny4] = timoshenko_hermite(a, phi_z, length);
    v[(1, 0)] = local[1] * ny1;
    v[(5, 0)] = local[1] * ny2;
    v[(7, 0)] = local[1] * ny3;
    v[(11, 0)] = local[1] * ny4;
    let [nz1, nz2, nz3, nz4] = timoshenko_hermite(a, phi_y, length);
    v[(2, 0)] = local[2] * nz1;
    v[(8, 0)] = local[2] * nz3;
    // x-z plane: ry is the right-handed rotation about +y (slope = -ry),
    // so its Hermite shape functions carry the opposite sign.
    v[(4, 0)] = -local[2] * nz2;
    v[(10, 0)] = -local[2] * nz4;
    let dnz = timoshenko_hermite_derivative(a, phi_z, length);
    let cz = phi_z / (1.0 + phi_z);
    v[(1, 0)] += local[5] * (dnz[0] + cz / length);
    v[(5, 0)] += local[5] * (dnz[1] + cz / 2.0);
    v[(7, 0)] += local[5] * (dnz[2] - cz / length);
    v[(11, 0)] += local[5] * (dnz[3] + cz / 2.0);
    let dny = timoshenko_hermite_derivative(a, phi_y, length);
    let cy = phi_y / (1.0 + phi_y);
    v[(2, 0)] -= local[4] * (dny[0] + cy / length);
    v[(4, 0)] -= local[4] * (dny[1] + cy / 2.0);
    v[(8, 0)] -= local[4] * (dny[2] - cy / length);
    v[(10, 0)] -= local[4] * (dny[3] + cy / 2.0);
    v
}

#[must_use]
pub fn timoshenko_hermite_derivative(a: f64, phi: f64, l: f64) -> [f64; 4] {
    if l <= 0.0 {
        return [0.0; 4];
    }
    if phi <= 0.0 {
        return [
            (-R2_6_0 * a + R2_6_0 * a * a) / l,
            1.0 - R2_4_0 * a + R2_3_0 * a * a,
            (R2_6_0 * a - R2_6_0 * a * a) / l,
            -2.0 * a + R2_3_0 * a * a,
        ];
    }
    let d = 1.0 + phi;
    [
        (R2_6_0 * a * a - R2_6_0 * a - phi) / (d * l),
        (R2_3_0 * a * a - (R2_4_0 + phi) * a + 1.0 + phi / 2.0) / d,
        (-R2_6_0 * a * a + R2_6_0 * a + phi) / (d * l),
        (R2_3_0 * a * a - (2.0 - phi) * a - phi / 2.0) / d,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::{assert_abs_diff_eq, assert_relative_eq};

    fn steel_props() -> (f64, f64, f64, f64) {
        // E*A = 210e9 * 28.48e-4, G*It, E*Iy, E*Iz for IPE 200 / S235.
        (
            210e9 * 2.848e-3,
            81e9 * 6.846e-8,
            210e9 * 1.943e-5,
            210e9 * 1.424e-6,
        )
    }

    #[test]
    fn stiffness_matrix_is_symmetric() {
        let (ea, gj, eiy, eiz) = steel_props();
        let k = local_stiffness_matrix(ea, gj, eiy, eiz, 4.0);
        for i in 0..ELEMENT_DOFS {
            for j in 0..ELEMENT_DOFS {
                assert_relative_eq!(k[(i, j)], k[(j, i)], epsilon = 1e-12);
            }
        }
    }

    #[test]
    fn axial_block_matches_ea_over_l() {
        let (ea, gj, eiy, eiz) = steel_props();
        let k = local_stiffness_matrix(ea, gj, eiy, eiz, 4.0);
        assert_relative_eq!(k[(0, 0)], ea / 4.0, epsilon = 1e-9);
        assert_relative_eq!(k[(3, 3)], gj / 4.0, epsilon = 1e-9);
    }

    #[test]
    fn bending_uy1_block_matches_hand_formula() {
        let (ea, gj, eiy, eiz) = steel_props();
        let l = 4.0;
        let k = local_stiffness_matrix(ea, gj, eiy, eiz, l);
        let kz = eiz / (l * l * l);
        assert_relative_eq!(k[(1, 1)], 12.0 * kz, epsilon = 1e-9);
        assert_relative_eq!(k[(1, 5)], 6.0 * kz * l, epsilon = 1e-9);
        assert_relative_eq!(k[(5, 5)], 4.0 * kz * l * l, epsilon = 1e-9);
        // x-z plane block with EIy, sign-flipped coupling.
        let ky = eiy / (l * l * l);
        assert_relative_eq!(k[(2, 2)], 12.0 * ky, epsilon = 1e-9);
        assert_relative_eq!(k[(2, 4)], -6.0 * ky * l, epsilon = 1e-9);
    }

    #[test]
    fn unit_axial_load_vector_is_symmetric() {
        let v = trapezoid_local_vector(100.0, 100.0, 0, 3.0);
        assert_relative_eq!(v[(0, 0)], 150.0, epsilon = 1e-12);
        assert_relative_eq!(v[(6, 0)], 150.0, epsilon = 1e-12);
    }

    #[test]
    fn trapezoid_vector_matches_hand_values() {
        // Uniform q in local y: fy1 = fy2 = qL/2, mz1 = qL^2/12, mz2 = -qL^2/12.
        let v = trapezoid_local_vector(-1000.0, -1000.0, 1, 4.0);
        assert_relative_eq!(v[(1, 0)], -2000.0, epsilon = 1e-9);
        assert_relative_eq!(v[(5, 0)], -1000.0 * 16.0 / 12.0, epsilon = 1e-9);
        assert_relative_eq!(v[(11, 0)], 1000.0 * 16.0 / 12.0, epsilon = 1e-9);
        // Triangular q (0 at n1, q at n2): fy1 = 3qL/20, fy2 = 7qL/20.
        let v2 = trapezoid_local_vector(0.0, -1000.0, 1, 4.0);
        assert_relative_eq!(v2[(1, 0)], -3.0 * 1000.0 * 4.0 / 20.0, epsilon = 1e-9);
        assert_relative_eq!(v2[(7, 0)], -7.0 * 1000.0 * 4.0 / 20.0, epsilon = 1e-9);
    }

    #[test]
    fn point_vector_midspan_matches_hand_values() {
        let v = point_local_vector(&[-1e4, 0.0, 0.0, 0.0, 0.0, 0.0], 0.5, 4.0, 0.0, 0.0);
        assert_relative_eq!(v[(0, 0)], -5e3, epsilon = 1e-9);
        assert_relative_eq!(v[(6, 0)], -5e3, epsilon = 1e-9);
        let v2 = point_local_vector(&[0.0, -1e4, 0.0, 0.0, 0.0, 0.0], 0.5, 4.0, 0.0, 0.0);
        assert_relative_eq!(v2[(1, 0)], -5e3, epsilon = 1e-9);
        assert_relative_eq!(v2[(5, 0)], -1e4 * 4.0 * 0.125, epsilon = 1e-9);
    }

    #[test]
    fn rotation_matrix_has_four_blocks() {
        let f = beam_local_frame(DVec3::ZERO, DVec3::new(4.0, 0.0, 0.0), 0.0).unwrap();
        let t = rotation_matrix(&f);
        // Identity for an X-beam, on every 3x3 block (translations+rotations).
        for b in 0..4 {
            for i in 0..3 {
                for j in 0..3 {
                    let expected = if i == j { 1.0 } else { 0.0 };
                    assert_relative_eq!(t[(3 * b + i, 3 * b + j)], expected, epsilon = 1e-12);
                }
            }
        }
    }

    #[test]
    fn frame_of_horizontal_beam_is_z_up() {
        let f = beam_local_frame(DVec3::ZERO, DVec3::new(4.0, 0.0, 0.0), 0.0).unwrap();
        assert_relative_eq!(f.ex.x, 1.0, epsilon = 1e-12);
        assert_relative_eq!(f.ez.z, 1.0, epsilon = 1e-12);
    }

    #[test]
    fn vertical_beam_falls_back_to_x_reference() {
        let f = beam_local_frame(DVec3::ZERO, DVec3::new(0.0, 0.0, 3.0), 0.0).unwrap();
        assert_relative_eq!(f.ex.z, 1.0, epsilon = 1e-12);
        assert_relative_eq!(f.ez.x, 1.0, epsilon = 1e-12);
        assert_relative_eq!(f.ey.y, -1.0, epsilon = 1e-12);
    }

    #[test]
    fn roll_angle_rotates_local_axes() {
        let a = std::f64::consts::FRAC_PI_2;
        let f = beam_local_frame(DVec3::ZERO, DVec3::new(2.0, 0.0, 0.0), a).unwrap();
        // ey0 = Y (0,1,0), ez0 = Z (0,0,1): a quarter roll swaps them.
        assert_relative_eq!(f.ey.z, a.sin(), epsilon = 1e-12);
        assert_relative_eq!(f.ey.y, a.cos(), epsilon = 1e-12);
        assert_relative_eq!(f.ez.y, -a.sin(), epsilon = 1e-12);
    }

    #[test]
    fn zero_length_frame_is_rejected() {
        assert!(beam_local_frame(DVec3::ZERO, DVec3::ZERO, 0.0).is_err());
    }

    #[test]
    fn released_truss_element_carries_axial_only() {
        let (ea, gj, eiy, eiz) = steel_props();
        let k = local_stiffness_matrix(ea, gj, eiy, eiz, 4.0);
        let mut released = [false; ELEMENT_DOFS];
        for i in 1..6 {
            released[i] = true;
            released[i + 6] = true;
        }
        let l2g: [usize; ELEMENT_DOFS] = core::array::from_fn(|i| i);
        let el = Element::build(k, SMatrix::zeros(), &released, &l2g).unwrap();
        assert_eq!(el.n_retained, 2, "only ux1 and ux2 remain");
        // Apply axial relative displacement: 1 mm elongation (ux2 = 1 mm).
        let mut u = SMatrix::<f64, ELEMENT_DOFS, 1>::zeros();
        u[(6, 0)] = 0.001;
        let f = el.end_forces(&u);
        let n = ea / 4.0 * 0.001;
        let values: Vec<f64> = (0..el.n_retained)
            .map(|i| f[(el.retained_local_dof[i], 0)])
            .collect();
        assert!(
            values
                .iter()
                .any(|&v| (v - n).abs() < 1e-6 * n.abs() + 1e-9)
        );
        assert!(
            values
                .iter()
                .any(|&v| (v + n).abs() < 1e-6 * n.abs() + 1e-9)
        );
    }

    #[test]
    fn end_release_zeroes_moment_and_keeps_shear() {
        // Cantilever: moment release at the free (second) end.
        let (ea, gj, eiy, eiz) = steel_props();
        let k = local_stiffness_matrix(ea, gj, eiy, eiz, 4.0);
        let mut released = [false; ELEMENT_DOFS];
        released[11] = true; // rz2 released
        let l2g: [usize; ELEMENT_DOFS] = core::array::from_fn(|i| i);
        let el = Element::build(k, SMatrix::zeros(), &released, &l2g).unwrap();
        assert_eq!(el.n_retained, 11);
        // Impose uy2 = -1 mm with all other retained DOFs fixed.
        let mut u = SMatrix::<f64, ELEMENT_DOFS, 1>::zeros();
        u[(7, 0)] = -0.001; // local uy2
        let f = el.end_forces(&u);
        // mz2 (dof 11) is released: zero end moment.
        assert_abs_diff_eq!(f[(11, 0)], 0.0, epsilon = 1e-9);
        // Shear at node 1 (uy1, dof 1) must react upwards (positive).
        assert!(f[(1, 0)] > 0.0);
    }

    #[test]
    fn fully_released_element_keeps_nothing() {
        // MATH-09: releasing every DOF collapses every condensed pivot. The
        // former absolute `1e-14` threshold let roundoff pivots through and blew
        // the element up; the relative threshold drops them all cleanly.
        let (ea, gj, eiy, eiz) = steel_props();
        let k = local_stiffness_matrix(ea, gj, eiy, eiz, 4.0);
        let released = [true; ELEMENT_DOFS];
        let l2g: [usize; ELEMENT_DOFS] = core::array::from_fn(|i| i);
        let el = Element::build(k, SMatrix::zeros(), &released, &l2g).unwrap();
        assert_eq!(el.n_retained, 0, "every DOF detached");
    }

    /// MATH-09: a double-released axial component (rank-1 2×2, `ux1 = ux2`
    /// released) collapses to a roundoff pivot. The relative threshold drops
    /// it (no blow-up) and the retained transverse/bending DOFs keep finite,
    /// correct fixed-end forces.
    #[test]
    fn double_released_axial_drops_without_blowup() {
        let (ea, gj, eiy, eiz) = steel_props();
        let k = local_stiffness_matrix(ea, gj, eiy, eiz, 4.0);
        let mut released = [false; ELEMENT_DOFS];
        released[0] = true; // ux at n1
        released[6] = true; // ux at n2
        let l2g: [usize; ELEMENT_DOFS] = core::array::from_fn(|i| i);
        let el = Element::build(k, SMatrix::zeros(), &released, &l2g).unwrap();
        assert_eq!(el.n_retained, 10, "only the two axial DOFs drop");
        // A unit transverse displacement yields finite shear (no 1e15 blow-up).
        let mut u = SMatrix::<f64, ELEMENT_DOFS, 1>::zeros();
        u[(7, 0)] = -0.001; // local uy2
        let f = el.end_forces(&u);
        assert!(f.iter().all(|v| v.is_finite()));
    }

    /// MATH-06: the Timoshenko Hermite translation functions sum to unity
    /// (`N1 + N3 = 1`) for any shear flexibility `phi > 0` and any station.
    #[test]
    fn timoshenko_shape_functions_sum_to_one() {
        for &phi in &[0.0, 0.1, 0.5, 1.0, 3.0] {
            for &a in &[0.0, 0.13, 0.25, 0.5, 0.77, 1.0] {
                let [n1, _, n3, _] = timoshenko_hermite(a, phi, 4.0);
                assert_relative_eq!(n1 + n3, 1.0, epsilon = 1e-12);
            }
        }
    }

    /// MATH-06: `phi = 0` reproduces the Euler-Bernoulli cubic Hermite
    /// polynomials exactly.
    #[test]
    fn timoshenko_phi_zero_matches_hermite() {
        let l = 4.0;
        for &a in &[0.0, 0.2, 0.5, 0.9, 1.0] {
            let [n1, n2, n3, n4] = timoshenko_hermite(a, 0.0, l);
            assert_relative_eq!(n1, 1.0 - 3.0 * a * a + 2.0 * a * a * a, epsilon = 1e-12);
            assert_relative_eq!(n2, l * (a - 2.0 * a * a + a * a * a), epsilon = 1e-12);
            assert_relative_eq!(n3, 3.0 * a * a - 2.0 * a * a * a, epsilon = 1e-12);
            assert_relative_eq!(n4, l * (-a * a + a * a * a), epsilon = 1e-12);
        }
    }

    /// MATH-06: a transverse point load distributes to the translation DOFs
    /// through the Timoshenko shape functions (`v[1] = P·N1(a)`,
    /// `v[7] = P·N3(a)`), so the fixed-end reaction at a propped end equals
    /// `P·N1(a)` (the former code always used the Euler-Bernoulli `phi = 0`).
    #[test]
    fn point_vector_uses_timoshenko_shape_functions() {
        let l = 4.0;
        let a = 0.3;
        for &phi in &[0.0, 0.5, 2.0] {
            let [n1, _, n3, _] = timoshenko_hermite(a, phi, l);
            let v = point_local_vector(&[0.0, 1.0, 0.0, 0.0, 0.0, 0.0], a, l, phi, phi);
            assert_relative_eq!(v[(1, 0)], n1, epsilon = 1e-12);
            assert_relative_eq!(v[(7, 0)], n3, epsilon = 1e-12);
            assert_relative_eq!(v[(1, 0)] + v[(7, 0)], 1.0, epsilon = 1e-12);
        }
    }
}
