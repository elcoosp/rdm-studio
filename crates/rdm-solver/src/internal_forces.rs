//! Internal force reconstruction along a member span (MATH-02).
//!
//! The element end-force array `end = K·u − f_eq` alone cannot see midspan
//! sagging (`PL/4`, `qL²/8`): linearly interpolating the raw end moments
//! cancels the symmetric node-1 / node-2 bending moments instead of adding
//! them, so a fixed-fixed beam under UDL wrongly evaluates to `wL²/8` at
//! midspan and a constant-moment span collapses to `0`.
//!
//! The reconstruction instead uses **free-body equilibrium from node 1**
//! (sign convention: the internal force on the `+x` cut face equals minus
//! the sum of the external forces / moments acting on `[0, x]`). Stations
//! are evaluated at `[0, 0.25, 0.5, 0.75, 1.0]` and the EN 1993-1-1 check
//! is run at every station; the governing (largest) utilization is reported.

use crate::results::SpanLoads;

/// Span stations (ratios of the member length) evaluated by the member check.
pub const STATIONS: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

/// Internal forces at one span station, local member axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StationForces {
    /// Axial force `N` (N, signed).
    pub n_axial: f64,
    /// Bending moment about the local strong axis `My` (N·m).
    pub my: f64,
    /// Bending moment about the local weak axis `Mz` (N·m).
    pub mz: f64,
    /// Shear along local `y` `Vy` (N).
    pub vy: f64,
    /// Shear along local `z` `Vz` (N).
    pub vz: f64,
    /// Torsion `T` (N·m).
    pub t: f64,
}

/// Reconstructs the internal forces at ratio `a` of one member from its
/// element end-force block `end[0..12]` plus the span loads, by exact
/// free-body equilibrium from node 1.
///
/// `end` is the slice of the case's `beam_end_forces` for this beam
/// (`K·u − f_eq`, forces exerted *on* the element). Distributed
/// intensities `q(s)` are linear over `[0, L]`; the integrals
/// `∫₀ˣ q ds` and `∫₀ˣ (x−s) q ds` are exact. Concentrated transverse
/// loads strictly inside `[0, x)` contribute through their lever arm.
pub fn station_forces(end: &[f64], spans: &SpanLoads, length: f64, a: f64) -> StationForces {
    let x = a.clamp(0.0, 1.0) * length;

    // Distributed transverse intensities (N/m), linear from a=0 (q1) to a=1
    // (q2). Exact integrals over [0, x]:
    //   ∫₀ˣ q ds      = q1·x + (q2−q1)·x²/(2L)
    //   ∫₀ˣ (x−s) q ds = q1·x²/2 + (q2−q1)·x³/(6L)
    let (mut int_qx, mut int_qy, mut int_qz, mut int_xqy, mut int_xqz) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for &(qx1, qx2) in &spans.axial_trapezoids {
        int_qx += qx1 * x + (qx2 - qx1) * x * x / (2.0 * length);
    }
    for &(qy1, qy2, qz1, qz2) in &spans.trapezoids {
        int_qy += qy1 * x + (qy2 - qy1) * x * x / (2.0 * length);
        int_qz += qz1 * x + (qz2 - qz1) * x * x / (2.0 * length);
        int_xqy += qy1 * x * x / 2.0 + (qy2 - qy1) * x * x * x / (6.0 * length);
        int_xqz += qz1 * x * x / 2.0 + (qz2 - qz1) * x * x * x / (6.0 * length);
    }

    // Concentrated loads strictly inside [0, x).
    let (mut sum_fx, mut sum_fy, mut sum_fz, mut sum_xqy, mut sum_xqz) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let (mut sum_mx, mut sum_my, mut sum_mz) = (0.0, 0.0, 0.0);
    let tol = 1e-9 * length.max(1.0);
    for &(ap, fx) in &spans.axial_points {
        if ap * length < x - tol {
            sum_fx += fx;
        }
    }
    for &(ap, fy, fz) in &spans.points {
        let sp = ap * length;
        if sp < x - tol {
            sum_fy += fy;
            sum_fz += fz;
            sum_xqy += (x - sp) * fy;
            sum_xqz += (x - sp) * fz;
        }
    }
    for &(ap, mx, my, mz) in &spans.moment_points {
        if ap * length < x - tol {
            sum_mx += mx;
            sum_my += my;
            sum_mz += mz;
        }
    }

    StationForces {
        // MATH-03: axial free-body `N(x) = −(end[0] + ∫q_x + Σ F_x)`.
        n_axial: -(end[0] + int_qx + sum_fx),
        // My(x) = −(end[4] + x·end[2] + ∫₀ˣ (x−s) qz ds + Σ (x−s_p) Fz_p)
        my: -(end[4] + x * end[2] + int_xqz + sum_xqz + sum_my),
        mz: -(end[5] - x * end[1] - int_xqy - sum_xqy + sum_mz),
        vy: -(end[1] + int_qy + sum_fy),
        vz: -(end[2] + int_qz + sum_fz),
        t: -(end[3] + sum_mx),
    }
}

/// Internal forces at every [`STATIONS`] entry.
#[must_use]
pub fn member_stations(spans: &SpanLoads) -> Vec<f64> {
    const STEP_EPS: f64 = 1e-6;
    let mut ratios: Vec<f64> = STATIONS.to_vec();
    let mut push_r = |r: f64| {
        let c = r.clamp(0.0, 1.0);
        if c > STEP_EPS {
            ratios.push((c - STEP_EPS).max(0.0));
        }
        ratios.push(c);
        if c < 1.0 - STEP_EPS {
            ratios.push((c + STEP_EPS).min(1.0));
        }
    };
    for &(r, _, _) in &spans.points {
        push_r(r);
    }
    for &(r, _) in &spans.axial_points {
        push_r(r);
    }
    for &(r, _, _, _) in &spans.moment_points {
        push_r(r);
    }
    ratios.sort_by(f64::total_cmp);
    ratios.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    ratios
}

pub fn station_envelope(end: &[f64], spans: &SpanLoads, length: f64) -> Vec<(f64, StationForces)> {
    member_stations(spans)
        .into_iter()
        .map(|a| (a, station_forces(end, spans, length, a)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    /// MATH-02: fixed-fixed beam (`L = 6`, UDL `qz = -w`) — the free-body
    /// reconstruction must give `My(0) = My(L) = +wL²/12` (hogging at the
    /// supports) and `My(L/2) = -wL²/24` (sagging at midspan). The former
    /// linear interpolation of the raw end moments returned `wL²/8` at
    /// midspan; this test pins the corrected value.
    #[test]
    fn fixed_fixed_udl_matches_free_body_moments() {
        let l = 6.0;
        let w = 1000.0;
        let q = -w; // qz signed (downward)
        // Fixed ends (u = 0): end = -f_eq. f_eq (axis 2, UDL q):
        // [2]=qL/2, [4]=-qL²/12, [8]=qL/2, [10]=+qL²/12.
        let mut end = [0.0f64; 12];
        end[2] = -q * l / 2.0;
        end[4] = q * l * l / 12.0;
        end[8] = -q * l / 2.0;
        end[10] = -q * l * l / 12.0;
        let spans = SpanLoads {
            points: Vec::new(),
            trapezoids: vec![(0.0, 0.0, q, q)],
            ..Default::default()
        };
        let m0 = station_forces(&end, &spans, l, 0.0);
        let mmid = station_forces(&end, &spans, l, 0.5);
        let m1 = station_forces(&end, &spans, l, 1.0);
        assert_relative_eq!(m0.my, w * l * l / 12.0, epsilon = 1e-9);
        assert_relative_eq!(m1.my, w * l * l / 12.0, epsilon = 1e-9);
        assert_relative_eq!(mmid.my, -w * l * l / 24.0, epsilon = 1e-9);
    }

    /// MATH-02: pure-moment span (`end[4] = -M0`, `end[10] = +M0`, no
    /// transverse load) — the internal moment is constant `= M0` everywhere.
    /// The former linear interpolation collapsed this to `0` at midspan.
    #[test]
    fn pure_moment_span_is_constant() {
        let m0 = 1234.0;
        let mut end = [0.0f64; 12];
        end[4] = -m0;
        end[10] = m0;
        let spans = SpanLoads::default();
        for &a in &[0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0] {
            let f = station_forces(&end, &spans, 3.0, a);
            assert_relative_eq!(f.my, m0, epsilon = 1e-9);
        }
    }

    /// MATH-02: simply-supported beam under UDL — reactions `end[2]=end[8]`
    /// carry the support shear, giving `My(L/2) = -wL²/8` (sagging negative
    /// in the free-body sign convention).
    #[test]
    fn simply_supported_udl_midspan_is_wl2_over_8() {
        let l = 1.0;
        let w = 2.0;
        let q = -w;
        let mut end = [0.0f64; 12];
        end[2] = -q * l / 2.0;
        end[8] = -q * l / 2.0;
        let spans = SpanLoads {
            points: Vec::new(),
            trapezoids: vec![(0.0, 0.0, q, q)],
            ..Default::default()
        };
        let f = station_forces(&end, &spans, l, 0.5);
        assert_relative_eq!(f.my, -w * l * l / 8.0, epsilon = 1e-12);
    }

    /// MATH-03: a transverse point load `Fy = 10 kN, Fz = 0` must produce
    /// `Vy != 0` and `Vz == 0` (the former code mixed `fy` into `Vz`).
    #[test]
    fn point_load_shear_stays_in_its_plane() {
        let spans = SpanLoads {
            points: vec![(0.5, 10_000.0, 0.0)],
            ..Default::default()
        };
        // Station right of the load: the full 10 kN is carried by Vy.
        let f = station_forces(&[0.0; 12], &spans, 2.0, 0.75);
        assert_relative_eq!(f.vy, -10_000.0, epsilon = 1e-9);
        assert_relative_eq!(f.vz, 0.0, epsilon = 1e-12);
    }

    /// MATH-03: torsion is the exact free-body `T = -end[3]` (the former
    /// `|T|max * signum(end[3])` lost the sign when `end[3] == 0`).
    #[test]
    fn torsion_free_body_uses_end3_only() {
        let mut end = [0.0f64; 12];
        end[9] = 7.0; // node-2 torque, node-1 reaction zero
        let f0 = station_forces(&end, &SpanLoads::default(), 2.0, 0.5);
        assert_relative_eq!(f0.t, 0.0, epsilon = 1e-12);
        end[3] = 5.0;
        let f1 = station_forces(&end, &SpanLoads::default(), 2.0, 0.5);
        assert_relative_eq!(f1.t, -5.0, epsilon = 1e-12);
    }

    /// MATH-03: an axial point load feeds `N(x)`.
    #[test]
    fn axial_point_load_feeds_n() {
        let spans = SpanLoads {
            axial_points: vec![(0.5, 3_000.0)],
            ..Default::default()
        };
        let f = station_forces(&[0.0; 12], &spans, 2.0, 0.75);
        assert_relative_eq!(f.n_axial, -3_000.0, epsilon = 1e-9);
    }
}
