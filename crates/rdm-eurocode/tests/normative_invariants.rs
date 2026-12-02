//! Gate G3: Formula-independent mechanical invariants (docs/INVARIANTS.md).

use proptest::prelude::*;
use rdm_eurocode::en1993::{
    BucklingCurve, MemberCheckInput, euler_critical_force, flexural_buckling_chi, lambda_bar,
    lateral_torsional_buckling, member_check, shear_area_major, shear_area_minor,
};
use rdm_eurocode::{MaterialCatalog, ProfileCatalog};
use rdm_model::NationalAnnex;

const AREA_TOL_M2: f64 = 1e-12;
const MODULUS_TOL_M3: f64 = 1e-12;
const ZERO_DEMAND_TOL: f64 = 1e-15;
const CHI_MONOTONICITY_TOL: f64 = 1e-12;
const MOMENT_TOL_NM: f64 = 1e-9;
const UTILIZATION_TOL: f64 = 1e-12;
const TEST_MEMBER_LENGTH_M: f64 = 4.0;
const DEMAND_MEMBER_LENGTH_M: f64 = 5.0;
const MIN_SPAN_M: f64 = 1.0;
const MAX_SPAN_M: f64 = 8.0;
const MIN_DELTA_SPAN_M: f64 = 0.1;
const MAX_DELTA_SPAN_M: f64 = 6.0;
const MAX_AXIAL_N: f64 = 200_000.0;
const MAX_DELTA_AXIAL_N: f64 = 150_000.0;
const MAX_MOMENT_NM: f64 = 25_000.0;
const MAX_DELTA_MOMENT_NM: f64 = 20_000.0;

fn load_catalogs() -> (ProfileCatalog, MaterialCatalog) {
    let profiles = ProfileCatalog::parse_catalog_strs(
        include_str!("../data/en10365_profiles.json"),
        include_str!("../data/en10210_hollow.json"),
        include_str!("../data/en10056_angles.json"),
    )
    .expect("profiles");
    let materials = MaterialCatalog::parse_str(include_str!("../data/en10025_materials.json"))
        .expect("materials");
    (profiles, materials)
}

// oracle: docs/INVARIANTS.md 2.1 & 3.1
#[test]
fn catalog_sections_satisfy_area_modulus_ordering_and_zero_demand_identity() {
    let (profiles, materials) = load_catalogs();
    let steel = materials
        .properties(materials.designations()[0])
        .expect("steel");

    for name in profiles.designations() {
        let p = profiles.properties(name).expect("props");
        assert!(p.a.gt(&0.0), "{name}: A not positive");
        if let Some(wpl) = p.wpl_y {
            assert!(wpl + MODULUS_TOL_M3 >= p.wel_y, "{name}: Wely exceeds Wply");
        }
        if let Some(wpl) = p.wpl_z {
            assert!(wpl + MODULUS_TOL_M3 >= p.wel_z, "{name}: Welz exceeds Wplz");
        }
        if let Ok(av_y) = shear_area_major(&p) {
            assert!(
                av_y.gt(&0.0) && p.a + AREA_TOL_M2 >= av_y,
                "{name}: invalid Av_y"
            );
        }
        if let Ok(av_z) = shear_area_minor(&p) {
            assert!(
                av_z.gt(&0.0) && p.a + AREA_TOL_M2 >= av_z,
                "{name}: invalid Av_z"
            );
        }
        if let Ok(res) = member_check(MemberCheckInput {
            beam_id: 1,
            length: TEST_MEMBER_LENGTH_M,
            k_buckling: (1.0, 1.0),
            section: &p,
            material: &steel,
            forces: (0.0, 0.0, 0.0, 0.0, 0.0),
            moment_ratio_psi: 1.0,
            national_annex: NationalAnnex::EN,
            combination: "ZERO".to_owned(),
        }) {
            for (check_name, eta) in res.utilizations {
                assert!(
                    ZERO_DEMAND_TOL >= eta.abs(),
                    "{name}: eta({check_name}) != 0: {eta}"
                );
            }
        }
    }
}

proptest! {
    // oracle: docs/INVARIANTS.md 3.3
    #[test]
    fn prop_buckling_resistance_decreases_monotonically_with_length(
        l1 in MIN_SPAN_M..MAX_SPAN_M,
        dl in MIN_DELTA_SPAN_M..MAX_DELTA_SPAN_M,
    ) {
        let (profiles, materials) = load_catalogs();
        let ipe200 = profiles.properties("IPE 200").expect("IPE 200");
        let steel = materials.properties(materials.designations()[0]).expect("steel");
        let l2 = l1 + dl;

        let ncr1 = euler_critical_force(steel.e, ipe200.iz, l1);
        let ncr2 = euler_critical_force(steel.e, ipe200.iz, l2);
        let lam1 = lambda_bar(ipe200.a, steel.fy, ncr1);
        let lam2 = lambda_bar(ipe200.a, steel.fy, ncr2);
        let chi1 = flexural_buckling_chi(BucklingCurve::B, lam1);
        let chi2 = flexural_buckling_chi(BucklingCurve::B, lam2);
        prop_assert!(chi1 >= chi2 - CHI_MONOTONICITY_TOL, "chi1={chi1} vs chi2={chi2}");

        let ltb1 = lateral_torsional_buckling(&ipe200, &steel, l1, 1.0).expect("ltb1").expect("some");
        let ltb2 = lateral_torsional_buckling(&ipe200, &steel, l2, 1.0).expect("ltb2").expect("some");
        prop_assert!(ltb1.m_b_rd >= ltb2.m_b_rd - MOMENT_TOL_NM, "Mb1={} vs Mb2={}", ltb1.m_b_rd, ltb2.m_b_rd);
    }

    // oracle: docs/INVARIANTS.md 3.2
    #[test]
    fn prop_utilization_is_monotone_in_demands(
        n1 in 0.0_f64..MAX_AXIAL_N,
        dn in 0.0_f64..MAX_DELTA_AXIAL_N,
        m1 in 0.0_f64..MAX_MOMENT_NM,
        dm in 0.0_f64..MAX_DELTA_MOMENT_NM,
    ) {
        let (profiles, materials) = load_catalogs();
        let ipe240 = profiles.properties("IPE 240").expect("IPE 240");
        let steel = materials.properties(materials.designations()[0]).expect("steel");

        let max_eta = |n: f64, m: f64| -> f64 {
            member_check(MemberCheckInput {
                beam_id: 1,
                length: DEMAND_MEMBER_LENGTH_M,
                k_buckling: (1.0, 1.0),
                section: &ipe240,
                material: &steel,
                forces: (-n, m, 0.0, 0.0, 0.0),
                moment_ratio_psi: 1.0,
                national_annex: NationalAnnex::EN,
                combination: "ULS".to_owned(),
            })
            .expect("member_check")
            .utilizations
            .into_iter()
            .map(|(_, u)| u)
            .fold(0.0_f64, f64::max)
        };

        let u_base = max_eta(n1, m1);
        let u_higher = max_eta(n1 + dn, m1 + dm);
        prop_assert!(u_higher >= u_base - UTILIZATION_TOL, "u_higher={u_higher} vs u_base={u_base}");
    }
}
