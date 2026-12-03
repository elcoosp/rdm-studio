//! Deterministic reproduction of the saved proptest regression cases for
//! the constrained CDT (used to debug `segment ... crosses no triangle`).

use rdm_mesh::triangulate_constrained;

fn check(points: &[[f64; 2]], constraints: &[(usize, usize)], label: &str) {
    match triangulate_constrained(points, constraints) {
        Ok(mesh) => {
            println!("{label}: OK ({} triangles)", mesh.triangles.len());
        }
        Err(e) => {
            panic!("{label}: FAILED with {e}");
        }
    }
}

// oracle: mesh-generation reproducibility invariant (internal contract, no external fixture)
#[test]
fn saved_seed_one_31_points() {
    let points: Vec<[f64; 2]> = vec![
        [0.0, 10.0],
        [0.0, 15.0],
        [1.0, 5.0],
        [1.0, 6.0],
        [2.0, 2.0],
        [3.0, 7.0],
        [4.0, 10.0],
        [5.0, 5.0],
        [6.0, 3.0],
        [6.0, 7.0],
        [6.0, 16.0],
        [7.0, 3.0],
        [7.0, 12.0],
        [7.0, 14.0],
        [9.0, 6.0],
        [10.0, 10.0],
        [10.0, 14.0],
        [13.0, 0.0],
        [14.0, 6.0],
        [14.0, 7.0],
        [14.0, 13.0],
        [14.0, 14.0],
        [15.0, 0.0],
        [15.0, 1.0],
        [15.0, 15.0],
        [15.0, 16.0],
        [16.0, 0.0],
        [17.0, 3.0],
        [17.0, 9.0],
        [17.0, 14.0],
        [17.0, 16.0],
    ];
    check(&points, &[(24, 6), (30, 1)], "seed_one");
}

// oracle: mesh-generation reproducibility invariant (internal contract, no external fixture)
#[test]
fn saved_seed_two_3_points() {
    let points: Vec<[f64; 2]> = vec![[0.0, 8.0], [5.0, 6.0], [17.0, 1.0]];
    check(&points, &[], "seed_two");
}
