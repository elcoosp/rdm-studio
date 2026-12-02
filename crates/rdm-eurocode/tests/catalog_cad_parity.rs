//! Gate G5: Cross-module differential parity between `rdm-cad` (Green polygon integrals)
//! and `rdm-eurocode` (closed-form analytical formulas).

use proptest::prelude::*;

const REL_PARITY_TOL: f64 = 1e-12;
const SCALE_FLOOR: f64 = 1e-15;
const MIN_H_M: f64 = 0.15;
const MAX_H_M: f64 = 0.60;
const MIN_B_M: f64 = 0.08;
const MAX_B_M: f64 = 0.35;
const MIN_TW_M: f64 = 0.005;
const MAX_TW_M: f64 = 0.020;
const MIN_TF_M: f64 = 0.008;
const MAX_TF_M: f64 = 0.030;

fn assert_rel_close(name: &str, va: f64, vb: f64) {
    let scale = va.abs().max(vb.abs()).max(SCALE_FLOOR);
    assert!(
        REL_PARITY_TOL * scale >= (va - vb).abs(),
        "parity mismatch on {name}: cad={va} vs eurocode={vb}"
    );
}

proptest! {
    // oracle: Gate G5 — rdm_cad::welded_sections::WeldedISection (Green theorem) vs rdm_eurocode::custom_section::welded_i.
    #[test]
    fn prop_cad_green_theorem_vs_eurocode_welded_i_parity(
        h in MIN_H_M..MAX_H_M,
        b in MIN_B_M..MAX_B_M,
        tw in MIN_TW_M..MAX_TW_M,
        tf in MIN_TF_M..MAX_TF_M,
    ) {
        let outline = rdm_cad::welded_sections::WeldedISection { h, b, tw, tf }.outline();
        let (area, _cx, _cy, iy, iz, _ixy) = rdm_cad::polygon_math::polygon_properties(&outline, &[]).expect("polygon_properties");
        let ec_i = rdm_eurocode::custom_section::welded_i(h - 2.0 * tf, b, tw, tf);
        assert_rel_close("area", area, ec_i.a);
        assert_rel_close("iy", iy, ec_i.iy);
        assert_rel_close("iz", iz, ec_i.iz);
    }
}
