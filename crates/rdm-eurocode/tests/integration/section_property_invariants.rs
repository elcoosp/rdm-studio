//! Gate G3: cross-section tensor & scaling invariants (docs/INVARIANTS.md §2).
//!
//! Formula-independent properties of the exact composite-section mechanics
//! (`rdm-cad::sections::compute_composite_section`) and the parametric
//! sections (`rdm-eurocode::custom_section`):
//!
//! - principal-inertia trace / determinant invariants (§2.2),
//! - tensor covariance under rigid rotation (§2.4): eigenvalues invariant,
//!   the principal angle shifts by the rotation angle (mod pi),
//! - mirror symmetry: `Iyz == 0` for sections symmetric about an axis (§2.5),
//! - homogeneous geometric scaling `A ∝ λ², W ∝ λ³, I, It ∝ λ⁴, Iw ∝ λ⁶` (§2.3),
//! - shear-area and modulus ordering `0 < Av <= A`, `Wel <= Wpl` (§2.1).

use proptest::prelude::*;
use rdm_cad::sections::compute_composite_section;
use rdm_eurocode::custom_section::{rectangular_hollow, solid_rect, welded_i};
use rdm_model::{CompositeElement, CompositeElementKind, CompositeSectionDef, SteelGrade};

const TENSOR_TOL: f64 = 1e-12;

/// Horizontal plate helper (length along y, thickness along z).
fn plate(length: f64, thickness: f64, off_y: f64, off_z: f64, theta_rad: f64) -> CompositeElement {
    CompositeElement {
        kind: CompositeElementKind::Plate { length, thickness },
        dy: off_y,
        dz: off_z,
        theta: theta_rad,
        mirror_y: false,
        mirror_z: false,
    }
}

/// Probe section: two flange plates + a web plate, with the middle flange
/// offset by `(off_y, off_z)` (breaking the symmetry so `Iyz != 0`). `theta_rad` is
/// applied as a RIGID rotation: every element offset is rotated about the
/// origin and every element carries the same `theta_rad`.
fn probe_def(
    width_b: f64,
    thick_t: f64,
    off_y: f64,
    off_z: f64,
    theta_rad: f64,
) -> CompositeSectionDef {
    let (sin_t, cos_t) = theta_rad.sin_cos();
    let rotate = |x: f64, z: f64| (x * cos_t - z * sin_t, x * sin_t + z * cos_t);
    let c0 = (width_b - thick_t) / 2.0;
    let (dy_r, dz_r) = rotate(off_y, -c0 + off_z);
    let (dy_t, dz_t) = rotate(0.0, c0);
    let (dy_b, dz_b) = rotate(0.0, -c0);
    CompositeSectionDef {
        name: "rotation-probe".to_owned(),
        grade: SteelGrade::S235,
        elements: vec![
            plate(width_b, thick_t, dy_t, dz_t, theta_rad),
            plate(width_b, thick_t, dy_r, dz_r, theta_rad),
            plate(thick_t, width_b - 2.0 * thick_t, dy_b, dz_b, theta_rad),
        ],
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// §2.2: trace invariant `Iu + Iv == Iy + Iz` and determinant invariant
    /// `Iu * Iv == Iy * Iz - Iyz^2` hold for any section.
    // oracle: docs/INVARIANTS.md §2.2 — eigenvalues of the 2x2 inertia tensor (trace & determinant invariants)
    #[test]
    fn prop_principal_inertia_trace_and_determinant(
        width_b in 0.06_f64..0.4,
        thick_t in 0.006_f64..0.03,
        off_y in -0.15_f64..0.15,
        off_z in -0.15_f64..0.15,
        theta_rad in 0.0_f64..std::f64::consts::PI,
    ) {
        let def = probe_def(width_b, thick_t, off_y, off_z, theta_rad);
        let sect = compute_composite_section(&def).expect("composite section");
        // Trace: the sum of the eigenvalues is the trace of the tensor.
        prop_assert!(
            (sect.iu + sect.iv - (sect.iy + sect.iz)).abs() < TENSOR_TOL * (1.0 + sect.iy),
            "trace: iu+iv={} iy+iz={}",
            sect.iu + sect.iv,
            sect.iy + sect.iz
        );
        // Determinant: the product of the eigenvalues is the determinant.
        let det_tensor = sect.iy * sect.iz - sect.iyz * sect.iyz;
        prop_assert!(
            (sect.iu * sect.iv - det_tensor).abs() < TENSOR_TOL * (1.0 + det_tensor.abs()),
            "det: iu*iv={} iy*iz-iyz^2={}",
            sect.iu * sect.iv,
            det_tensor
        );
        // Eigenvalue ordering and positivity.
        prop_assert!(sect.iu >= sect.iv && sect.iv > 0.0);
    }

    /// §2.4: tensor covariance under rigid rotation — rotating the whole
    /// section leaves the principal moments unchanged and shifts the
    /// principal angle by exactly the rotation (mod pi, so the composition
    /// rotate(theta1) o rotate(theta2) == rotate(theta1 + theta2) holds).
    // oracle: docs/INVARIANTS.md §2.4 — eigenvectors rotate covariantly with the tensor (rotate(theta1) o rotate(theta2) == rotate(theta1+theta2))
    #[test]
    fn prop_tensor_covariance_under_rotation(
        width_b in 0.06_f64..0.4,
        thick_t in 0.006_f64..0.03,
        off_y in 0.03_f64..0.12,
        theta1 in -std::f64::consts::PI..std::f64::consts::PI,
        theta2 in -std::f64::consts::PI..std::f64::consts::PI,
    ) {
        // off_y bounded away from zero: the probe stays asymmetric so the
        // principal angle is unique modulo pi.
        let sect_base = compute_composite_section(&probe_def(width_b, thick_t, off_y, 0.0, 0.0))
            .expect("base section");
        let sect_rot1 = compute_composite_section(&probe_def(width_b, thick_t, off_y, 0.0, theta1))
            .expect("section rotated by theta1");
        let sect_rot12 = compute_composite_section(&probe_def(width_b, thick_t, off_y, 0.0, theta1 + theta2))
            .expect("section rotated by theta1+theta2");

        // Eigenvalues are invariant under any rigid rotation.
        let scale = 1.0 + sect_base.iu;
        prop_assert!((sect_rot1.iu - sect_base.iu).abs() < TENSOR_TOL * scale);
        prop_assert!((sect_rot1.iv - sect_base.iv).abs() < TENSOR_TOL * scale);
        // The angle composition property holds for the double rotation too.
        let scale12 = 1.0 + sect_rot12.iu;
        prop_assert!((sect_rot12.iu - sect_base.iu).abs() < TENSOR_TOL * scale12);
        prop_assert!((sect_rot12.iv - sect_base.iv).abs() < TENSOR_TOL * scale12);

        // The principal angle shifts by the rotation modulo pi (the
        // composition property rotate(t1) o rotate(t2) == rotate(t1 + t2)).
        let shift = sect_rot12.alpha_rad - sect_base.alpha_rad;
        let delta_angle = (shift - (theta1 + theta2)).rem_euclid(std::f64::consts::PI);
        prop_assert!(
            delta_angle.min(std::f64::consts::PI - delta_angle) < 1e-9,
            "alpha shift {shift} vs theta1+theta2 {} (delta {delta_angle})",
            theta1 + theta2
        );
    }

    /// §2.5 + §2.1: a section symmetric about an axis has `Iyz == 0`, and
    /// every composite section satisfies `0 < Av <= A` and `Wel <= Wpl`.
    // oracle: docs/INVARIANTS.md §2.5 & §2.1 — product of inertia vanishes on symmetry axes; shear area bounded by the gross area
    #[test]
    fn prop_mirror_symmetry_and_modulus_ordering(
        width_b in 0.08_f64..0.4,
        height_h in 0.1_f64..0.6,
        web_tw in 0.005_f64..0.02,
        flg_tf in 0.008_f64..0.03,
    ) {
        let web_h1 = height_h - 2.0 * flg_tf;
        prop_assume!(web_h1 > 2.0 * web_tw);
        let def = CompositeSectionDef {
            name: "welded-i-symmetric".to_owned(),
            grade: SteelGrade::S235,
            elements: vec![
                plate(width_b, flg_tf, 0.0, (height_h - flg_tf) / 2.0, 0.0),
                plate(width_b, flg_tf, 0.0, -(height_h - flg_tf) / 2.0, 0.0),
                plate(web_tw, web_h1, 0.0, 0.0, 0.0),
            ],
        };
        let sect = compute_composite_section(&def).expect("composite section");
        prop_assert!(sect.iyz.abs() < TENSOR_TOL, "iyz={} on a doubly symmetric section", sect.iyz);
        prop_assert!(sect.a > 0.0);
        prop_assert!(sect.a_vy > 0.0 && sect.a_vy <= sect.a + TENSOR_TOL, "Av,y={} vs A={}", sect.a_vy, sect.a);
        prop_assert!(sect.a_vz > 0.0 && sect.a_vz <= sect.a + TENSOR_TOL, "Av,z={} vs A={}", sect.a_vz, sect.a);
        prop_assert!(sect.wpl_y + TENSOR_TOL >= sect.wel_y, "Wel,y={} exceeds Wpl,y={}", sect.wel_y, sect.wpl_y);
        prop_assert!(sect.wpl_z + TENSOR_TOL >= sect.wel_z, "Wel,z={} exceeds Wpl,z={}", sect.wel_z, sect.wpl_z);
    }

    /// §2.3: homogeneous geometric scaling — scaling all linear dimensions
    /// of a parametric section by `scale_lam > 0` scales `A ∝ scale_lam^2`,
    /// `W ∝ scale_lam^3`, `I, It ∝ scale_lam^4` and `Iw ∝ scale_lam^6`.
    // oracle: docs/INVARIANTS.md §2.3 — dimensional homogeneity of the section integrals
    #[test]
    fn prop_geometric_scaling_laws(
        height_h in 0.15_f64..0.6,
        width_b in 0.06_f64..0.3,
        web_tw in 0.005_f64..0.02,
        flg_tf in 0.008_f64..0.025,
        scale_lam in 0.5_f64..2.0,
    ) {
        let web_h1 = (height_h - 2.0 * flg_tf).max(flg_tf);
        let base = welded_i(web_h1, width_b, web_tw, flg_tf);
        let scaled = welded_i(web_h1 * scale_lam, width_b * scale_lam, web_tw * scale_lam, flg_tf * scale_lam);

        let scaling_tol = 1e-12;
        prop_assert!((scaled.a - base.a * scale_lam.powi(2)).abs() < scaling_tol * (1.0 + base.a));
        prop_assert!((scaled.iy - base.iy * scale_lam.powi(4)).abs() < scaling_tol * (1.0 + base.iy));
        prop_assert!((scaled.iz - base.iz * scale_lam.powi(4)).abs() < scaling_tol * (1.0 + base.iz));
        prop_assert!((scaled.it - base.it * scale_lam.powi(4)).abs() < scaling_tol * (1.0 + base.it));
        prop_assert!((scaled.wel_y - base.wel_y * scale_lam.powi(3)).abs() < scaling_tol * (1.0 + base.wel_y));
        let (wpl_base, wpl_scaled) = (base.wpl_y.expect("wpl"), scaled.wpl_y.expect("wpl"));
        prop_assert!((wpl_scaled - wpl_base * scale_lam.powi(3)).abs() < scaling_tol * (1.0 + wpl_base));
        let (iw_base, iw_scaled) = (base.iw.expect("iw"), scaled.iw.expect("iw"));
        prop_assert!((iw_scaled - iw_base * scale_lam.powi(6)).abs() < scaling_tol * (1.0 + iw_base));

        // The same scaling law holds for the hollow and solid generators.
        let hollow_base = rectangular_hollow(height_h, width_b, web_tw);
        let hollow_scaled = rectangular_hollow(height_h * scale_lam, width_b * scale_lam, web_tw * scale_lam);
        prop_assert!((hollow_scaled.a - hollow_base.a * scale_lam.powi(2)).abs() < scaling_tol * (1.0 + hollow_base.a));
        prop_assert!((hollow_scaled.iy - hollow_base.iy * scale_lam.powi(4)).abs() < scaling_tol * (1.0 + hollow_base.iy));
        let rect_base = solid_rect(height_h, width_b);
        let rect_scaled = solid_rect(height_h * scale_lam, width_b * scale_lam);
        prop_assert!((rect_scaled.a - rect_base.a * scale_lam.powi(2)).abs() < scaling_tol * (1.0 + rect_base.a));
    }
}
