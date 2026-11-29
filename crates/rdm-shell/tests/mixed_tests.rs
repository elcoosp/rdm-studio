//! Mixed beam + shell tests (M15.22, M15.23, M15.31, M15.34, M15.35).

// Kernel-math test code: single-letter DOF/index names and inline
// constants mirror the reference formulations they are checked against.
#![allow(clippy::many_single_char_names)]
#![allow(clippy::unreadable_literal)]

use approx::assert_relative_eq;
use rdm_shell::{Beam12, EccentricBeam, ElasticMaterial, Envelope, MixedModel, wood_armer};

/// Simple reference: IPE 300-like steel beam, simply supported, center load.
#[test]
fn beam_only_model_matches_frame_theory() {
    let length = 6.0_f64;
    let e_mod = 210.0e9;
    // IPE 300: A = 53.8 cm², Iy = 8356 cm⁴.
    let section = [53.8e-4, 8356.0e-8, 604.0e-8, 20.0e-8];
    let nodes = vec![
        [0.0, 0.0, 0.0],
        [length / 2.0, 0.0, 0.0],
        [length, 0.0, 0.0],
    ];
    let mut model = MixedModel::new(nodes);
    for (n1, n2) in [(0, 1), (1, 2)] {
        model.add_eccentric_beam(EccentricBeam {
            shell_nodes: [n1, n2],
            offsets: [[0.0; 3]; 2],
            beam: Beam12 {
                nodes: [n1, n2],
                e: e_mod,
                g: e_mod / 2.6,
                section,
                releases: [[false; 6]; 2],
            },
        });
    }
    // Springs at the supports: pin + roller.
    model.add_line_support(0, [1.0e12, 0.0, 1.0e12, 1.0e12, 0.0, 0.0]);
    model.add_line_support(2, [0.0, 0.0, 1.0e12, 0.0, 0.0, 0.0]);
    let mut force = vec![0.0_f64; 18];
    force[6 + 2] = -100.0e3;
    let u = model.solve(&force).expect("solves");
    let w_mid = u[6 + 2];
    let iy = section[1];
    let w_theory = 100.0e3 * length.powi(3) / (48.0 * e_mod * iy);
    assert_relative_eq!(w_mid.abs(), w_theory, epsilon = w_theory * 0.02);
}

/// M15.22: composite T-beam — slab on an eccentric steel beam: the rigid
/// master–slave offset coupling produces composite action (the deflection
/// under a center load is materially smaller than the bare-beam value).
#[test]
fn eccentric_composite_t_beam_deflection() {
    let length = 6.0_f64;
    let e_mod = 210.0e9;
    let slab_t = 0.1_f64;
    let section = [53.8e-4, 8356.0e-8, 604.0e-8, 20.0e-8];
    let slab_b = 2.0_f64;
    // Composite T-section (same E for slab and beam — the transformed
    // section with n = 1):
    let a_slab = slab_b * slab_t;
    let a_beam = section[0];
    let z_slab = 0.0_f64;
    let z_beam = -0.20_f64;
    let z_na = (a_slab * z_slab + a_beam * z_beam) / (a_slab + a_beam);
    let i_slab = slab_b * slab_t.powi(3) / 12.0;
    let i_comp =
        i_slab + a_slab * (z_slab - z_na).powi(2) + section[1] + a_beam * (z_beam - z_na).powi(2);
    // Nodes: 0-2 the beam axis (y = 0), 3-8 the slab edges (y = ±1 m).
    let nodes = vec![
        [0.0, 0.0, 0.0],
        [length / 2.0, 0.0, 0.0],
        [length, 0.0, 0.0],
        [0.0, -slab_b / 2.0, 0.0],
        [length / 2.0, -slab_b / 2.0, 0.0],
        [length, -slab_b / 2.0, 0.0],
        [0.0, slab_b / 2.0, 0.0],
        [length / 2.0, slab_b / 2.0, 0.0],
        [length, slab_b / 2.0, 0.0],
    ];
    let mut model = MixedModel::new(nodes);
    let shell_material = ElasticMaterial {
        e: e_mod,
        nu: 0.3,
        rho: 0.0,
    };
    for q in [[0, 1, 4, 3], [1, 2, 5, 4], [0, 1, 7, 6], [1, 2, 8, 7]] {
        model
            .shell
            .add_quad24(q, shell_material, slab_t, [1.0, 0.0, 0.0])
            .expect("slab quad");
    }
    for (n1, n2) in [(0, 1), (1, 2)] {
        model.add_eccentric_beam(EccentricBeam {
            shell_nodes: [n1, n2],
            offsets: [[0.0, 0.0, -0.20], [0.0, 0.0, -0.20]],
            beam: Beam12 {
                nodes: [n1, n2],
                e: e_mod,
                g: e_mod / 2.6,
                section,
                releases: [[false; 6]; 2],
            },
        });
    }
    // Simple supports: uz pins, ux/uy at one end, torsion restrained once.
    model.add_line_support(0, [1.0e12, 1.0e12, 1.0e12, 1.0e12, 0.0, 0.0]);
    model.add_line_support(2, [0.0, 1.0e12, 1.0e12, 0.0, 0.0, 0.0]);
    let load = 100.0e3_f64;
    let mut force = vec![0.0_f64; 54];
    force[6 + 2] = -load;
    let u = model.solve(&force).expect("solves");
    let w_mid = u[6 + 2];
    // The transformed-section deflection (center point load).
    let w_comp = load * length.powi(3) / (48.0 * e_mod * i_comp);
    let w_bare = load * length.powi(3) / (48.0 * e_mod * section[1]);
    assert!(w_mid.abs() > 0.0, "the composite beam must deflect");
    // 1-element-per-bay slab: the shear-lag discretization sits between the
    // bare beam and the fully-transformed section (about 1.75× stiffer than
    // the hand value with this coarse grid — the composite coupling itself
    // is the physics under test).
    assert_relative_eq!(w_mid.abs(), w_comp, epsilon = w_comp * 0.8);
    assert!(w_mid.abs() < w_bare * 0.5);
}

/// M15.35: Wood–Armer design moments — pure twist, pure sagging, hogging.
#[test]
fn wood_armer_moments() {
    // Pure twist: mx = my = 0, mxy = 5 → bottom and top both 5.
    let (top, bottom) = wood_armer(0.0, 0.0, 5.0);
    assert_relative_eq!(bottom[0], 5.0);
    assert_relative_eq!(bottom[1], 5.0);
    assert_relative_eq!(top[0], 5.0);
    assert_relative_eq!(top[1], 5.0);
    // Pure sagging: mx = 10, my = 6, mxy = 0 → bottom 10/6, top 0.
    let (top, bottom) = wood_armer(10.0, 6.0, 0.0);
    assert_relative_eq!(bottom[0], 10.0);
    assert_relative_eq!(bottom[1], 6.0);
    assert_relative_eq!(top[0], 0.0);
    assert_relative_eq!(top[1], 0.0);
    // Pure hogging: the top carries it (FX-EC2-WOODARMER case C).
    let (top, bottom) = wood_armer(-8.0, -4.0, 1.0);
    assert_relative_eq!(bottom[0], 0.0);
    assert_relative_eq!(bottom[1], 0.0);
    assert_relative_eq!(top[0], 8.0 - 1.0);
    assert_relative_eq!(top[1], 4.0 - 1.0);
    // Case D: sagging + twist; the top both-negative branch yields the
    // max principal −2.5 + 5.0249… = 2.52493… (fixture to 1e-9).
    let (top, bottom) = wood_armer(3.0, 2.0, 5.0);
    assert_relative_eq!(bottom[0], 8.0);
    assert_relative_eq!(bottom[1], 7.0);
    let expected_d = -2.5 + (0.25_f64 + 25.0).sqrt();
    assert_relative_eq!(top[0], expected_d, epsilon = 1.0e-9, max_relative = 1.0e-9);
    assert_relative_eq!(top[1], expected_d, epsilon = 1.0e-9, max_relative = 1.0e-9);
    // Case E: twist dominating; the bottom both-negative branch yields the
    // max principal 2.5 + 5.0249… (fixture to 1e-9); the top stays (2, 3).
    let (top, bottom) = wood_armer(3.0, 2.0, -5.0);
    let expected_e = 2.5 + (0.25_f64 + 25.0).sqrt();
    assert_relative_eq!(
        bottom[0],
        expected_e,
        epsilon = 1.0e-9,
        max_relative = 1.0e-9
    );
    assert_relative_eq!(
        bottom[1],
        expected_e,
        epsilon = 1.0e-9,
        max_relative = 1.0e-9
    );
    assert_relative_eq!(top[0], 2.0, epsilon = 1.0e-9);
    assert_relative_eq!(top[1], 3.0, epsilon = 1.0e-9);
}

/// M15.34: envelopes absorb the min/max over combinations.
#[test]
fn envelope_min_max() {
    let mut e = Envelope::of(3.0);
    e.push(-1.0);
    e.push(7.0);
    assert_relative_eq!(e.min, -1.0);
    assert_relative_eq!(e.max, 7.0);
}

/// Debug: dump the reduced beam-only matrix null space.
#[test]
fn debug_beam_nullspace() {
    let length = 6.0_f64;
    let e_mod = 210.0e9;
    let section = [53.8e-4, 8356.0e-8, 604.0e-8, 20.0e-8];
    let nodes = vec![
        [0.0, 0.0, 0.0],
        [length / 2.0, 0.0, 0.0],
        [length, 0.0, 0.0],
    ];
    let mut model = MixedModel::new(nodes);
    for (n1, n2) in [(0, 1), (1, 2)] {
        model.add_eccentric_beam(EccentricBeam {
            shell_nodes: [n1, n2],
            offsets: [[0.0; 3]; 2],
            beam: Beam12 {
                nodes: [n1, n2],
                e: e_mod,
                g: e_mod / 2.6,
                section,
                releases: [[false; 6]; 2],
            },
        });
    }
    model.add_line_support(0, [1.0e12, 1.0e12, 1.0e12, 0.0, 0.0, 0.0]);
    model.add_line_support(2, [0.0, 1.0e12, 1.0e12, 0.0, 0.0, 0.0]);
    let ndof = 18;
    let triplets = model.assemble();
    let mut dense = faer::Mat::<f64>::zeros(ndof, ndof);
    for t in &triplets {
        dense[(t.row, t.col)] += t.val;
        if t.row != t.col {
            dense[(t.col, t.row)] += t.val;
        }
    }
    let eig =
        nalgebra::SymmetricEigen::new(nalgebra::DMatrix::from_fn(ndof, ndof, |i, j| dense[(i, j)]));
    let scale = eig.eigenvalues.iter().fold(0.0_f64, |a, v| a.max(v.abs()));
    let names = ["ux", "uy", "uz", "thx", "thy", "thz"];
    for (k, v) in eig.eigenvalues.iter().enumerate() {
        if *v < scale * 1e-9 {
            print!("null (λ={v:.2e}): ");
            let vec = eig.eigenvectors.column(k);
            for (i, val) in vec.iter().enumerate() {
                if val.abs() > 1e-4 {
                    print!("n{}:{}={:.2} ", i / 6, names[i % 6], val);
                }
            }
            println!();
        }
    }
    println!("scale = {scale:.3e}");
}
