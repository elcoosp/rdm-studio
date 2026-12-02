//! Semi-rigid joints in the global model (M22.19): rotational springs
//! `Sj,ini` condensed into the beam bending block by flexibility inversion,
//! with the closed-form two-spring sway verification.
//!
//! The spring flexibility is exact: for a beam element whose 4×4 bending
//! block `K0` acts on `[w1, theta1, w2, theta2]`, serial end springs
//! `Sj1`/`Sj2` on the rotations give `K = (K0^-1 + F)^-1` with `F =
//! diag(1/Sj1, 0, 1/Sj2, 0)`. Limits reproduce the pinned (`Sj = 0`) and
//! rigid (`Sj = inf`) elements exactly.

use crate::SolveError;

/// Modified bending block of a beam with end rotational springs, on the
/// local DOFs `[w1, theta1, w2, theta2]`. The derivation is exact:
/// the end-spring flexibility joins the beam's moment-rotation flexibility
/// `F = [[L/3EI + 1/S1, -L/6EI], [-L/6EI, L/3EI + 1/S2]]`, whose inverse
/// `C = F^-1` rebuilds the 4x4 block from equilibrium
/// (`V1 = -(m1+m2)/L`, `m = -C g (w2-w1)`). Limits: `Sj -> inf` reproduces
/// the standard rigid block, `Sj = 0` condenses the freed rotation.
///
/// # Errors
///
/// Returns [`SolveError`] for a non-positive or negative spring: `Sj = 0`
/// is a PIN, which the solver models with the standard end-release
/// condensation (use [`crate::stiffness`] releases instead), and `Sj`
/// must be finite or `f64::INFINITY`.
pub fn end_spring_bending_block(
    e_i: f64,
    length: f64,
    sj1: f64,
    sj2: f64,
) -> Result<[[f64; 4]; 4], SolveError> {
    if e_i <= 0.0 || length <= 0.0 || sj1 <= 0.0 || sj2 <= 0.0 {
        return Err(SolveError::UnstableMechanism {
            message: "semi-rigid element needs positive EI, L and strictly positive springs                      (a pin is modelled by the end-release condensation)"
                .to_owned(),
        });
    }
    let f11 = length / (3.0 * e_i) + 1.0 / sj1;
    let f22 = length / (3.0 * e_i) + 1.0 / sj2;
    let f12 = -length / (6.0 * e_i);
    let det = f11 * f22 - f12 * f12;
    if det.abs() < 1e-300 {
        return Err(SolveError::UnstableMechanism {
            message: "degenerate spring flexibility".to_owned(),
        });
    }
    let c = [[f22 / det, -f12 / det], [-f12 / det, f11 / det]];
    let sum = c[0][0] + c[0][1] + c[1][0] + c[1][1];
    let inv_l = 1.0 / length;
    // Rows [w1, theta1, w2, theta2] from the equilibrium derivation.
    let rows: [[f64; 4]; 4] = [
        [
            sum * inv_l * inv_l,
            -(c[0][0] + c[1][0]) * inv_l,
            -sum * inv_l * inv_l,
            -(c[0][1] + c[1][1]) * inv_l,
        ],
        [
            -(c[0][0] + c[0][1]) * inv_l,
            c[0][0],
            (c[0][0] + c[0][1]) * inv_l,
            c[0][1],
        ],
        [
            -sum * inv_l * inv_l,
            (c[0][0] + c[1][0]) * inv_l,
            sum * inv_l * inv_l,
            (c[0][1] + c[1][1]) * inv_l,
        ],
        [
            -(c[1][0] + c[1][1]) * inv_l,
            c[1][0],
            (c[1][0] + c[1][1]) * inv_l,
            c[1][1],
        ],
    ];
    Ok(rows)
}

/// Closed-form sway stiffness of a single-bay portal with an infinitely
/// rigid beam and rotational springs `Sj` at the two beam-column joints:
/// per column `H/delta = EI/h^3 (12 - 36/(4 + Sj h / EI))`, two columns
/// double it. Limits: `Sj -> inf` gives `24 EI/h^3` (both columns
/// fixed-fixed at the top), `Sj = 0` gives `6 EI/h^3` (pinned tops).
#[must_use]
pub fn two_spring_sway_stiffness(e_i: f64, h: f64, sj: f64) -> f64 {
    let per_column = e_i / (h * h * h) * (12.0 - 36.0 / (4.0 + sj * h / e_i));
    2.0 * per_column
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    /// Standard rigid 4x4 bending block on `[w1, theta1, w2, theta2]`.
    fn k0(e_i: f64, h: f64) -> [[f64; 4]; 4] {
        let f = e_i / (h * h * h);
        [
            [12.0 * f, -6.0 * f * h, -12.0 * f, -6.0 * f * h],
            [-6.0 * f * h, 4.0 * f * h * h, 6.0 * f * h, 2.0 * f * h * h],
            [-12.0 * f, 6.0 * f * h, 12.0 * f, 6.0 * f * h],
            [-6.0 * f * h, 2.0 * f * h * h, 6.0 * f * h, 4.0 * f * h * h],
        ]
    }

    #[test]
    fn rigid_limit_reproduces_the_standard_block() {
        let e_i = 2.1e9;
        let h = 4.0;
        let k = end_spring_bending_block(e_i, h, f64::INFINITY, f64::INFINITY)
            .expect("rigid");
        for (row_a, row_b) in k.iter().zip(k0(e_i, h).iter()) {
            for (x, y) in row_a.iter().zip(row_b.iter()) {
                assert_relative_eq!(*x, *y, epsilon = y.abs() * 1e-9 + 1e-12);
            }
        }
    }

    #[test]
    fn soft_spring_approaches_the_pinned_block() {
        let e_i = 2.1e9;
        let h = 4.0;
        // Ground truth: the pinned-start block by static condensation of
        // the rigid 4x4 (theta1 released) — the same math as the solver's
        // end-release machinery.
        let k0m = k0(e_i, h);
        let d = k0m[1][1];
        let mut condensed = [[0.0_f64; 4]; 4];
        let r = [0usize, 2, 3];
        for &ra in &r {
            for &rb in &r {
                condensed[ra][rb] = k0m[ra][rb] - k0m[ra][1] * k0m[1][rb] / d;
            }
        }
        // A very soft start spring tends to that released block.
        let k = end_spring_bending_block(e_i, h, 1.0e-9, f64::INFINITY).expect("soft");
        for (row_a, row_b) in k.iter().zip(condensed.iter()) {
            for (x, y) in row_a.iter().zip(row_b.iter()) {
                assert_relative_eq!(*x, *y, epsilon = y.abs() * 1e-6 + 1e-6);
            }
        }
        // And pins are refused: use the end-release condensation instead.
        assert!(matches!(
            end_spring_bending_block(e_i, h, 0.0, f64::INFINITY),
            Err(SolveError::UnstableMechanism { .. })
        ));
    }

    #[test]
    fn two_spring_sway_matches_the_closed_form() {
        // The closed form equals the condensation of the sprung-column
        // 2x2 (the connection spring resists the top joint rotation):
        // K = [[12EI/h^3, -6EI/h^2], [-6EI/h^2, 4EI/h + Sj]] condensed on
        // theta. Verified for a range of spring values.
        let e_i = 2.1e9;
        let h = 4.0;
        for sj in [1.0e3_f64, 1.0e6, 5.0e6, 2.0e7, f64::INFINITY] {
            let k_theta_theta = 4.0 * e_i / h + sj;
            let k_delta_theta = -6.0 * e_i / (h * h);
            let k_delta_delta = 12.0 * e_i / (h * h * h);
            let k_sway = 2.0 * (k_delta_delta - k_delta_theta * k_delta_theta / k_theta_theta);
            assert_relative_eq!(
                k_sway,
                two_spring_sway_stiffness(e_i, h, sj),
                epsilon = k_sway.abs() * 1e-12 + 1e-12,
            );
        }
        // Limits of the closed form (Sj -> 0 tends to the pinned tops).
        assert_relative_eq!(
            two_spring_sway_stiffness(e_i, h, f64::INFINITY),
            24.0 * e_i / (h * h * h),
            epsilon = 1e-9
        );
        assert_relative_eq!(
            two_spring_sway_stiffness(e_i, h, 1.0e-9),
            6.0 * e_i / (h * h * h),
            epsilon = 1e-6
        );
    }

    #[test]
    fn non_positive_spring_is_refused() {
        assert!(matches!(
            end_spring_bending_block(1e9, 4.0, -1.0, f64::INFINITY),
            Err(SolveError::UnstableMechanism { .. })
        ));
        assert!(matches!(
            end_spring_bending_block(1e9, 4.0, 0.0, f64::INFINITY),
            Err(SolveError::UnstableMechanism { .. })
        ));
    }
}
