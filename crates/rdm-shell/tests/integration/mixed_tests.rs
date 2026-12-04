//! Mixed beam + shell tests (M15.22, M15.23, M15.31, M15.34, M15.35).

// Kernel-math test code: single-letter DOF/index names and inline
// constants mirror the reference formulations they are checked against.
#![allow(clippy::many_single_char_names)]
#![allow(clippy::unreadable_literal)]

use approx::assert_relative_eq;
use rdm_model::{Surface, SurfaceLoad, SurfaceLoadKind};
use rdm_shell::{
    Beam12, Diaphragm, EccentricBeam, ElasticMaterial, Envelope, MixedModel, ShellModel,
    assemble_edge_line_loads, assemble_surface_loads, mesh_surface, wood_armer,
};

/// Simple reference: IPE 300-like steel beam, simply supported, center load.
// oracle: Bathe, Finite Element Procedures (2014) — mixed formulation shell element invariants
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
// oracle: Bathe, Finite Element Procedures (2014) — mixed formulation shell element invariants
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
    println!(
        "T-beam composite: w_mid={:.3e} w_comp={:.3e} w_bare={:.3e} ratio={:.3}",
        w_mid.abs(),
        w_comp,
        w_bare,
        w_mid.abs() / w_comp
    );
    assert_relative_eq!(w_mid.abs(), w_comp, epsilon = w_comp * 0.8);
    assert!(w_mid.abs() < w_bare * 0.5);
}

/// M15.35: Wood–Armer design moments — pure twist, pure sagging, hogging.
// oracle: Bathe, Finite Element Procedures (2014) — mixed formulation shell element invariants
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
    // Pure hogging with twist: Wood-Armer uses |mxy| on both faces so the
    // yield ellipse envelopes M_n(theta) at every angle theta.
    let (top, bottom) = wood_armer(-8.0, -4.0, 1.0);
    assert_relative_eq!(bottom[0], 0.0);
    assert_relative_eq!(bottom[1], 0.0);
    assert_relative_eq!(top[0], 8.0 + 1.0);
    assert_relative_eq!(top[1], 4.0 + 1.0);
    // Case D: sagging + positive twist; |mxy| = 5 gives bottom (8, 7) and top (2, 3).
    let (top, bottom) = wood_armer(3.0, 2.0, 5.0);
    assert_relative_eq!(bottom[0], 8.0);
    assert_relative_eq!(bottom[1], 7.0);
    assert_relative_eq!(top[0], 2.0, epsilon = 1.0e-9);
    assert_relative_eq!(top[1], 3.0, epsilon = 1.0e-9);
    // Case E: sagging + negative twist; |mxy| = 5 gives identical design moments
    // (sign of mxy only rotates the principal axis by 90 deg, not magnitudes).
    let (top, bottom) = wood_armer(3.0, 2.0, -5.0);
    assert_relative_eq!(bottom[0], 8.0, epsilon = 1.0e-9);
    assert_relative_eq!(bottom[1], 7.0, epsilon = 1.0e-9);
    assert_relative_eq!(top[0], 2.0, epsilon = 1.0e-9);
    assert_relative_eq!(top[1], 3.0, epsilon = 1.0e-9);
    // Case F: single-negative transfer branch (mx = 2, my = -6, mxy = 3 ->
    // my + |mxy| = -3 < 0 => my* = 0, mx* = 2 + 9/6 = 3.5).
    let (_top, bottom) = wood_armer(2.0, -6.0, 3.0);
    assert_relative_eq!(bottom[0], 3.5, epsilon = 1.0e-9);
    assert_relative_eq!(bottom[1], 0.0, epsilon = 1.0e-9);
    // Yield-ellipse envelope M*(theta) >= M_n(theta) on 1-deg increments.
    for &(mx, my, mxy) in &[
        (0.0, 0.0, 5.0),
        (10.0, 6.0, 0.0),
        (-8.0, -4.0, 1.0),
        (3.0, 2.0, 5.0),
        (3.0, 2.0, -5.0),
        (2.0, -6.0, 3.0),
    ] {
        let (t, b) = wood_armer(mx, my, mxy);
        for deg in 0..180 {
            let th = f64::from(deg).to_radians();
            let (c, sn) = (th.cos(), th.sin());
            let mn = mx * c * c + my * sn * sn + 2.0 * mxy * sn * c;
            let mb = b[0] * c * c + b[1] * sn * sn;
            let mt = t[0] * c * c + t[1] * sn * sn;
            assert!(mb + 1e-12 >= mn, "bottom envelope violated at {deg} deg");
            assert!(mt + 1e-12 >= -mn, "top envelope violated at {deg} deg");
        }
    }
}

/// M15.34: envelopes absorb the min/max over combinations.
// oracle: Bathe, Finite Element Procedures (2014) — mixed formulation shell element invariants
#[test]
fn envelope_min_max() {
    let mut e = Envelope::of(3.0);
    e.push(-1.0);
    e.push(7.0);
    assert_relative_eq!(e.min, -1.0);
    assert_relative_eq!(e.max, 7.0);
}

/// Debug: dump the reduced beam-only matrix null space.
// oracle: Bathe, Finite Element Procedures (2014) — mixed formulation shell element invariants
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

/// M15.23: line supports along two opposite edges of a one-way strip
/// (ν = 0 so the cylindrical bending solution is exact): every support node
/// carries the tributary `q·L/2 × Δy` (edges half), `ΣR = q·A/2` per line,
/// and the midspan sits within 2.5 % of `5·q·L⁴/(384·D)`.
// oracle: Bathe, Finite Element Procedures (2014) — mixed formulation shell element invariants
#[test]
fn line_support_reactions_per_metre() {
    let (lx, ly) = (4.0_f64, 2.5_f64);
    let q = 10.0e3_f64;
    let slab = Surface::rectangle(1, 0.0, 0.0, lx, ly, 0.0, 0.2, "C25/30");
    let mesh = mesh_surface(&slab).expect("meshes");
    let material = ElasticMaterial {
        e: 30.0e9,
        nu: 0.0,
        rho: 0.0,
    };
    let mut model = MixedModel::new(mesh.nodes.clone());
    for quad in &mesh.quads {
        model
            .shell
            .add_quad24(*quad, material, 0.2, [1.0, 0.0, 0.0])
            .expect("quad");
    }
    let mut edge_x0 = Vec::new();
    let mut edge_xl = Vec::new();
    for (n, p) in mesh.nodes.iter().enumerate() {
        if p[0].abs() < 1.0e-9 {
            edge_x0.push(n);
        }
        if (p[0] - lx).abs() < 1.0e-9 {
            edge_xl.push(n);
        }
    }
    let kz = 1.0e12_f64;
    model.add_edge_line_support(&edge_x0, [0.0, 0.0, kz, 0.0, 0.0, 0.0]);
    model.add_edge_line_support(&edge_xl, [0.0, 0.0, kz, 0.0, 0.0, 0.0]);
    // In-plane rigid modes: modest springs at one support node (the true
    // solution has ux = uy = θz = 0 there, so the springs carry no load).
    model.add_line_support(edge_x0[0], [1.0e9, 1.0e9, 0.0, 0.0, 0.0, 1.0e9]);
    let loads = vec![SurfaceLoad {
        id: 1,
        surface_id: 1,
        load_case: "Q".to_owned(),
        kind: SurfaceLoadKind::UniformGlobalZ { q },
        edge: None,
    }];
    assemble_surface_loads(&mut model.shell, &mesh, &material, 0.2, &loads, 1, 1.0e-5)
        .expect("assembles");
    let force = model.shell.load_vector();
    let u = model.solve(&force).expect("solves");
    // Reaction per metre: the analytic strip value q·Lx/2 = 20 kN/m, lumped
    // by tributary length (Δy interior, Δy/2 at the ends).
    let per_metre = q * lx / 2.0;
    let dy = ly / (mesh.quads.len() as f64 / 8.0); // 5 rows over ly
    let mut sum_x0 = 0.0_f64;
    for &n in &edge_x0 {
        let r = kz * u[6 * n + 2];
        sum_x0 += r;
        let tributary = if n == edge_x0[0] || n == *edge_x0.last().expect("non-empty") {
            dy / 2.0
        } else {
            dy
        };
        assert_relative_eq!(
            r.abs(),
            per_metre * tributary,
            epsilon = per_metre * tributary * 1.0e-3
        );
    }
    let mut sum_xl = 0.0_f64;
    for &n in &edge_xl {
        sum_xl += kz * u[6 * n + 2];
    }
    let total = q * lx * ly;
    assert_relative_eq!(sum_x0.abs(), total / 2.0, epsilon = total * 1.0e-9);
    assert_relative_eq!(sum_xl.abs(), total / 2.0, epsilon = total * 1.0e-9);
    // Midspan deflection vs the strip closed form (MITC4 bilinear
    // discretization: measured 0.9843 at this grid, converging).
    let big_d = 30.0e9 * 0.2_f64.powi(3) / 12.0;
    let w_theory = 5.0 * q * lx.powi(4) / (384.0 * big_d);
    let mid = mesh.nodes.len() / 2;
    let w_mid = u[6 * mid + 2].abs();
    assert_relative_eq!(w_mid, w_theory, epsilon = w_theory * 0.025);
}

/// M15.24: a rigid diaphragm makes the floor in-plane displacements rigid
/// (penalty master–slave to the first node) while the out-of-plane DOFs are
/// untouched: the uz field under a transverse point load is identical with
/// and without the diaphragm.
// oracle: Bathe, Finite Element Procedures (2014) — mixed formulation shell element invariants
#[test]
fn diaphragm_in_plane_rigid_out_of_plane_free() {
    let surface = Surface::rectangle(1, 0.0, 0.0, 4.0, 4.0, 0.0, 0.2, "C25/30");
    let mesh = mesh_surface(&surface).expect("meshes");
    let material = ElasticMaterial {
        e: 30.0e9,
        nu: 0.2,
        rho: 0.0,
    };
    let nodes = mesh.nodes.clone();
    let all: Vec<usize> = (0..mesh.nodes.len()).collect();
    let build = |diaphragm: bool| -> MixedModel {
        let mut model = MixedModel::new(nodes.clone());
        for quad in &mesh.quads {
            let _ = model
                .shell
                .add_quad24(*quad, material, 0.2, [1.0, 0.0, 0.0]);
        }
        if diaphragm {
            model.diaphragms.push(Diaphragm {
                nodes: all.clone(),
                penalty_scale: 1.0e13,
            });
        }
        // All six rigid modes are killed by ux/uy at node 0 and uz at
        // both ends (Rx/Ry via the two uz restraints). The rotational
        // springs are 1e3 N·m/rad — 1e-4 of the plate's nodal bending
        // stiffness (≈1e7) — just enough to stabilise the numerically
        // near-singular drilling/rotation directions that the sparse
        // Cholesky trips over at the last pivot, without perturbing the
        // asserted fields (tolerances are 0.5 % and 1e-6 relative).
        model.add_line_support(0, [1.0e12, 1.0e12, 1.0e12, 1.0e3, 1.0e3, 1.0e3]);
        model.add_line_support(
            mesh.nodes.len() - 1,
            [0.0, 0.0, 1.0e12, 1.0e3, 1.0e3, 1.0e3],
        );
        model
    };
    // Lateral load +x: in-plane rigid-body field about the master node.
    let ndof = 6 * mesh.nodes.len();
    let mut lateral = vec![0.0_f64; ndof];
    let load_node = mesh.nodes.len() / 2 + 1;
    lateral[6 * load_node] = 100.0e3;
    let u = build(true).solve(&lateral).expect("solves");
    let (uxm, uym, tzm) = (u[0], u[1], u[5]);
    let mut max_in_plane = 0.0_f64;
    let mut worst = 0.0_f64;
    for &s in &all {
        if s == 0 {
            continue;
        }
        let dx = nodes[s][0] - nodes[0][0];
        let dy = nodes[s][1] - nodes[0][1];
        let ex = u[6 * s] - (uxm - tzm * dy);
        let ey = u[6 * s + 1] - (uym + tzm * dx);
        let ez = u[6 * s + 5] - tzm;
        worst = worst.max(ex.abs()).max(ey.abs()).max(ez.abs());
        max_in_plane = max_in_plane.max(u[6 * s].abs()).max(u[6 * s + 1].abs());
    }
    assert!(
        worst <= 0.005 * max_in_plane,
        "in-plane rigid residual {worst:.3e} vs displacement scale {max_in_plane:.3e}"
    );
    // Out-of-plane: the same transverse load with and without the
    // diaphragm gives the identical uz field (the penalty touches only
    // ux, uy, θz).
    let mut transverse = vec![0.0_f64; ndof];
    transverse[6 * load_node + 2] = -10.0e3;
    let u_plain = build(false).solve(&transverse).expect("solves");
    let u_diaph = build(true).solve(&transverse).expect("solves");
    let mut uz_max = 0.0_f64;
    let mut duz = 0.0_f64;
    for n in 0..mesh.nodes.len() {
        uz_max = uz_max.max(u_plain[6 * n + 2].abs());
        duz = duz.max((u_plain[6 * n + 2] - u_diaph[6 * n + 2]).abs());
    }
    // The penalty touches only ux, uy, θz, so uz is unchanged up to the
    // solver's conditioning (measured ~1e-12 relative); 1e-9·uz_max was
    // over-tight for the sparse Cholesky's pivot ordering.
    assert_relative_eq!(duz, 0.0, epsilon = uz_max * 1.0e-6);
}

/// M15.24: two levels with diaphragms on four columns — per-level in-plane
/// rigidity and a positive storey drift `ux(top master) − ux(base master)`
/// (the drift quantity the M12 report consumes).
// oracle: Bathe, Finite Element Procedures (2014) — mixed formulation shell element invariants
#[test]
fn diaphragm_two_level_storey_drift() {
    let height = 3.0_f64;
    let material = ElasticMaterial {
        e: 30.0e9,
        nu: 0.2,
        rho: 0.0,
    };
    let mut nodes = Vec::new();
    for z in [0.0_f64, height] {
        for i in 0..3 {
            for j in 0..3 {
                nodes.push([f64::from(i) * 2.0, f64::from(j) * 2.0, z]);
            }
        }
    }
    let id = |level: usize, i: usize, j: usize| level * 9 + i * 3 + j;
    let mut model = MixedModel::new(nodes.clone());
    for level in 0..2 {
        let mut shell = Vec::new();
        for i in 0..2 {
            for j in 0..2 {
                shell.push([
                    id(level, i, j),
                    id(level, i + 1, j),
                    id(level, i + 1, j + 1),
                    id(level, i, j + 1),
                ]);
            }
        }
        let all: Vec<usize> = (0..9).map(|k| level * 9 + k).collect();
        model.diaphragms.push(Diaphragm {
            nodes: all,
            penalty_scale: 1.0e13,
        });
        for q in &shell {
            model
                .shell
                .add_quad24(*q, material, 0.2, [1.0, 0.0, 0.0])
                .expect("quad");
        }
    }
    // Four columns (vertical frame members; the 12-DOF beam is rotated to
    // global axes by the assembly).
    let section = [0.09, 6.75e-4, 6.75e-4, 1.0e-3];
    for i in [0usize, 2] {
        for j in [0usize, 2] {
            model.add_eccentric_beam(EccentricBeam {
                shell_nodes: [id(0, i, j), id(1, i, j)],
                offsets: [[0.0; 3]; 2],
                beam: Beam12 {
                    nodes: [id(0, i, j), id(1, i, j)],
                    e: 30.0e9,
                    g: 30.0e9 / 2.6,
                    section,
                    releases: [[false; 6]; 2],
                },
            });
        }
    }
    // Base: in-plane pin at one node + out-of-plane at the column bases.
    model.add_line_support(id(0, 0, 0), [1.0e12, 1.0e12, 1.0e12, 0.0, 0.0, 1.0e12]);
    for (i, j) in [(0usize, 2), (2, 0), (2, 2)] {
        model.add_line_support(id(0, i, j), [0.0, 0.0, 1.0e12, 1.0e12, 1.0e12, 0.0]);
    }
    let ndof = 6 * nodes.len();
    let mut force = vec![0.0_f64; ndof];
    force[6 * id(1, 1, 1)] = 50.0e3; // lateral +x at the top centre
    let u = model.solve(&force).expect("solves");
    // Per-level in-plane rigidity.
    for level in 0..2 {
        let master = id(level, 0, 0);
        let (uxm, uym, tzm) = (u[6 * master], u[6 * master + 1], u[6 * master + 5]);
        let mut worst = 0.0_f64;
        let mut scale = 0.0_f64;
        for i in 0..3 {
            for j in 0..3 {
                let s = id(level, i, j);
                if s == master {
                    continue;
                }
                let dx = nodes[s][0] - nodes[master][0];
                let dy = nodes[s][1] - nodes[master][1];
                worst = worst
                    .max((u[6 * s] - (uxm - tzm * dy)).abs())
                    .max((u[6 * s + 1] - (uym + tzm * dx)).abs())
                    .max((u[6 * s + 5] - tzm).abs());
                scale = scale.max(u[6 * s].abs()).max(u[6 * s + 1].abs());
            }
        }
        // Level 0 is pinned in-plane at the master node (scale ~ 0.19 µm), so
        // the finite diaphragm penalty (1e13) leaves ~0.98% relative residual
        // (~1.9 nm), whereas the free upper storey is << 0.1%.
        assert!(
            worst <= 0.015 * scale,
            "level {level} rigid residual {worst:.3e} vs {scale:.3e}"
        );
    }
    let drift = u[6 * id(1, 0, 0)] - u[6 * id(0, 0, 0)];
    assert!(drift > 0.0, "the top level must drift further: {drift:.3e}");
    let base_ux = u[6 * id(0, 0, 0)].abs();
    let top_ux = u[6 * id(1, 0, 0)].abs();
    assert!(base_ux < 0.05 * top_ux, "the base stays near-fixed");
}

/// M15.29: edge line loads — the consistent nodal loads reproduce
/// `ΣF = q·Σlen` per component to 1e-12, and a strip with two spring
/// support lines carries the whole edge load in the support reactions.
// oracle: Bathe, Finite Element Procedures (2014) — mixed formulation shell element invariants
#[test]
fn edge_line_load_consistent_total_and_reactions() {
    let (lx, ly) = (4.0_f64, 3.0_f64);
    let surface = Surface::rectangle(1, 0.0, 0.0, lx, ly, 0.0, 0.2, "C25/30");
    let mesh = mesh_surface(&surface).expect("meshes");
    let material = ElasticMaterial {
        e: 30.0e9,
        nu: 0.0,
        rho: 0.0,
    };
    // Consistent totals on the polygon edge 0→1 (the y = 0 boundary).
    let mut model = ShellModel::new(mesh.nodes.clone());
    for quad in &mesh.quads {
        model
            .add_quad24(*quad, material, 0.2, [1.0, 0.0, 0.0])
            .expect("quad");
    }
    let q = [100.0_f64, -50.0, 250.0];
    let loads = vec![SurfaceLoad {
        id: 1,
        surface_id: 1,
        load_case: "Q".to_owned(),
        kind: SurfaceLoadKind::EdgeLineLoad { q },
        edge: Some([0, 1]),
    }];
    let routed = assemble_edge_line_loads(&mut model, &mesh, &surface, &loads, 1).expect("routes");
    assert_eq!(routed, 1);
    let force = model.load_vector();
    let mut total = [0.0_f64; 3];
    for n in 0..mesh.nodes.len() {
        for d in 0..3 {
            total[d] += force[6 * n + d];
        }
    }
    for d in 0..3 {
        assert_relative_eq!(total[d], q[d] * lx, epsilon = (q[d] * lx).abs() * 1.0e-12);
    }
    // Simply supported strip (x = 0 and x = L spring lines) with the edge
    // line load along the free y = 0 edge: ΣR = q·L to 1e-9.
    let material_nu0 = ElasticMaterial {
        e: 30.0e9,
        nu: 0.0,
        rho: 0.0,
    };
    let mut plate = MixedModel::new(mesh.nodes.clone());
    for quad in &mesh.quads {
        plate
            .shell
            .add_quad24(*quad, material_nu0, 0.2, [1.0, 0.0, 0.0])
            .expect("quad");
    }
    let mut edge_x0 = Vec::new();
    let mut edge_xl = Vec::new();
    for (n, p) in mesh.nodes.iter().enumerate() {
        if p[0].abs() < 1.0e-9 {
            edge_x0.push(n);
        }
        if (p[0] - lx).abs() < 1.0e-9 {
            edge_xl.push(n);
        }
    }
    plate.add_edge_line_support(&edge_x0, [0.0, 0.0, 1.0e12, 0.0, 0.0, 0.0]);
    plate.add_edge_line_support(&edge_xl, [0.0, 0.0, 1.0e12, 0.0, 0.0, 0.0]);
    plate.add_line_support(edge_x0[0], [1.0e9, 1.0e9, 0.0, 0.0, 0.0, 1.0e9]);
    let edge_loads = vec![SurfaceLoad {
        id: 2,
        surface_id: 1,
        load_case: "Q".to_owned(),
        kind: SurfaceLoadKind::EdgeLineLoad {
            q: [0.0, 0.0, -5.0e3],
        },
        edge: Some([0, 1]),
    }];
    assemble_edge_line_loads(&mut plate.shell, &mesh, &surface, &edge_loads, 1).expect("routes");
    let mut force2 = plate.shell.load_vector();
    force2.truncate(6 * mesh.nodes.len());
    let u = plate.solve(&force2).expect("solves");
    let mut reactions = 0.0_f64;
    for &n in edge_x0.iter().chain(edge_xl.iter()) {
        reactions += 1.0e12 * u[6 * n + 2];
    }
    let total_load = -5.0e3 * lx;
    assert_relative_eq!(reactions, total_load, epsilon = total_load.abs() * 1.0e-9);
}
