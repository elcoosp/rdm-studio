//! Shell local frames and 6-DOF global-to-local transforms (M15.02).
//!
//! A shell element works in a local orthonormal frame `(e1, e2, n)` where
//! `n` is the element normal and `e1` is derived from a user reference
//! direction projected onto the element plane (the standard "material
//! orientation" convention of structural codes). Each node carries 6 DOFs
//! `(ux, uy, uz, θx, θy, θz)` and the element transform is a block-diagonal
//! repetition of the 3×3 frame rotation.

/// Typed frame/transform failures.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FrameError {
    /// A provided direction has (near) zero length.
    #[error("degenerate direction: {message}")]
    Degenerate {
        /// Explanation.
        message: String,
    },
    /// The reference direction is (nearly) parallel to the element normal,
    /// leaving the in-plane axis undefined.
    #[error("reference direction parallel to element normal: {message}")]
    ParallelReference {
        /// Explanation.
        message: String,
    },
}

/// Orthonormal shell local frame `(e1, e2, n)`.
///
/// - `n` is the unit element normal,
/// - `e1` (local x) is the normalized projection of the user reference
///   direction onto the element plane,
/// - `e2 = n × e1` (local y) completes the right-handed triad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShellFrame {
    /// Local x axis (in-plane material direction).
    pub e1: [f64; 3],
    /// Local y axis (in-plane, `e2 = n × e1`).
    pub e2: [f64; 3],
    /// Unit normal (local z).
    pub normal: [f64; 3],
}

impl ShellFrame {
    /// Builds the frame from the element normal and a user reference
    /// direction (both in the global frame; the normal need not be unit).
    ///
    /// # Errors
    ///
    /// Returns [`FrameError`] when the normal is degenerate or the
    /// reference direction is (nearly) parallel to the normal.
    pub fn from_normal_and_reference(
        normal: [f64; 3],
        reference: [f64; 3],
    ) -> Result<Self, FrameError> {
        let n_vec = normalized(normal).ok_or_else(|| FrameError::Degenerate {
            message: "element normal has zero length".to_owned(),
        })?;
        // Project the reference onto the plane and drop the parallel part.
        let dot = reference[0] * n_vec[0] + reference[1] * n_vec[1] + reference[2] * n_vec[2];
        let projected = [
            reference[0] - dot * n_vec[0],
            reference[1] - dot * n_vec[1],
            reference[2] - dot * n_vec[2],
        ];
        let e1 = normalized(projected).ok_or_else(|| FrameError::ParallelReference {
            message: "user reference direction is parallel to the element normal".to_owned(),
        })?;
        let e2 = [
            n_vec[1] * e1[2] - n_vec[2] * e1[1],
            n_vec[2] * e1[0] - n_vec[0] * e1[2],
            n_vec[0] * e1[1] - n_vec[1] * e1[0],
        ];
        Ok(Self {
            e1,
            e2,
            normal: n_vec,
        })
    }

    /// Direction-cosine matrix `R` whose ROWS are the local axes `(e1, e2,
    /// n)` expressed in the global frame. With this convention `R` maps
    /// global components to local components (`f_l = R · f_g`) and the
    /// inverse rotation is `Rᵀ`.
    #[must_use]
    pub fn rotation(&self) -> [[f64; 3]; 3] {
        [
            [self.e1[0], self.e1[1], self.e1[2]],
            [self.e2[0], self.e2[1], self.e2[2]],
            [self.normal[0], self.normal[1], self.normal[2]],
        ]
    }
}

/// Unit vector of `v` (None when degenerate).
#[must_use]
pub fn normalized(v: [f64; 3]) -> Option<[f64; 3]> {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len <= f64::EPSILON {
        return None;
    }
    Some([v[0] / len, v[1] / len, v[2] / len])
}

/// Rotates one 3-component block from local to global: `f_g = Rᵀ · f_l`.
#[must_use]
pub fn rotate_to_global(r: &[[f64; 3]; 3], f_local: [f64; 3]) -> [f64; 3] {
    [
        r[0][0] * f_local[0] + r[1][0] * f_local[1] + r[2][0] * f_local[2],
        r[0][1] * f_local[0] + r[1][1] * f_local[1] + r[2][1] * f_local[2],
        r[0][2] * f_local[0] + r[1][2] * f_local[1] + r[2][2] * f_local[2],
    ]
}

/// Rotates one 3-component block from global to local: `f_l = R · f_g`.
#[must_use]
pub fn rotate_to_local(r: &[[f64; 3]; 3], f_global: [f64; 3]) -> [f64; 3] {
    [
        r[0][0] * f_global[0] + r[0][1] * f_global[1] + r[0][2] * f_global[2],
        r[1][0] * f_global[0] + r[1][1] * f_global[1] + r[1][2] * f_global[2],
        r[2][0] * f_global[0] + r[2][1] * f_global[1] + r[2][2] * f_global[2],
    ]
}

/// Applies the element transform `K_g = Tᵀ · K_l · T` (with `T` the
/// block-diagonal repetition of `R` over `N_DOF / 3` nodes, mapping global
/// DOFs to local ones).
#[must_use]
pub fn transform_to_global<const N_DOF: usize>(
    k_local: &[[f64; N_DOF]; N_DOF],
    r: &[[f64; 3]; 3],
) -> [[f64; N_DOF]; N_DOF] {
    debug_assert!(N_DOF % 3 == 0, "kernel DOF count must be a 3-multiple");
    let n_node = N_DOF / 3;
    let mut out = [[0.0_f64; N_DOF]; N_DOF];
    for bi in 0..n_node {
        for bj in 0..n_node {
            for a in 0..3 {
                for b in 0..3 {
                    let mut acc = 0.0_f64;
                    for p in 0..3 {
                        for q in 0..3 {
                            acc += r[p][a] * k_local[3 * bi + p][3 * bj + q] * r[q][b];
                        }
                    }
                    out[3 * bi + a][3 * bj + b] = acc;
                }
            }
        }
    }
    out
}

/// Rotates an element DOF vector from local to global (`N_DOF = 3·n_node`).
#[must_use]
pub fn rotate_dofs_to_global<const N_DOF: usize>(
    v_local: &[f64; N_DOF],
    r: &[[f64; 3]; 3],
) -> [f64; N_DOF] {
    let mut out = [0.0_f64; N_DOF];
    for node in 0..N_DOF / 3 {
        let chunk = rotate_to_global(
            r,
            [
                v_local[3 * node],
                v_local[3 * node + 1],
                v_local[3 * node + 2],
            ],
        );
        out[3 * node] = chunk[0];
        out[3 * node + 1] = chunk[1];
        out[3 * node + 2] = chunk[2];
    }
    out
}

/// Rotates an element DOF vector from global to local (`N_DOF = 3·n_node`).
#[must_use]
pub fn rotate_dofs_to_local<const N_DOF: usize>(
    v_global: &[f64; N_DOF],
    r: &[[f64; 3]; 3],
) -> [f64; N_DOF] {
    let mut out = [0.0_f64; N_DOF];
    for node in 0..N_DOF / 3 {
        let chunk = rotate_to_local(
            r,
            [
                v_global[3 * node],
                v_global[3 * node + 1],
                v_global[3 * node + 2],
            ],
        );
        out[3 * node] = chunk[0];
        out[3 * node + 1] = chunk[1];
        out[3 * node + 2] = chunk[2];
    }
    out
}

/// Shell 6-DOF transform block: translations rotate with `R`, rotations
/// with `−R` (the shell library stores rotations in the extracted M13
/// slope convention — the negative of the physical right-hand rotation).
/// `T6` maps global node DOFs to local ones; the shell stiffness/mass
/// transforms as `K_g = Tᵀ · K_l · T`.
#[must_use]
pub fn transform_shell_to_global<const N_DOF: usize>(
    k_local: &[[f64; N_DOF]; N_DOF],
    r: &[[f64; 3]; 3],
) -> [[f64; N_DOF]; N_DOF] {
    debug_assert!(N_DOF % 6 == 0, "shell DOF count must be a 6-multiple");
    let n_node = N_DOF / 6;
    let mut out = [[0.0_f64; N_DOF]; N_DOF];
    for bi in 0..n_node {
        for bj in 0..n_node {
            for a in 0..6 {
                for b in 0..6 {
                    // Sign of the rotation half (+1 translations, −1 rotations).
                    let sign_a = if a >= 3 { -1.0 } else { 1.0 };
                    let sign_b = if b >= 3 { -1.0 } else { 1.0 };
                    let half_a = (a / 3) * 3;
                    let half_b = (b / 3) * 3;
                    let mut acc = 0.0_f64;
                    for p in 0..3 {
                        for q in 0..3 {
                            acc += r[p][a % 3]
                                * k_local[6 * bi + half_a + p][6 * bj + half_b + q]
                                * r[q][b % 3];
                        }
                    }
                    out[6 * bi + a][6 * bj + b] = sign_a * sign_b * acc;
                }
            }
        }
    }
    out
}

/// Rotates a shell DOF vector (6-DOF nodes) from local to global:
/// translations with `Rᵀ`, rotations with `−Rᵀ`.
#[must_use]
pub fn rotate_shell_dofs_to_global<const N_DOF: usize>(
    v_local: &[f64; N_DOF],
    r: &[[f64; 3]; 3],
) -> [f64; N_DOF] {
    let mut out = [0.0_f64; N_DOF];
    for node in 0..N_DOF / 6 {
        let base = 6 * node;
        for half in 0..2 {
            let sign = if half == 1 { -1.0 } else { 1.0 };
            let chunk = rotate_to_global(
                r,
                [
                    v_local[base + 3 * half],
                    v_local[base + 3 * half + 1],
                    v_local[base + 3 * half + 2],
                ],
            );
            for k in 0..3 {
                out[base + 3 * half + k] = sign * chunk[k];
            }
        }
    }
    out
}

/// Rotates a shell DOF vector (6-DOF nodes) from global to local:
/// translations with `R`, rotations with `−R`.
#[must_use]
pub fn rotate_shell_dofs_to_local<const N_DOF: usize>(
    v_global: &[f64; N_DOF],
    r: &[[f64; 3]; 3],
) -> [f64; N_DOF] {
    let mut out = [0.0_f64; N_DOF];
    for node in 0..N_DOF / 6 {
        let base = 6 * node;
        for half in 0..2 {
            let sign = if half == 1 { -1.0 } else { 1.0 };
            let chunk = rotate_to_local(
                r,
                [
                    v_global[base + 3 * half],
                    v_global[base + 3 * half + 1],
                    v_global[base + 3 * half + 2],
                ],
            );
            for k in 0..3 {
                out[base + 3 * half + k] = sign * chunk[k];
            }
        }
    }
    out
}
