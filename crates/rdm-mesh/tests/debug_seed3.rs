//! Temporary debug dump for proptest seed 3 (removed once green).

use rdm_mesh::triangulate_constrained;

// oracle: mesh-quality invariant (internal contract, no external fixture)
#[test]
fn debug_seed_three_dump() {
    let points: Vec<[f64; 2]> = vec![
        [0.0, 0.0],
        [0.0, 2.0],
        [0.0, 11.0],
        [1.0, 3.0],
        [1.0, 11.0],
        [3.0, 15.0],
        [7.0, 6.0],
        [8.0, 16.0],
        [9.0, 4.0],
        [9.0, 14.0],
        [12.0, 1.0],
        [14.0, 15.0],
        [16.0, 15.0],
    ];
    match triangulate_constrained(&points, &[]) {
        Ok(mesh) => {
            let mut edges = std::collections::BTreeSet::new();
            let mut verts = std::collections::BTreeSet::new();
            for t in &mesh.triangles {
                for k in 0..3 {
                    edges.insert((t[k].min(t[(k + 1) % 3]), t[k].max(t[(k + 1) % 3])));
                    verts.insert(t[k]);
                }
                let area2 = {
                    let (a, b, c) = (
                        mesh.vertices[t[0]],
                        mesh.vertices[t[1]],
                        mesh.vertices[t[2]],
                    );
                    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
                };
                println!("tri {t:?} area2={area2:.3}");
            }
            println!(
                "V={} E={} F={} V-E+F={}",
                verts.len(),
                edges.len(),
                mesh.triangles.len(),
                verts.len() as i64 - edges.len() as i64 + mesh.triangles.len() as i64
            );
        }
        Err(e) => println!("ERR: {e}"),
    }
}
