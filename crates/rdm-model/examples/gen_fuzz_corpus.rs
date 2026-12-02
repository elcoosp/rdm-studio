//! M17.08 — corpus seed generator for the `cargo-fuzz` targets.
//!
//! Writes valid, hand-crafted seed files into `fuzz/corpus/<target>/`:
//! a real portal-frame `.rdm` project, an IFC4 and a SAF document exported
//! from it, a minimal DXF, and AT2/ESM/CSV strong-motion records. Run with
//! `cargo run -p rdm-model --release --example gen_fuzz_corpus` from the
//! repository root; the output is committed so every fuzz target starts
//! from real inputs on its first nightly run.

use std::fmt::Write;
use std::fs;
use std::path::PathBuf;

use rdm_cad::{export_ifc4_structural, export_saf_json};
use rdm_model::{
    Beam, Direction, GlobalForces, Load, LoadCase, LoadKind, MaterialProperties, Node, ProjectFile,
    SectionProperties, SectionShape, Structure, Support,
};

fn portal() -> Structure {
    let mut s = Structure::default();
    s.sections.insert(
        "S".to_owned(),
        SectionProperties {
            shape: SectionShape::DoubleSymmetricI,
            a: 5.38e-3,
            iy: 8.56e-5,
            iz: 1.03e-5,
            it: 2.2e-7,
            iw: Some(1.79e-10),
            wel_y: 5.18e-4,
            wel_z: 8.5e-5,
            wpl_y: Some(6.09e-4),
            wpl_z: Some(1.4e-4),
            h: Some(0.22),
            b: Some(0.11),
            tw: Some(0.0059),
            tf: Some(0.0094),
            r: Some(0.009),
        },
    );
    s.materials.insert(
        "M".to_owned(),
        MaterialProperties {
            e: 210e9,
            g: 80.77e9,
            nu: 0.3,
            rho: 7850.0,
            fy: 235e6,
            fu: 360e6,
            alpha_t: 1.2e-5,
        },
    );
    s.self_weight_enabled = false;
    for i in 0..3 {
        s.nodes.push(Node::new(i + 1, 5.0 * f64::from(i), 0.0, 0.0));
        s.nodes.push(Node::new(i + 4, 5.0 * f64::from(i), 0.0, 3.0));
    }
    for (id, (n1, n2)) in [
        (1u32, (1u32, 4u32)),
        (2, (4, 5)),
        (3, (5, 6)),
        (4, (2, 5)),
        (5, (3, 6)),
    ] {
        s.beams.push(Beam::frame(id, n1, n2, "S", "M"));
    }
    s.loads.push(Load {
        case: LoadCase::Permanent,
        kind: LoadKind::Nodal {
            node_id: 5,
            forces: GlobalForces {
                fx: 10.0e3,
                fy: 0.0,
                fz: -20.0e3,
                mx: 0.0,
                my: 0.0,
                mz: 0.0,
            },
        },
    });
    s.loads.push(Load {
        case: LoadCase::Permanent,
        kind: LoadKind::Trapezoid {
            beam_id: 2,
            q_start: -5.0e3,
            q_end: -5.0e3,
            direction: Direction::gravity(),
            a_start: None,
            a_end: None,
            local_axes: None,
        },
    });
    for node in [1u32, 2, 3] {
        s.supports.push(Support {
            node_id: node,
            locked_dofs: [true, true, true, true, false, false],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
    }
    s
}

fn write(rel: &str, bytes: &[u8]) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    fs::write(&path, bytes).expect("write");
    println!("wrote {}", path.display());
}

fn main() {
    let project = ProjectFile::new("Fuzz seed portal", portal());
    let json = project.to_canonical_json().expect("canonical json");
    write("fuzz/corpus/rdm_project/seed_portal.rdm", &json);
    write("fuzz/corpus/share_payload/seed_portal.rdm", &json);

    let ifc = export_ifc4_structural(&project);
    write("fuzz/corpus/ifc4_import/seed_portal.ifc", ifc.as_bytes());

    let saf = export_saf_json(&project).expect("saf export");
    write(
        "fuzz/corpus/saf_import/seed_portal.saf.json",
        saf.as_bytes(),
    );

    // Minimal DXF with two LINE entities (ASCII R12 subset the parser reads).
    let dxf = "0\nSECTION\n2\nHEADER\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
        0\nLINE\n8\n0\n10\n0.0\n20\n0.0\n30\n0.0\n11\n5.0\n21\n0.0\n31\n0.0\n\
        0\nLINE\n8\n0\n10\n5.0\n20\n0.0\n30\n0.0\n11\n5.0\n21\n3.0\n31\n0.0\n\
        0\nENDSEC\n0\nEOF\n";
    write("fuzz/corpus/dxf_import/seed_two_lines.dxf", dxf.as_bytes());

    // STEP seed: the CAD detect step only needs a header entity; the import
    // returns a typed error for unsupported content (not a panic).
    let step = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('seed'),'2;1');\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n";
    write("fuzz/corpus/step_import/seed_header.step", step.as_bytes());

    // PEER AT2 record: 4 header lines, NPTS/DT on line 3, unit on line 4.
    let mut at2 = String::from(
        "seed record\nPEER NGA STRONG MOTION\nNPTS=20 DT=0.005 SEC\nACCELERATION IN G\n",
    );
    for i in 0..20 {
        let _ = write!(at2, "{:.5} ", (f64::from(i) * 0.31).sin() * 0.2);
        if i % 5 == 4 {
            at2.push('\n');
        }
    }
    at2.push('\n');
    write("fuzz/corpus/record_at2/seed_sine.at2", at2.as_bytes());

    // ESM record: header lines, bare DATA separator, unit in the header.
    let mut esm =
        String::from("ESM SEED\nEVENT 0001\nSTATION S0001\nDT=0.005\nUNIT CM/S^2\nDATA\n");
    for i in 0..20 {
        let _ = writeln!(esm, "{:.4}", (f64::from(i) * 0.53).cos() * 40.0);
    }
    write("fuzz/corpus/record_esm/seed_cosine.esm", esm.as_bytes());

    // CSV record: header line with dt= and unit=, then samples.
    let mut csv = String::from("# seed record\ndt=0.005 unit=m/s2\n");
    for i in 0..20 {
        let _ = write!(csv, "{:.6},", (f64::from(i) * 0.17).sin() * 1.5);
        if i % 4 == 3 {
            csv.push('\n');
        }
    }
    csv.push('\n');
    write("fuzz/corpus/record_csv/seed_sine.csv", csv.as_bytes());
}
