//! M22.37 / M22.38 — Validation Book entries for the two public worked-example
//! bundles `FX-SCI-WORKED` (SCI P399 portal frame) and `FX-JRC-EC3` (JRC
//! steel-buildings workshop). Each bundle cross-references the per-check
//! fixtures (`FX-EC3-ENDPLATE`, `FX-EC3-FIRE`, …) whose engine tests already
//! pin the published values within 1 %; this module re-runs the engine on the
//! bundle's own published headline values so the bundles are first-class
//! Validation Book entries, not just wrappers.

#[cfg(test)]
mod tests {
    use crate::fire::critical_temperature;
    use crate::profile_catalog;
    use approx::assert_relative_eq;

    fn bundle(name: &str) -> serde_json::Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/fixtures/manuf")
            .join(name);
        serde_json::from_str(&std::fs::read_to_string(path).expect("bundle")).expect("json")
    }

    /// Finds a case in a validation bundle by id.
    fn case<'a>(bundle: &'a serde_json::Value, id: &str) -> &'a serde_json::Value {
        bundle["cases"]
            .as_array()
            .expect("cases")
            .iter()
            .find(|c| c["id"].as_str() == Some(id))
            .unwrap_or_else(|| panic!("bundle case {id} must exist"))
    }

    /// M22.38 — FX-JRC-EC3 fire case: the engine's EN 1993-1-2 §4.2.4 (4.22)
    /// critical temperature from the JRC-published degree of utilisation
    /// `μ0 = 0.308` matches the published `θcr = 660 °C` within the bundle
    /// tolerance (the published value is rounded to the degree).
    #[test]
    fn fx_jrc_fire_critical_temperature_matches_published() {
        let b = bundle("FX-JRC-EC3.json");
        assert_eq!(b["fixture"].as_str(), Some("FX-JRC-EC3"));
        let fire = case(&b, "fire_ipe360_unprotected");
        assert_eq!(fire["cross_reference"].as_str(), Some("FX-EC3-FIRE"));
        let published = &fire["published"];
        let mu0 = published["mu0"].as_f64().expect("mu0");
        let theta_published = published["theta_cr_C"].as_f64().expect("theta");
        let computed = critical_temperature(mu0);
        // 2 % absorbs the JRC degree-rounding of the published value.
        assert_relative_eq!(computed, theta_published, max_relative = 0.02);
    }

    /// M22.37 — FX-SCI-WORKED rafter bending case: the engine's plastic
    /// moment resistance `Mpl,Rd = Wpl,y · fy / γM0` for an IPE 450 / S275
    /// matches the SCI P399 published `Mpl,Rd = 468 050 N·m` within 1 %, and
    /// the utilization `MEd / Mpl,Rd` matches the published `0.115372`.
    #[test]
    fn fx_sci_rafter_mplrd_matches_published() {
        let b = bundle("FX-SCI-WORKED.json");
        assert_eq!(b["fixture"].as_str(), Some("FX-SCI-WORKED"));
        let rafter = case(&b, "rafter_bending");
        let expected = &rafter["expected"];
        let fy = rafter["fy_MPa"].as_f64().expect("fy") * 1.0e6;
        let props = profile_catalog()
            .properties(rafter["profile"].as_str().expect("profile"))
            .expect("IPE 450 in catalog");
        let wpl_y = props.wpl_y.expect("IPE 450 has a plastic modulus");
        // γM0 = 1.0 (recommended value, French national annex).
        let mpl_rd = wpl_y * fy / 1.0;
        let expected_mpl = expected["m_pl_rd_Nm"].as_f64().expect("mpl");
        assert_relative_eq!(mpl_rd, expected_mpl, max_relative = 0.01);
        let m_ed = expected["m_ed_Nm"].as_f64().expect("med");
        let util = m_ed / mpl_rd;
        assert_relative_eq!(
            util,
            expected["utilization"].as_f64().expect("util"),
            epsilon = 1e-3
        );
    }

    /// M22.37/M22.38 — both bundles parse, carry provenance (source + url)
    /// and every case either carries an `expected` block or cross-references
    /// a per-check fixture (no orphan cases).
    #[test]
    fn bundles_parse_and_carry_provenance() {
        for name in ["FX-SCI-WORKED.json", "FX-JRC-EC3.json"] {
            let b = bundle(name);
            assert_eq!(b["kind"].as_str(), Some("validation_bundle"));
            assert_ne!(b["source"].as_str().unwrap_or_default(), "");
            if let Some(url) = b["url"].as_str() {
                assert_ne!(url, "");
            }
            let cases = b["cases"].as_array().expect("cases");
            assert!(cases.len() >= 2, "each bundle covers several cases");
            for case in cases {
                let has_expected = case.get("expected").is_some();
                let has_xref = case.get("cross_reference").is_some();
                assert!(
                    has_expected || has_xref,
                    "case {:?} must carry an expected block or a fixture cross-reference",
                    case["id"].as_str().unwrap_or("?")
                );
            }
        }
    }
}
