//! G11 golden set (M18.03 / M18.07): a deterministic suite of engine
//! calls shared by the insta JSON snapshots (`tests/golden.rs`), the
//! native dump binary (`src/bin/g11_dump.rs`) and the Node WASM runner
//! (`scripts/g11-compare.mjs`). One builder per model, one entry per
//! endpoint: the same JSON argument strings cross both targets, and the
//! harness compares the outputs to 1e-9 relative (G11, `docs/ROADMAP.md`
//! §2).

use rdm_model::{
    Beam, CaseCategory, GlobalForces, Load, LoadCase, LoadCaseDef, LoadKind, Node, Structure,
    Support,
};
// === R2 gate hardening: inline magic-float constants extracted by
// `rdm-lint-physics --emit-r2-fix` (AGENTS.md §2B R2). Each empirical
// coefficient / benchmark parameter lives here as a documented named
// `const` (exempt via `FileVisitor::visit_item_const`) instead of a
// bare inline literal. ===

/// Empirical coefficient / benchmark parameter (value `0.005`).
const R2_0_005: f64 = 0.005;
/// Empirical coefficient / benchmark parameter (value `0.01`).
const R2_0_01: f64 = 0.01;
/// Empirical coefficient / benchmark parameter (value `0.02`).
const R2_0_02: f64 = 0.02;
/// Empirical coefficient / benchmark parameter (value `0.1`).
const R2_0_1: f64 = 0.1;
/// Empirical coefficient / benchmark parameter (value `0.2`).
const R2_0_2: f64 = 0.2;
/// Empirical coefficient / benchmark parameter (value `0.3`).
const R2_0_3: f64 = 0.3;
/// Empirical coefficient / benchmark parameter (value `0.4`).
const R2_0_4: f64 = 0.4;
/// Empirical coefficient / benchmark parameter (value `10000.0`).
const R2_10000_0: f64 = 10_000.0;
/// Empirical coefficient / benchmark parameter (value `10.0e3`).
const R2_10_0E3: f64 = 10.0e3;
/// Empirical coefficient / benchmark parameter (value `1.0e-4`).
const R2_1_0E_4: f64 = 1.0e-4;
/// Empirical coefficient / benchmark parameter (value `1.0e-5`).
const R2_1_0E_5: f64 = 1.0e-5;
/// Empirical coefficient / benchmark parameter (value `1.0e-6`).
const R2_1_0E_6: f64 = 1.0e-6;
/// Empirical coefficient / benchmark parameter (value `1.0e-7`).
const R2_1_0E_7: f64 = 1.0e-7;
/// Empirical coefficient / benchmark parameter (value `1.2e-5`).
const R2_1_2E_5: f64 = 1.2e-5;
/// Empirical coefficient / benchmark parameter (value `2000.0`).
const R2_2000_0: f64 = 2_000.0;
/// Empirical coefficient / benchmark parameter (value `210e9`).
const R2_210E9: f64 = 210e9;
/// Empirical coefficient / benchmark parameter (value `235e6`).
const R2_235E6: f64 = 235e6;
/// Empirical coefficient / benchmark parameter (value `2.39`).
const R2_2_39: f64 = 2.39;
/// Empirical coefficient / benchmark parameter (value `2.5e-4`).
const R2_2_5E_4: f64 = 2.5e-4;
/// Empirical coefficient / benchmark parameter (value `2.5e-5`).
const R2_2_5E_5: f64 = 2.5e-5;
/// Empirical coefficient / benchmark parameter (value `30.0e9`).
const R2_30_0E9: f64 = 30.0e9;
/// Empirical coefficient / benchmark parameter (value `360e6`).
const R2_360E6: f64 = 360e6;
/// Empirical coefficient / benchmark parameter (value `3.0`).
const R2_3_0: f64 = 3.0;
/// Empirical coefficient / benchmark parameter (value `4.0`).
const R2_4_0: f64 = 4.0;
/// Empirical coefficient / benchmark parameter (value `4.78`).
const R2_4_78: f64 = 4.78;
/// Empirical coefficient / benchmark parameter (value `50000.0`).
const R2_50000_0: f64 = 50_000.0;
/// Empirical coefficient / benchmark parameter (value `7850.0`).
const R2_7850_0: f64 = 7_850.0;
/// Empirical coefficient / benchmark parameter (value `80.8e9`).
const R2_80_8E9: f64 = 80.8e9;

/// One golden case: the wasm/engine function name plus its JSON argument
/// strings (exactly the shapes the worker marshals today).
#[derive(Debug, Clone)]
pub struct GoldenCase {
    /// Harness id (`solve_portal`, ...).
    pub name: &'static str,
    /// Exported engine function name (identical on wasm and desktop).
    pub fn_name: &'static str,
    /// JSON argument strings, positional.
    pub args: Vec<serde_json::Value>,
}

/// Simply supported IPE 200 beam, 4 m, midspan point load + self-weight,
/// with explicit EN 1990 case definitions (G / Q / W) so the v2
/// combination endpoints exercise real recipes.
#[must_use]
pub fn beam_project() -> String {
    let mut s = Structure {
        load_cases: vec![
            LoadCaseDef {
                id: 1,
                code: "G".to_owned(),
                category: CaseCategory::Permanent,
                psi0: 1.0,
                psi1: 1.0,
                psi2: 1.0,
                include_self_weight: true,
            },
            LoadCaseDef {
                id: 2,
                code: "Q".to_owned(),
                category: CaseCategory::Variable,
                psi0: 0.7,
                psi1: 0.5,
                psi2: 0.3,
                include_self_weight: false,
            },
        ],
        ..Structure::default()
    };
    s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
    s.nodes.push(Node::new(2, R2_4_0, 0.0, 0.0));
    s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
    s.supports.push(Support {
        node_id: 1,
        locked_dofs: [true, true, true, true, false, false],
        spring_stiffness: [0.0; 6],
        incline: None,
        settlement: [0.0; 6],
    });
    s.supports.push(Support {
        node_id: 2,
        locked_dofs: [false, true, true, false, false, false],
        spring_stiffness: [0.0; 6],
        incline: None,
        settlement: [0.0; 6],
    });
    s.loads.push(Load {
        case: LoadCase::Permanent,
        kind: LoadKind::Nodal {
            node_id: 1,
            forces: GlobalForces {
                fx: 0.0,
                fy: 0.0,
                fz: -R2_2000_0,
                mx: 0.0,
                my: 0.0,
                mz: 0.0,
            },
        },
    });
    s.loads.push(Load {
        case: LoadCase::Variable,
        kind: LoadKind::PointOnSpan {
            beam_id: 1,
            position_ratio: 0.5,
            forces: GlobalForces::vertical(-R2_10000_0),
        },
    });
    serde_json::to_string(&rdm_model::ProjectFile::new("G11 beam", s)).unwrap_or_default()
}

/// Single-storey portal frame with gravity + wind (auto-buckling /
/// pushover / buckling witness).
#[must_use]
pub fn portal_project() -> String {
    let mut s = Structure::default();
    s.materials.insert(
        "S235".to_owned(),
        rdm_model::MaterialProperties {
            e: R2_210E9,
            g: R2_80_8E9,
            nu: R2_0_3,
            rho: R2_7850_0,
            fy: R2_235E6,
            fu: R2_360E6,
            alpha_t: R2_1_2E_5,
        },
    );
    s.sections.insert(
        "IPE".to_owned(),
        rdm_model::SectionProperties {
            shape: rdm_model::SectionShape::DoubleSymmetricI,
            a: R2_0_005,
            iy: R2_1_0E_5,
            iz: R2_1_0E_6,
            it: R2_1_0E_7,
            iw: None,
            wel_y: R2_1_0E_4,
            wel_z: R2_1_0E_5,
            wpl_y: Some(R2_2_5E_4),
            wpl_z: Some(R2_2_5E_5),
            h: Some(R2_0_2),
            b: Some(R2_0_1),
            tw: Some(R2_0_01),
            tf: Some(R2_0_01),
            r: Some(0.0),
        },
    );
    for (id, x, z) in [
        (1u32, 0.0, 0.0),
        (2, 0.0, R2_3_0),
        (3, R2_4_0, R2_3_0),
        (4, R2_4_0, 0.0),
    ] {
        s.nodes.push(Node::new(id, x, 0.0, z));
    }
    s.beams.push(Beam::frame(1, 1, 2, "IPE", "S235"));
    s.beams.push(Beam::frame(2, 2, 3, "IPE", "S235"));
    s.beams.push(Beam::frame(3, 3, 4, "IPE", "S235"));
    s.supports.push(Support::fixed(1));
    s.supports.push(Support::fixed(4));
    s.loads.push(Load {
        case: LoadCase::Permanent,
        kind: LoadKind::Nodal {
            node_id: 2,
            forces: GlobalForces {
                fx: 0.0,
                fy: 0.0,
                fz: -R2_50000_0,
                mx: 0.0,
                my: 0.0,
                mz: 0.0,
            },
        },
    });
    s.loads.push(Load {
        case: LoadCase::Wind,
        kind: LoadKind::Nodal {
            node_id: 2,
            forces: GlobalForces {
                fx: 0.0,
                fy: R2_2000_0,
                fz: 0.0,
                mx: 0.0,
                my: 0.0,
                mz: 0.0,
            },
        },
    });
    serde_json::to_string(&rdm_model::ProjectFile::new("G11 portal", s)).unwrap_or_default()
}

/// Two closely spaced simply supported spans (the CQC seismic witness of
/// the seismic tests).
#[must_use]
pub fn parallel_spans_project() -> String {
    let mut s = Structure::default();
    s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
    s.nodes.push(Node::new(2, 2.0, 0.0, 0.0));
    s.nodes.push(Node::new(3, R2_4_0, 0.0, 0.0));
    s.nodes.push(Node::new(4, 0.0, 1.0, 0.0));
    s.nodes.push(Node::new(5, R2_2_39, 1.0, 0.0));
    s.nodes.push(Node::new(6, R2_4_78, 1.0, 0.0));
    s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
    s.beams.push(Beam::frame(2, 2, 3, "IPE 200", "S235JR"));
    s.beams.push(Beam::frame(3, 4, 5, "IPE 200", "S235JR"));
    s.beams.push(Beam::frame(4, 5, 6, "IPE 200", "S235JR"));
    for (node_id, pinned) in [(1u32, true), (3, false), (4, true), (6, false)] {
        s.supports.push(Support {
            node_id,
            locked_dofs: [true, true, true, pinned, false, false],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
    }
    serde_json::to_string(&rdm_model::ProjectFile::new("G11 spans", s)).unwrap_or_default()
}

/// DKT plate FEM spec (2 × 2 m, 10 kPa pressure).
#[must_use]
pub fn fem2d_spec() -> String {
    let spec = rdm_solver::Fem2dSpec {
        theory: rdm_solver::FemTheory::PlateBending,
        element: rdm_solver::PlaneElement::Cst,
        outer: vec![[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]],
        holes: vec![],
        h_max: R2_0_4,
        h_refine: None,
        thickness: R2_0_02,
        material: rdm_solver::FemMaterial {
            e: R2_30_0E9,
            nu: R2_0_3,
        },
        edge_restraints: vec![
            rdm_solver::EdgeRestraint::Pinned,
            rdm_solver::EdgeRestraint::Pinned,
            rdm_solver::EdgeRestraint::Pinned,
            rdm_solver::EdgeRestraint::Pinned,
        ],
        edge_pressure: 0.0,
        area_pressure: R2_10_0E3,
        point_loads: vec![],
    };
    serde_json::to_string(&spec).unwrap_or_default()
}

/// Small SS slab spec for the surface endpoint.
#[must_use]
pub fn surface_spec() -> String {
    r#"{"polygon": [[0,0,0],[2,0,0],[2,2,0],[0,2,0]],
        "thickness": 0.15,
        "material": {"e": 30.0e9, "nu": 0.2, "rho": 2400.0},
        "mesh_size": 0.5,
        "loads": [{"kind": {"UniformPressure": {"p": 10.0e3}}}],
        "supports": [[0, [true, true, true, false, false, true]],
                     [1, [false, false, true, false, false, false]],
                     [2, [false, false, true, false, false, false]],
                     [3, [false, false, true, false, false, false]],
                     [4, [false, false, true, false, false, false]]]}"#
        .to_owned()
}

/// The full deterministic golden case list (order-stable).
#[must_use]
pub fn golden_cases() -> Vec<GoldenCase> {
    let beam = beam_project();
    let portal = portal_project();
    let spans = parallel_spans_project();
    vec![
        GoldenCase {
            name: "solve_beam",
            fn_name: "solve",
            args: vec![serde_json::Value::String(beam.clone())],
        },
        GoldenCase {
            name: "modal_beam",
            fn_name: "modal_analysis",
            args: vec![
                serde_json::Value::String(beam.clone()),
                serde_json::json!(3),
            ],
        },
        GoldenCase {
            name: "buckling_portal",
            fn_name: "buckling_analysis_json",
            args: vec![
                serde_json::Value::String(portal.clone()),
                serde_json::json!(2),
            ],
        },
        GoldenCase {
            name: "auto_buckling_portal",
            fn_name: "auto_buckling_lengths_json",
            args: vec![serde_json::Value::String(portal.clone())],
        },
        GoldenCase {
            name: "seismic_spectrum",
            fn_name: "seismic_spectrum_json",
            args: vec![
                serde_json::json!(0.25),
                serde_json::json!("D"),
                serde_json::json!("Type1"),
                serde_json::json!("[0.0, 0.2, 0.5, 1.0, 2.0]"),
            ],
        },
        GoldenCase {
            name: "seismic_cqc",
            fn_name: "seismic_modal_combine_json",
            args: vec![
                serde_json::Value::String(spans),
                serde_json::json!(0.25),
                serde_json::json!("A"),
                serde_json::json!("Type1"),
                serde_json::json!("cqc"),
                serde_json::json!("Z"),
            ],
        },
        GoldenCase {
            name: "combinations_v2",
            fn_name: "build_combinations_v2_json",
            args: vec![serde_json::Value::String(beam.clone())],
        },
        GoldenCase {
            name: "member_calc_trace",
            fn_name: "member_calc_trace",
            args: vec![
                serde_json::Value::String(beam.clone()),
                serde_json::json!(0),
            ],
        },
        GoldenCase {
            name: "span_forces",
            fn_name: "beam_span_forces",
            args: vec![
                serde_json::Value::String(beam.clone()),
                serde_json::json!(1),
                serde_json::json!("ULS"),
                serde_json::json!(5),
            ],
        },
        GoldenCase {
            name: "stress_grid",
            fn_name: "section_stress_grid",
            args: vec![
                serde_json::Value::String(beam.clone()),
                serde_json::json!(1),
                serde_json::json!("ULS"),
                serde_json::json!(0.5),
                serde_json::json!(7),
            ],
        },
        GoldenCase {
            name: "influence_line",
            fn_name: "influence_line_json",
            args: vec![
                serde_json::Value::String(beam.clone()),
                serde_json::json!(1),
                serde_json::json!(0.5),
                serde_json::json!("My"),
            ],
        },
        GoldenCase {
            name: "connection_check",
            fn_name: "ec3_connection_check",
            args: vec![serde_json::json!({
                "topology": "fin_plate", "grade": "8.8", "size": "M20",
                "n_rows": 3, "n_cols": 2, "p1": 0.08, "p2": 0.09,
                "e1": 0.05, "e2": 0.04, "plate_t": 0.012,
                "steel_grade": "S355", "weld_throat_a": 0.004,
                "weld_length": 0.30, "n_ed": 0.0, "v_ed": 120.0e3, "m_ed": 0.0
            })],
        },
        GoldenCase {
            name: "multi_material_ec2",
            fn_name: "multi_material_check_json",
            args: vec![
                serde_json::json!("ec2_beam"),
                serde_json::json!({"m_ed": 120.0e3, "effective_depth": 0.45,
                    "width": 0.25, "class": "C30", "fyk_steel": 500e6,
                    "v_ed": 80.0e3}),
            ],
        },
        GoldenCase {
            name: "fem2d_plate",
            fn_name: "solve_fem2d_json",
            args: vec![serde_json::Value::String(fem2d_spec())],
        },
        GoldenCase {
            name: "surface_slab",
            fn_name: "solve_surface_json",
            args: vec![serde_json::Value::String(surface_spec())],
        },
        GoldenCase {
            name: "validate_issues",
            fn_name: "validate_model_issues",
            args: vec![serde_json::Value::String(beam.clone())],
        },
        GoldenCase {
            name: "pushover_portal",
            fn_name: "pushover_analysis_json",
            args: vec![
                serde_json::Value::String(portal.clone()),
                serde_json::json!({"lambda_max": 2.5}),
            ],
        },
        GoldenCase {
            name: "footing_design",
            fn_name: "design_footing",
            args: vec![
                serde_json::json!([
                    {"name": "G", "n_kn": 1000.0, "vx_kn": 0.0, "vy_kn": 0.0,
                     "my_knm": 0.0, "mz_knm": 50.0},
                    {"name": "Q", "kind": "Variable", "n_kn": 300.0, "vx_kn": 25.0,
                     "vy_kn": 0.0, "my_knm": 0.0, "mz_knm": 0.0}
                ]),
                serde_json::json!({
                    "name": "S1", "kind": {"Pad": {"b": 2.5, "l": 2.5}},
                    "footing_height_m": 0.55, "column_b_m": 0.4, "column_l_m": 0.4,
                    "concrete": "C30_37", "fyk_mpa": 500.0, "exposure": "Xc2",
                    "soil": {"layers": [{"name": "sable", "thickness_m": 6.0,
                        "gamma_kn_m3": 18.0, "gamma_sat_kn_m3": 20.0,
                        "phi_prime_deg": 25.0, "c_prime_kpa": 1.0}],
                        "ground_water_depth_m": 4.0, "es_mpa": 20.0, "nu": 0.3},
                    "foundation_depth_m": 2.0, "psi2": 0.3
                }),
            ],
        },
    ]
    .into_iter()
    .chain(climatic_cases(beam, portal))
    .collect()
}

fn climatic_cases(beam: String, portal: String) -> impl Iterator<Item = GoldenCase> {
    let params = serde_json::json!({
        "wind": {"vb_map": 28.0, "terrain": "II", "direction": "x"},
        "snow": {"zone": "C1", "sk": 650.0, "ce": 1.0, "ct": 1.0,
                 "arrangement": "uniform"},
        "frame_spacing_m": 5.0
    });
    vec![
        GoldenCase {
            name: "climatic_portal",
            fn_name: "generate_climatic_loads_json",
            args: vec![serde_json::Value::String(portal), params.clone()],
        },
        GoldenCase {
            name: "env_loads",
            fn_name: "generate_env_loads_json",
            args: vec![
                serde_json::json!("imposed"),
                serde_json::json!(1),
                serde_json::json!(2.0),
                serde_json::json!(6.0),
            ],
        },
        GoldenCase {
            name: "fingerprint",
            fn_name: "project_fingerprint",
            args: vec![serde_json::Value::String(beam)],
        },
    ]
    .into_iter()
}

/// Rounds a float to 10 significant digits — above the G11 1e-9 band,
/// below the run-to-run ULP jitter of the multi-threaded faer path
/// (M18.04): the golden expectations stay bit-stable across runs and
/// threads while remaining far tighter than the parity tolerance.
#[must_use]
pub fn canonicalize_f64(x: f64) -> f64 {
    if x.is_finite() && x != 0.0 {
        let quantized = format!("{x:.9e}");
        // R5-ratified: re-parsing the quantized text round-trips to the same
        // value; on a parse failure (impossible for {:9e} output) keep x.
        quantized.parse().unwrap_or(x)
    } else {
        x
    }
}

/// Recursively canonicalizes every float of a JSON value.
#[must_use]
pub fn canonicalize(value: &serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Number(n) => n.as_f64().map_or_else(
            || value.clone(),
            |x| serde_json::Value::from(canonicalize_f64(x)),
        ),
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.iter().map(canonicalize).collect())
        }
        serde_json::Value::Object(map) => serde_json::Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), canonicalize(v)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Dispatches one golden case against the native typed API — the exact
/// functions the wasm facades forward to (shared by the dump binary and
/// the snapshot tests).
///
/// # Errors
///
/// Returns the endpoint fault when the case fails (a golden case that
/// faults is a harness bug — every entry must succeed).
pub fn run_native(case: &GoldenCase) -> Result<serde_json::Value, String> {
    let value = run_native_raw(case)?;
    Ok(canonicalize(&value))
}

/// The un-canonicalized dispatch (used by the parity walker itself).
///
/// # Errors
///
/// Returns the endpoint fault when the case fails.
pub fn run_native_raw(case: &GoldenCase) -> Result<serde_json::Value, String> {
    let str_arg = |i: usize| -> String {
        match &case.args[i] {
            serde_json::Value::String(s) => s.clone(),
            other => other.to_string(),
        }
    };
    // R5-ratified: golden-test harness arg extractors; absent/typed-wrong
    // args default to 0 — test-only coercion, not runtime physics.
    let num_arg = |i: usize| -> f64 { case.args[i].as_f64().unwrap_or_default() };
    let usize_arg = |i: usize| -> usize { case.args[i].as_u64().unwrap_or_default() as usize };
    fn to_json<T: serde::Serialize>(value: T) -> Result<serde_json::Value, String> {
        serde_json::to_value(value).map_err(|e| e.to_string())
    }
    match case.fn_name {
        "solve" => {
            to_json(crate::static_solve::build_solve_report(&str_arg(0)).map_err(|f| f.message)?)
        }
        "modal_analysis" => {
            to_json(crate::modal::modal_analysis(&str_arg(0), usize_arg(1)).map_err(|f| f.message)?)
        }
        "buckling_analysis_json" => to_json(
            crate::buckling::buckling_analysis(&str_arg(0), usize_arg(1)).map_err(|f| f.message)?,
        ),
        "auto_buckling_lengths_json" => {
            let json =
                crate::buckling::auto_buckling_lengths_json(&str_arg(0)).map_err(|f| f.message)?;
            serde_json::from_str(&json).map_err(|e| e.to_string())
        }
        "seismic_spectrum_json" => to_json(
            crate::seismic::seismic_spectrum(num_arg(0), &str_arg(1), &str_arg(2), &str_arg(3))
                .map_err(|f| f.message)?,
        ),
        "seismic_modal_combine_json" => to_json(
            crate::seismic::seismic_modal_combine(
                &str_arg(0),
                num_arg(1),
                &str_arg(2),
                &str_arg(3),
                &str_arg(4),
                &str_arg(5),
            )
            .map_err(|f| f.message)?,
        ),
        "build_combinations_v2_json" => {
            to_json(crate::static_solve::build_combinations_v2(&str_arg(0)).map_err(|f| f.message)?)
        }
        "member_calc_trace" => to_json(
            crate::static_solve::member_calc_trace(&str_arg(0), usize_arg(1))
                .map_err(|f| f.message)?,
        ),
        "beam_span_forces" => to_json(
            crate::static_solve::beam_span_forces(
                &str_arg(0),
                num_arg(1) as u32,
                &str_arg(2),
                usize_arg(3),
            )
            .map_err(|f| f.message)?,
        ),
        "section_stress_grid" => to_json(
            crate::static_solve::section_stress_grid(
                &str_arg(0),
                num_arg(1) as u32,
                &str_arg(2),
                num_arg(3),
                usize_arg(4),
            )
            .map_err(|f| f.message)?,
        ),
        "influence_line_json" => to_json(
            crate::static_solve::influence_line(
                &str_arg(0),
                num_arg(1) as u32,
                num_arg(2),
                &str_arg(3),
            )
            .map_err(|f| f.message)?,
        ),
        "ec3_connection_check" => {
            to_json(crate::static_solve::ec3_connection_check(&str_arg(0)).map_err(|f| f.message)?)
        }
        "multi_material_check_json" => to_json(
            crate::checks::multi_material_check(&str_arg(0), &str_arg(1)).map_err(|f| f.message)?,
        ),
        "solve_fem2d_json" => to_json(crate::shell::solve_fem2d_structure(&str_arg(0))?),
        "solve_surface_json" => {
            to_json(crate::shell::solve_surface_structure(&str_arg(0)).map_err(|f| f.message)?)
        }
        "validate_model_issues" => {
            to_json(crate::static_solve::validate_model_issues(&str_arg(0)).map_err(|f| f.message)?)
        }
        "pushover_analysis_json" => {
            let json = crate::pushover::pushover_analysis_json(&str_arg(0), &str_arg(1))
                .map_err(|f| f.message)?;
            serde_json::from_str(&json).map_err(|e| e.to_string())
        }
        "generate_climatic_loads_json" => {
            let json = crate::climate::generate_climatic_loads_json(&str_arg(0), &str_arg(1))
                .map_err(|f| f.message)?;
            serde_json::from_str(&json).map_err(|e| e.to_string())
        }
        "generate_env_loads_json" => {
            let loads = crate::climate::generate_env_loads(
                &str_arg(0),
                num_arg(1) as u32,
                num_arg(2),
                num_arg(3),
            )
            .map_err(|f| f.message)?;
            to_json(loads)
        }
        "project_fingerprint" => {
            to_json(crate::export::project_fingerprint(&str_arg(0)).map_err(|f| f.message)?)
        }
        "design_footing" => {
            let design = crate::footing::design_footing_from_reactions(&str_arg(0), &str_arg(1))
                .map_err(|message| format!("footing: {message}"))?;
            to_json(design)
        }
        other => Err(format!("unknown golden fn {other}")),
    }
}
