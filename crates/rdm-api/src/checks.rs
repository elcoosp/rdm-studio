//! Normative multi-material checks domain (M18.02): the EC2/EC5/EC3/EC9
//! single-member check dispatcher returning `CalcTraceNode` trees.
//! Extracted from `bindings/rdm-wasm/src/lib.rs`.

use crate::support::{ApiFault, ApiResult};

/// v2.0.0: multi-material normative check dispatcher — `kind` selects
/// `ec2_beam` (concrete flexure+shear), `ec5_timber`, `ec3_joint`,
/// `ec3_fire` or `ec9_aluminium`; every result is a `CalcTraceNode` tree.
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed payloads.
#[allow(clippy::too_many_lines)]
pub fn multi_material_check(
    kind: &str,
    params_json: &str,
) -> ApiResult<Vec<rdm_eurocode::CalcTraceNode>> {
    let params: serde_json::Value = serde_json::from_str(params_json)
        .map_err(|e| ApiFault::invalid_model(format!("bad params: {e}")))?;
    // R5-ratified (the unwrap_or sites below): every check parameter
    // (concrete/timber class, load duration, service class, fire rating
    // minutes, alloy, numeric fields) is an OPTIONAL user input carrying a
    // code-standard default (C30, C24, MediumTerm, service class 1, 60 min,
    // 6082-T6, …). Absent → default is the documented contract (rule 2),
    // not physics fabrication.
    let p = |field: &str, default: f64| -> f64 { params[field].as_f64().unwrap_or(default) };
    let trace: Vec<rdm_eurocode::CalcTraceNode> = match kind {
        "ec2_beam" => {
            use rdm_eurocode::{ConcreteClass, ec2_flexure_as, ec2_shear};
            let class = match params["class"].as_str().unwrap_or("C30") {
                "C25" => ConcreteClass::C25,
                "C30" => ConcreteClass::C30,
                "C35" => ConcreteClass::C35,
                "C40" => ConcreteClass::C40,
                "C45" => ConcreteClass::C45,
                _ => ConcreteClass::C50,
            };
            let mut nodes = ec2_flexure_as(
                p("m_ed", 0.0),
                p("effective_depth", 0.45),
                p("width", 0.25),
                class,
                p("fyk_steel", 500e6),
            );
            nodes.extend(ec2_shear(
                p("v_ed", 0.0),
                p("width", 0.25),
                p("effective_depth", 0.45),
                class,
                p("as_tension", 1.0e-3),
                p("asw_per_s", 1.0e-3),
                p("fywd", 500e6),
            ));
            nodes
        }
        "ec5_timber" => {
            use rdm_eurocode::{LoadDuration, TimberProduct, ec5_timber_bending};
            let product = match params["product"].as_str().unwrap_or("C24") {
                "GL24h" => TimberProduct::Gl24h,
                "GL28h" => TimberProduct::Gl28h,
                _ => TimberProduct::C24,
            };
            let duration = match params["load_duration"].as_str().unwrap_or("MediumTerm") {
                "Permanent" => LoadDuration::Permanent,
                "ShortTerm" => LoadDuration::ShortTerm,
                _ => LoadDuration::MediumTerm,
            };
            ec5_timber_bending(
                p("m_ed", 0.0),
                p("wel", 1.0e-4),
                product,
                params["service_class"].as_u64().unwrap_or(1) as u8,
                duration,
                p("kdef", 0.8),
            )
        }
        "ec3_joint" => {
            use rdm_eurocode::{ec3_fillet_weld, ec3_joint_bolt_shear};
            let mut nodes = ec3_joint_bolt_shear(
                p("n_bolts", 4.0),
                p("bolt_area", 2.01e-4),
                p("fub", 800e6),
                p("v_ed", 0.0),
            );
            nodes.extend(ec3_fillet_weld(
                p("throat_a", 0.004),
                p("weld_length", 0.1),
                p("fu", 360e6),
                p("beta_w", 0.8),
                p("weld_force", 0.0),
            ));
            nodes
        }
        "ec3_fire" => {
            use rdm_eurocode::ec3_fire_check;
            ec3_fire_check(
                p("utilization_mu0", 0.55),
                params["rating_minutes"].as_u64().unwrap_or(60) as u32,
                p("section_temperature", 480.0),
            )
        }
        "ec9_aluminium" => {
            use rdm_eurocode::{AluminiumAlloy, ec9_aluminium_check};
            let alloy = match params["alloy"].as_str().unwrap_or("6082-T6") {
                "6061-T6" => AluminiumAlloy::Alloy6061T6,
                _ => AluminiumAlloy::Alloy6082T6,
            };
            ec9_aluminium_check(p("n_ed", 0.0), p("area", 1.0e-3), alloy, p("chi", 0.7))
        }
        _ => {
            return Err(ApiFault::invalid_model(format!(
                "unknown multi-material kind {kind}"
            )));
        }
    };
    Ok(trace)
}
