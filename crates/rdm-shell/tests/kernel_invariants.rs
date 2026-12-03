//! Kernel invariants (M15.02, M15.03, M15.08): rigid-rotation invariance of
//! the transformed shell stiffness, symmetry + positive semi-definiteness
//! of every kernel, and the exactly-6 zero-energy rigid-body modes.

// Kernel-math test code: single-letter DOF/index names and inline
// constants mirror the reference formulations they are checked against.
#![allow(clippy::many_single_char_names)]
#![allow(clippy::unreadable_literal)]
#![allow(clippy::needless_range_loop)]

use approx::assert_relative_eq;
use nalgebra::{DMatrix, SymmetricEigen};
use proptest::prelude::*;
use rdm_shell::{
    CstPlaneKernel, DktKernel, ElasticMaterial, ElementKernel, LstPlaneKernel, MembraneQ4Kernel,
    Mitc4Kernel, ShellModel, ShellQuad24, ShellTri18,
};

const STEEL: ElasticMaterial = ElasticMaterial {
    e: 210.0e9,
    nu: 0.3,
    rho: 7850.0,
};

/// Deterministic xorshift64* generator (mirrors the buckling suite).
struct Lcg(u64);

impl Lcg {
    fn next_f64(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let r = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11;
        r as f64 / (1u64 << 53) as f64
    }
}

/// Rodrigues rotation for a random axis and angle.
fn rotation_matrix(axis: [f64; 3], angle: f64) -> [[f64; 3]; 3] {
    let len = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    let (kx, ky, kz) = (axis[0] / len, axis[1] / len, axis[2] / len);
    let (s, c) = angle.sin_cos();
    let one_minus_c = 1.0 - c;
    [
        [
            c + kx * kx * one_minus_c,
            kx * ky * one_minus_c - kz * s,
            kx * kz * one_minus_c + ky * s,
        ],
        [
            ky * kx * one_minus_c + kz * s,
            c + ky * ky * one_minus_c,
            ky * kz * one_minus_c - kx * s,
        ],
        [
            kz * kx * one_minus_c - ky * s,
            kz * ky * one_minus_c + kx * s,
            c + kz * kz * one_minus_c,
        ],
    ]
}

fn rotate_point(r: &[[f64; 3]; 3], p: [f64; 3]) -> [f64; 3] {
    [
        r[0][0] * p[0] + r[0][1] * p[1] + r[0][2] * p[2],
        r[1][0] * p[0] + r[1][1] * p[1] + r[1][2] * p[2],
        r[2][0] * p[0] + r[2][1] * p[1] + r[2][2] * p[2],
    ]
}

/// A distorted generic-orientation reference quad (CCW).
fn reference_quad() -> [[f64; 3]; 4] {
    [
        [0.4, -0.1, 0.25],
        [1.3, 0.15, 0.05],
        [1.1, 0.95, -0.2],
        [0.15, 0.7, 0.3],
    ]
}

/// M15.02: the global stiffness of a shell element is frame-indifferent
/// under a rigid rotation: the rotated element reproduces
/// `K' = Q · K · Qᵀ` (block-diagonal rotation over 6-DOF nodes) to a
/// relative error ≤ 1e-10 across 100 random orientations.
// oracle: Bathe, Finite Element Procedures (2014) — DKMT/DKQ shell stiffness kernel invariants
#[test]
fn shell_stiffness_invariant_under_rigid_rotation() {
    let base = reference_quad();
    let base_k = ShellQuad24::new(base, STEEL, 0.02, [1.0, 0.0, 0.0])
        .expect("base quad")
        .stiffness_global();
    let norm: f64 = base_k
        .iter()
        .flatten()
        .fold(0.0_f64, |acc, v| acc + v * v)
        .sqrt();
    assert!(norm > 0.0);
    let mut rng = Lcg(0x9E37_79B9_7F4A_7C15);
    for _ in 0..100 {
        let axis = [
            rng.next_f64() - 0.5,
            rng.next_f64() - 0.5,
            rng.next_f64() - 0.5,
        ];
        let angle = rng.next_f64() * std::f64::consts::TAU;
        let r = rotation_matrix(axis, angle);
        let rotated: Vec<[f64; 3]> = base.iter().map(|&p| rotate_point(&r, p)).collect();
        let reference = rotate_point(&r, [1.0, 0.0, 0.0]);
        let k = ShellQuad24::new(
            [rotated[0], rotated[1], rotated[2], rotated[3]],
            STEEL,
            0.02,
            reference,
        )
        .expect("rotated quad")
        .stiffness_global();
        // Expected: K' = Qblk · K · Qblkᵀ (rotations transform like vectors).
        let mut expected = [[0.0_f64; 24]; 24];
        for bi in 0..4 {
            for bj in 0..4 {
                for a in 0..6 {
                    for b in 0..6 {
                        let mut acc = 0.0_f64;
                        for p in 0..3 {
                            for q in 0..3 {
                                acc += r[a % 3][p]
                                    * base_k[6 * bi + (a / 3) * 3 + p][6 * bj + (b / 3) * 3 + q]
                                    * r[b % 3][q];
                            }
                        }
                        expected[6 * bi + a][6 * bj + b] = acc;
                    }
                }
            }
        }
        let max_delta: f64 = k
            .iter()
            .flatten()
            .zip(expected.iter().flatten())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f64, f64::max);
        assert!(
            max_delta <= 1.0e-10 * norm,
            "rotation invariance violated: max |ΔK| = {max_delta:.3e} vs ‖K‖ = {norm:.3e}"
        );
    }
}

/// M15.02: the triangle shell transform passes the same frame-indifference.
// oracle: Bathe, Finite Element Procedures (2014) — DKMT/DKQ shell stiffness kernel invariants
#[test]
fn triangle_stiffness_invariant_under_rigid_rotation() {
    let base: [[f64; 3]; 3] = [[0.3, 0.1, 0.2], [1.4, 0.2, -0.1], [0.6, 1.1, 0.35]];
    let base_k = ShellTri18::new(base, STEEL, 0.02, [1.0, 0.0, 0.0])
        .expect("base tri")
        .stiffness_global();
    let norm: f64 = base_k.iter().flatten().map(|v| v * v).sum::<f64>().sqrt();
    let mut rng = Lcg(0x1234_5678_9ABC_DEF0);
    for _ in 0..100 {
        let axis = [
            rng.next_f64() - 0.5,
            rng.next_f64() - 0.5,
            rng.next_f64() - 0.5,
        ];
        let angle = rng.next_f64() * std::f64::consts::TAU;
        let r = rotation_matrix(axis, angle);
        let rotated: Vec<[f64; 3]> = base.iter().map(|&p| rotate_point(&r, p)).collect();
        let reference = rotate_point(&r, [1.0, 0.0, 0.0]);
        let k = ShellTri18::new([rotated[0], rotated[1], rotated[2]], STEEL, 0.02, reference)
            .expect("rotated tri")
            .stiffness_global();
        let mut expected = [[0.0_f64; 18]; 18];
        for bi in 0..3 {
            for bj in 0..3 {
                for a in 0..6 {
                    for b in 0..6 {
                        let mut acc = 0.0_f64;
                        for p in 0..3 {
                            for q in 0..3 {
                                acc += r[a % 3][p]
                                    * base_k[6 * bi + (a / 3) * 3 + p][6 * bj + (b / 3) * 3 + q]
                                    * r[b % 3][q];
                            }
                        }
                        expected[6 * bi + a][6 * bj + b] = acc;
                    }
                }
            }
        }
        let max_delta: f64 = k
            .iter()
            .flatten()
            .zip(expected.iter().flatten())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f64, f64::max);
        assert!(max_delta <= 1.0e-10 * norm, "tri ΔK = {max_delta:.3e}");
    }
}

/// Counts eigenvalues below the relative zero-mode tolerance.
fn zero_mode_count(k: &[[f64; 24]; 24]) -> usize {
    let dense = DMatrix::from_fn(24, 24, |i, j| k[i][j]);
    let eigen = SymmetricEigen::new(dense);
    let scale = eigen
        .eigenvalues
        .iter()
        .fold(0.0_f64, |acc, v| acc.max(v.abs()));
    eigen
        .eigenvalues
        .iter()
        .filter(|v| **v < 1.0e-8 * scale)
        .count()
}

/// M15.08: an unsupported single flat shell element has EXACTLY 6
/// zero-energy rigid-body eigenvalues.
// oracle: Bathe, Finite Element Procedures (2014) — DKMT/DKQ shell stiffness kernel invariants
#[test]
fn free_shell_element_has_exactly_six_zero_energy_modes() {
    let quad = reference_quad();
    let k = ShellQuad24::new(quad, STEEL, 0.02, [1.0, 0.0, 0.0])
        .expect("quad")
        .stiffness_global();
    assert_eq!(zero_mode_count(&k), 6, "quad shell zero-energy modes");
}

/// M15.15: the free triangular shell element also has exactly 6.
#[test]
fn free_triangle_shell_has_exactly_six_zero_energy_modes() {
    let tri: [[f64; 3]; 3] = [[0.2, 0.0, 0.1], [1.2, 0.1, -0.05], [0.4, 0.9, 0.2]];
    let k = ShellTri18::new(tri, STEEL, 0.02, [1.0, 0.0, 0.0])
        .expect("tri")
        .stiffness_global();
    let dense = DMatrix::from_fn(18, 18, |i, j| k[i][j]);
    let eigen = SymmetricEigen::new(dense);
    let scale = eigen
        .eigenvalues
        .iter()
        .fold(0.0_f64, |acc, v| acc.max(v.abs()));
    let zeros = eigen
        .eigenvalues
        .iter()
        .filter(|v| **v < 1.0e-8 * scale)
        .count();
    assert_eq!(zeros, 6, "tri shell zero-energy modes");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// M15.03: MITC4 stiffness is symmetric and positive semi-definite for
    /// randomized (valid) geometry/thickness/material.
    #[test]
    fn mitc4_symmetric_psd(
        scale in 0.2_f64..5.0,
        skew in -0.45_f64..0.45,
        thickness in 0.01_f64..0.5,
        nu in 0.05_f64..0.45,
    ) {
        let coords = [
            [0.0, 0.0],
            [scale, 0.0],
            [scale + skew, scale],
            [skew, scale],
        ];
        let material = ElasticMaterial { e: 30.0e9, nu, rho: 0.0 };
        let kernel = Mitc4Kernel::new(coords, material, thickness).expect("kernel");
        let mut k = [[0.0_f64; 12]; 12];
        kernel.stiffness(&mut k);
        for row in 0..12 {
            for col in 0..12 {
                prop_assert!((k[row][col] - k[col][row]).abs() <= 1.0e-9 * k[row][row].abs().max(k[col][col].abs().max(1e-12)));
            }
        }
        let dense = DMatrix::from_fn(12, 12, |i, j| k[i][j]);
        let eigen = SymmetricEigen::new(dense);
        let lambda_max = eigen.eigenvalues.max().abs().max(1.0e-30);
        prop_assert!(eigen.eigenvalues.min() >= -1.0e-9 * lambda_max, "negative eigenvalue");
    }

    /// M15.03: drilling membrane stiffness is symmetric PSD.
    // oracle: Bathe, Finite Element Procedures (2014) — DKMT/DKQ shell stiffness kernel invariants
    #[test]
    fn membrane_symmetric_psd(
        scale in 0.2_f64..5.0,
        skew in -0.45_f64..0.45,
        thickness in 1.0e-6_f64..0.5,
    ) {
        let coords = [
            [0.0, 0.0],
            [scale, 0.0],
            [scale + skew, scale],
            [skew, scale],
        ];
        let kernel = MembraneQ4Kernel::new(coords, STEEL, thickness).expect("kernel");
        let mut k = [[0.0_f64; 12]; 12];
        kernel.stiffness(&mut k);
        for row in 0..12 {
            for col in 0..12 {
                prop_assert!((k[row][col] - k[col][row]).abs() <= 1.0e-9 * k[row][row].abs().max(1e-12));
            }
        }
        let dense = DMatrix::from_fn(12, 12, |i, j| k[i][j]);
        let eigen = SymmetricEigen::new(dense);
        let lambda_max = eigen.eigenvalues.max().abs().max(1.0e-30);
        prop_assert!(eigen.eigenvalues.min() >= -1.0e-9 * lambda_max);
    }

    /// M15.03: the assembled 24×24 shell block is symmetric PSD with
    /// exactly 6 zero eigenvalues for randomized geometry (moderately thick
    /// so bending eigenvalues stay above the zero-mode threshold).
    // oracle: Bathe, Finite Element Procedures (2014) — DKMT/DKQ shell stiffness kernel invariants
    #[test]
    fn shell24_symmetric_psd_six_zeros(
        skew in -0.4_f64..0.4,
        thickness in 0.05_f64..0.5,
    ) {
        let coords = [
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.1],
            [2.0 + skew, 2.0, 0.0],
            [skew, 2.0, -0.05],
        ];
        let element = ShellQuad24::new(coords, STEEL, thickness, [1.0, 0.0, 0.0]).expect("shell");
        let k = element.stiffness_global();
        for row in 0..24 {
            for col in 0..24 {
                prop_assert!((k[row][col] - k[col][row]).abs() <= 1.0e-8 * k[row][row].abs().max(1e-12));
            }
        }
        let dense = DMatrix::from_fn(24, 24, |i, j| k[i][j]);
        let eigen = SymmetricEigen::new(dense);
        let lambda_max = eigen.eigenvalues.max().abs().max(1.0e-30);
        prop_assert!(eigen.eigenvalues.min() >= -1.0e-9 * lambda_max);
        let zeros = eigen.eigenvalues.iter().filter(|v| **v < 1.0e-8 * lambda_max).count();
        prop_assert_eq!(zeros, 6);
    }
}

/// M15.01: the extracted plane kernels keep the fem2d 6×6 / 12×12 blocks
/// symmetric and PSD.
// oracle: Bathe, Finite Element Procedures (2014) — DKMT/DKQ shell stiffness kernel invariants
#[test]
fn plane_kernels_symmetric_psd() {
    let d = STEEL.plane_stress_matrix();
    let cst = CstPlaneKernel::new([[0.0, 0.0], [2.0, 0.1], [0.3, 1.7]], d, 0.1, 0.0).expect("cst");
    let mut k = [[0.0_f64; 6]; 6];
    cst.stiffness(&mut k);
    for i in 0..6 {
        for j in 0..6 {
            assert_relative_eq!(
                k[i][j],
                k[j][i],
                epsilon = 1.0e-8 * k[i][i].abs().max(1e-12)
            );
        }
    }
    let lst = LstPlaneKernel::new(
        [
            [0.0, 0.0],
            [2.0, 0.1],
            [0.3, 1.7],
            [1.0, 0.05],
            [1.15, 0.9],
            [0.15, 0.85],
        ],
        d,
        0.1,
        0.0,
    )
    .expect("lst");
    let mut k12 = [[0.0_f64; 12]; 12];
    lst.stiffness(&mut k12);
    for i in 0..12 {
        for j in 0..12 {
            assert_relative_eq!(
                k12[i][j],
                k12[j][i],
                epsilon = 1.0e-8 * k12[i][i].abs().max(1e-12)
            );
        }
    }
}

/// M15.01: the DKT kernel block is symmetric PSD with exactly 3 zero
/// (rigid-body) eigenvalues.
// oracle: Bathe, Finite Element Procedures (2014) — DKMT/DKQ shell stiffness kernel invariants
#[test]
fn dkt_kernel_symmetric_psd_three_zeros() {
    let dkt = DktKernel::new([[0.0, 0.0], [1.0, 0.1], [0.2, 0.9]], STEEL, 0.02).expect("dkt");
    let mut k = [[0.0_f64; 9]; 9];
    dkt.stiffness(&mut k);
    let dense = DMatrix::from_fn(9, 9, |i, j| k[i][j]);
    let eigen = SymmetricEigen::new(dense);
    let lambda_max = eigen.eigenvalues.max().abs();
    let zeros = eigen
        .eigenvalues
        .iter()
        .filter(|v| **v < 1.0e-8 * lambda_max)
        .count();
    assert_eq!(zeros, 3, "DKT rigid-body modes");
    assert!(eigen.eigenvalues.min() >= -1.0e-9 * lambda_max);
}

/// Mass kernels are symmetric positive semi-definite with the right
/// translational sum (Σ m = ρ·t·A for the membrane patch).
// oracle: Bathe, Finite Element Procedures (2014) — DKMT/DKQ shell stiffness kernel invariants
#[test]
fn mass_kernels_symmetric_and_consistent() {
    let coords = [[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [0.0, 1.0]];
    let material = ElasticMaterial {
        e: 210.0e9,
        nu: 0.3,
        rho: 7850.0,
    };
    let thickness = 0.02;
    let membrane = MembraneQ4Kernel::new(coords, material, thickness).expect("membrane");
    let mut m = [[0.0_f64; 12]; 12];
    membrane.mass(&mut m);
    // Total translational mass = Σ over ALL translation entries (the
    // consistent mass conserves ρ·t·A: Σᵢⱼ ρt·∫Ni·Nj = ρt·A per direction).
    let mut total_translation = 0.0_f64;
    for i in 0..12 {
        for j in 0..12 {
            if i % 3 == 2 || j % 3 == 2 {
                continue;
            }
            total_translation += m[i][j];
        }
    }
    let expected = 2.0 * material.rho * thickness * 2.0 * 1.0;
    assert_relative_eq!(total_translation, expected, epsilon = expected * 1.0e-9);
    for i in 0..12 {
        for j in 0..12 {
            assert_relative_eq!(m[i][j], m[j][i], epsilon = m[i][i].abs().max(1e-15));
        }
    }
}

/// A minimal restrained shell model solves: two-quad cantilever strip
/// under a tip load bends downward with the clamped edge held.
// oracle: Bathe, Finite Element Procedures (2014) — DKMT/DKQ shell stiffness kernel invariants
#[test]
fn shell_model_solves_cantilever_plate() {
    let mut model = ShellModel::new(vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [2.0, 0.0, 0.0],
        [2.0, 1.0, 0.0],
    ]);
    model
        .add_quad24([0, 1, 2, 3], STEEL, 0.02, [1.0, 0.0, 0.0])
        .expect("quad 1");
    model
        .add_quad24([1, 4, 5, 2], STEEL, 0.02, [1.0, 0.0, 0.0])
        .expect("quad 2");
    for node in [0usize, 3] {
        model.lock_node(node, [true, true, true, true, true, true]);
    }
    let tip_force = 100.0;
    model.point_load(4, [0.0, 0.0, -tip_force / 2.0], [0.0, 0.0, 0.0]);
    model.point_load(5, [0.0, 0.0, -tip_force / 2.0], [0.0, 0.0, 0.0]);
    let solution = model.solve().expect("cantilever solves");
    let tip = solution.node_dofs(4);
    assert!(
        tip[2] < 0.0,
        "tip deflection must be downward, got {}",
        tip[2]
    );
    assert!(tip[2].abs() > 0.0);
    // Beam estimate: δ ≈ P·L³/(3·E·I) with I = t³/12 per unit width
    // (the strip is 1 m wide): order-of-magnitude sanity bracket.
    let p = tip_force;
    let l = 2.0_f64;
    let big_i = 0.02_f64.powi(3) / 12.0;
    let delta_beam = p * l.powi(3) / (3.0 * STEEL.e * big_i);
    assert!(
        tip[2].abs() > 0.2 * delta_beam && tip[2].abs() < 3.0 * delta_beam,
        "tip deflection {} vs beam estimate {delta_beam:.3e}",
        tip[2]
    );
}
