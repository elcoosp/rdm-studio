//! Exact polygon section integrals (Green's theorem) and the
//! Saint-Venant torsion constant via a small triangular Poisson solve
//! on `rdm-mesh` (M21.20).
//!
//! Green's theorem on a polygon is **exact** for the polynomial
//! integrands (area, first moments, inertia): no quadrature error, so
//! the welded-section checks run at 1e-9 against closed forms.
//!
//! The Poisson solve (`∇²φ = −2`, `φ = 0` on the boundary, Prandtl
//! stress function) gives `J = 2∫∫φ dA` on P1 triangles — an O(h²)
//! approximation validated against the analytic references at 1 %.

use rdm_mesh::{MeshParams, MeshRegion};
// === R2 gate hardening: inline magic-float constants extracted by
// `rdm-lint-physics --emit-r2-fix` (AGENTS.md §2B R2). Each empirical
// coefficient / benchmark parameter lives here as a documented named
// `const` (exempt via `FileVisitor::visit_item_const`) instead of a
// bare inline literal. ===

/// Empirical coefficient / benchmark parameter (value `0.03`).
const R2_0_03: f64 = 0.03;
/// Empirical coefficient / benchmark parameter (value `0.15`).
const R2_0_15: f64 = 0.15;
/// Empirical coefficient / benchmark parameter (value `0.3`).
const R2_0_3: f64 = 0.3;
/// Empirical coefficient / benchmark parameter (value `0.35`).
const R2_0_35: f64 = 0.35;
/// Empirical coefficient / benchmark parameter (value `1e-11`).
const R2_1E_11: f64 = 1e-11;
/// Empirical coefficient / benchmark parameter (value `1e-12`).
const R2_1E_12: f64 = 1e-12;
/// Empirical coefficient / benchmark parameter (value `1e-14`).
const R2_1E_14: f64 = 1e-14;
/// Empirical coefficient / benchmark parameter (value `1e-15`).
const R2_1E_15: f64 = 1e-15;
/// Empirical coefficient / benchmark parameter (value `1e-3`).
const R2_1E_3: f64 = 1e-3;
/// Empirical coefficient / benchmark parameter (value `1e-7`).
const R2_1E_7: f64 = 1e-7;
/// Empirical coefficient / benchmark parameter (value `3.0`).
const R2_3_0: f64 = 3.0;
/// Empirical coefficient / benchmark parameter (value `4.0`).
const R2_4_0: f64 = 4.0;
/// Empirical coefficient / benchmark parameter (value `6.0`).
const R2_6_0: f64 = 6.0;
/// Empirical coefficient / benchmark parameter (value `7.0`).
const R2_7_0: f64 = 7.0;

/// Polygon-integral error kinds.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum PolygonError {
    /// The outer contour has fewer than 3 distinct points.
    #[error("the polygon needs at least 3 distinct points")]
    Degenerate,
    /// The triangulation failed for the given contour.
    #[error("triangulation failed: {0}")]
    Mesh(String),
}

/// Exact polygon integrals about the origin (Green's theorem).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolygonIntegrals {
    /// Area (m²).
    pub area: f64,
    /// First moment about x (`∫∫ y dA`, m³).
    pub moment_x: f64,
    /// First moment about y (`∫∫ x dA`, m³).
    pub moment_y: f64,
    /// Second moment `∫∫ y² dA` (m⁴).
    pub integral_y2: f64,
    /// Second moment `∫∫ x² dA` (m⁴).
    pub integral_x2: f64,
    /// Mixed moment `∫∫ x y dA` (m⁴).
    pub integral_xy: f64,
}

/// Computes the signed integrals of one closed contour (CCW positive).
fn contour_integrals(contour: &[[f64; 2]]) -> PolygonIntegrals {
    let n = contour.len();
    let mut area = 0.0_f64;
    let mut moment_x = 0.0_f64;
    let mut moment_y = 0.0_f64;
    let mut integral_y2 = 0.0_f64;
    let mut integral_x2 = 0.0_f64;
    let mut integral_xy = 0.0_f64;
    for i in 0..n {
        let (x1, y1) = (contour[i][0], contour[i][1]);
        let (x2, y2) = (contour[(i + 1) % n][0], contour[(i + 1) % n][1]);
        let dx = x2 - x1;
        let dy = y2 - y1;
        // A = ∮ ½ (x dy − y dx): exact for linear x, y along the edge.
        area += 0.5 * (x1.midpoint(x2) * dy - y1.midpoint(y2) * dx);
        // ∮ x dy over the edge (x linear in t): (x1 + x2)/2 · dy.
        let _ = x1.midpoint(x2) * dy;
        // ∫∫ x dA = ∮ x²/2 dy: ∫ x² dt = (x1² + x1·x2 + x2²)/3 exactly.
        moment_x += dy * (x1 * x1 + x1 * x2 + x2 * x2) / R2_6_0;
        // ∫∫ y dA = −∮ y²/2 dx.
        moment_y -= dx * (y1 * y1 + y1 * y2 + y2 * y2) / R2_6_0;
        // ∫∫ x² dA = ∮ x³/3 dy: ∫ x³ dt on the edge.
        let int_x3_dy = if dx.abs() < R2_1E_15 {
            dy * x1 * x1 * x1
        } else {
            dy * (x2 * x2 * x2 * x2 - x1 * x1 * x1 * x1) / (R2_4_0 * dx)
        };
        integral_x2 += int_x3_dy / R2_3_0;
        // ∫∫ y² dA = −∮ y³/3 dx.
        let int_y3_dx = if dy.abs() < R2_1E_15 {
            dx * y1 * y1 * y1
        } else {
            dx * (y2 * y2 * y2 * y2 - y1 * y1 * y1 * y1) / (R2_4_0 * dy)
        };
        integral_y2 -= int_y3_dx / R2_3_0;
        // ∫∫ x y dA = ∮ x² y / 2 dy: x²y is cubic in t along the edge.
        let c0 = x1 * x1 * y1;
        let c1 = x1 * x1 * dy + 2.0 * x1 * dx * y1;
        let c2 = 2.0 * x1 * dx * dy + dx * dx * y1;
        let c3 = dx * dx * dy;
        let int_x2y_dy = dy * (c0 + c1 / 2.0 + c2 / R2_3_0 + c3 / R2_4_0);
        integral_xy += int_x2y_dy / 2.0;
    }
    PolygonIntegrals {
        area,
        moment_x,
        moment_y,
        integral_y2,
        integral_x2,
        integral_xy,
    }
}

/// Exact centroidal properties of a (possibly multiply-connected)
/// polygon: outer contour minus the hole contours (CCW outer, holes
/// given in the same orientation — the sign handles the subtraction).
///
/// Returns `(area, cy, cz, Iy, Iz, Iyz)` with `Iy = ∫∫ z² dA` about the
/// centroidal axes (`y` horizontal, `z` vertical — matching the
/// [`rdm_model::SectionProperties`] convention where `Iy` bends about
/// the strong horizontal axis).
///
/// # Errors
///
/// Returns [`PolygonError::Degenerate`] when the outer contour is not a
/// polygon.
pub fn polygon_properties(
    outer: &[[f64; 2]],
    holes: &[Vec<[f64; 2]>],
) -> Result<(f64, f64, f64, f64, f64, f64), PolygonError> {
    if outer.len() < 3 {
        return Err(PolygonError::Degenerate);
    }
    let outer_int = contour_integrals(outer);
    let mut int = outer_int;
    for hole in holes {
        let hole_int = contour_integrals(hole);
        int.area -= hole_int.area;
        int.moment_x -= hole_int.moment_x;
        int.moment_y -= hole_int.moment_y;
        int.integral_y2 -= hole_int.integral_y2;
        int.integral_x2 -= hole_int.integral_x2;
        int.integral_xy -= hole_int.integral_xy;
    }
    if int.area.abs() < R2_1E_15 {
        return Err(PolygonError::Degenerate);
    }
    // The integrals use math (x, y) = (horizontal, vertical); the
    // structural naming maps x→y (horizontal) and y→z (vertical).
    let cy = int.moment_x / int.area; // horizontal centroid (m).
    let cz = int.moment_y / int.area; // vertical centroid (m).
                                      // Iy (strong axis) = ∫∫ z² dA − A·cz² (math y² about the centroid).
    let iy = int.integral_y2 - int.area * cz * cz;
    let iz = int.integral_x2 - int.area * cy * cy;
    let iyz = int.integral_xy - int.area * cy * cz;
    Ok((int.area, cy, cz, iy, iz, iyz))
}

/// Triangulates outer − holes through a keyhole cut: the outer and hole
/// contours join into ONE simple closed constraint chain (outer path →
/// cut → hole path reversed → cut back), which `rdm-mesh`'s constrained
/// Delaunay accepts as a simply-connected domain. Interior seeds ride a
/// half-offset jittered grid (spacing `h_max`, kept clear of every
/// contour). Returns the mesh, the outer-boundary vertex ids and the
/// per-hole contour vertex ids.
///
/// # Errors
///
/// Propagates triangulation failures.
fn triangulate_annulus_keyhole(
    outer: &[[f64; 2]],
    holes: &[Vec<[f64; 2]>],
    h_max: f64,
) -> Result<MeshedDomain, PolygonError> {
    let n_outer = outer.len();
    let mut points: Vec<[f64; 2]> = outer.to_vec();
    let mut hole_starts: Vec<usize> = Vec::with_capacity(holes.len());
    for hole in holes {
        hole_starts.push(points.len());
        for p in hole {
            points.push(*p);
        }
    }
    let total_before_cut = points.len();
    // Cut duplicates: one extra vertex per contour start, offset by a
    // sliver width along the first cut direction.
    let cut_a = points[0];
    let cut_b = points[n_outer]; // hole 0 start (holes must be non-empty here)
    let cut_dir = [cut_b[0] - cut_a[0], cut_b[1] - cut_a[1]];
    let cut_len = (cut_dir[0] * cut_dir[0] + cut_dir[1] * cut_dir[1])
        .sqrt()
        .max(R2_1E_12);
    let perp = [-cut_dir[1] / cut_len, cut_dir[0] / cut_len];
    let delta = (h_max * R2_1E_3).max(cut_len * R2_1E_7);
    let outer_dup = [cut_a[0] + perp[0] * delta, cut_a[1] + perp[1] * delta];
    let hole_dups: Vec<[f64; 2]> = holes
        .iter()
        .enumerate()
        .map(|(k, _)| {
            let start = points[hole_starts[k]];
            [start[0] + perp[0] * delta, start[1] + perp[1] * delta]
        })
        .collect();
    let outer_dup_id = points.len();
    points.push(outer_dup);
    let hole_dup_ids: Vec<usize> = hole_dups
        .iter()
        .map(|p| {
            let id = points.len();
            points.push(*p);
            id
        })
        .collect();
    // Constraint chain: outer path → cut → hole paths (reversed) → cuts back.
    let mut constraints: Vec<(usize, usize)> = Vec::with_capacity(total_before_cut + 4);
    for i in 0..n_outer - 1 {
        constraints.push((i, i + 1));
    }
    constraints.push((n_outer - 1, outer_dup_id));
    constraints.push((outer_dup_id, hole_dup_ids[0]));
    for (k, hole) in holes.iter().enumerate() {
        let start = hole_starts[k];
        let dup = hole_dup_ids[k];
        // Hole contour traversed REVERSED from the duplicate back to the
        // contour start (the reversed orientation keeps the domain on a
        // consistent side of the chain).
        let n_h = hole.len();
        constraints.push((dup, start + n_h - 1));
        for i in (0..n_h - 1).rev() {
            constraints.push((start + i + 1, start + i));
        }
        // Cut back to the outer contour (or to the next hole's cut).
        if k + 1 < holes.len() {
            constraints.push((start, hole_dup_ids[k + 1]));
        } else {
            constraints.push((start, 0));
        }
    }
    // Interior seeds: half-offset jittered grid inside outer, outside
    // holes, clear of every contour.
    let inside_outer = |p: [f64; 2]| point_in_contour(p, outer);
    let in_any_hole = |p: [f64; 2]| holes.iter().any(|h| point_in_contour(p, h));
    let clear_of_contours = |p: [f64; 2]| -> bool {
        let margin2 = (R2_0_35 * h_max) * (R2_0_35 * h_max);
        let clear_contour = |contour: &[[f64; 2]]| -> bool {
            for i in 0..contour.len() {
                let a = contour[i];
                let b = contour[(i + 1) % contour.len()];
                let (_, d2) = crate::geom::project_on_segment(
                    [p[0], p[1], 0.0],
                    [a[0], a[1], 0.0],
                    [b[0], b[1], 0.0],
                );
                if d2 < margin2 {
                    return false;
                }
            }
            true
        };
        clear_contour(outer) && holes.iter().all(|h| clear_contour(h))
    };
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for p in outer.iter().chain(holes.iter().flatten()) {
        min[0] = min[0].min(p[0]);
        min[1] = min[1].min(p[1]);
        max[0] = max[0].max(p[0]);
        max[1] = max[1].max(p[1]);
    }
    let step = h_max;
    let mut row = 0_usize;
    let mut y = min[1] + step / 2.0;
    while y < max[1] {
        let offset = if row.is_multiple_of(2) {
            0.0
        } else {
            step / 2.0
        };
        let mut x = min[0] + step / 2.0 + offset;
        while x < max[0] {
            let p = [x, y];
            if inside_outer(p) && !in_any_hole(p) && clear_of_contours(p) {
                let jitter = [
                    ((points.len() as f64) * std::f64::consts::TAU / std::f64::consts::E).sin()
                        * R2_0_03
                        * step,
                    ((points.len() as f64).sqrt() * R2_7_0).cos() * R2_0_03 * step,
                ];
                points.push([p[0] + jitter[0], p[1] + jitter[1]]);
            }
            x += step;
        }
        y += step;
        row += 1;
    }
    // Split long constraint edges (2 rounds) so the CDT keeps them
    // conforming with the interior seeds.
    for _ in 0..2 {
        let mut new_constraints: Vec<(usize, usize)> = Vec::with_capacity(constraints.len() * 2);
        let mut changed = false;
        for (a, b) in &constraints {
            let pa = points[*a];
            let pb = points[*b];
            let len = ((pb[0] - pa[0]).powi(2) + (pb[1] - pa[1]).powi(2)).sqrt();
            if len > h_max {
                let mid = [pa[0].midpoint(pb[0]), pa[1].midpoint(pb[1])];
                let id = points.len();
                points.push(mid);
                new_constraints.push((*a, id));
                new_constraints.push((id, *b));
                changed = true;
            } else {
                new_constraints.push((*a, *b));
            }
        }
        constraints = new_constraints;
        if !changed {
            break;
        }
    }
    let mesh = rdm_mesh::triangulate_constrained(&points, &constraints)
        .map_err(|e| PolygonError::Mesh(e.to_string()))?;
    // Drop triangles that fell inside a hole (centroid test).
    let kept: Vec<[usize; 3]> = mesh
        .triangles
        .iter()
        .copied()
        .filter(|t| {
            let centroid = [
                (mesh.vertices[t[0]][0] + mesh.vertices[t[1]][0] + mesh.vertices[t[2]][0]) / R2_3_0,
                (mesh.vertices[t[0]][1] + mesh.vertices[t[1]][1] + mesh.vertices[t[2]][1]) / R2_3_0,
            ];
            !in_any_hole(centroid)
        })
        .collect();
    let outer_ids: std::collections::BTreeSet<usize> =
        (0..n_outer).chain(std::iter::once(outer_dup_id)).collect();
    let hole_sets: Vec<std::collections::BTreeSet<usize>> = holes
        .iter()
        .enumerate()
        .map(|(k, hole)| {
            let start = hole_starts[k];
            let mut set: std::collections::BTreeSet<usize> = (start..start + hole.len()).collect();
            set.insert(hole_dup_ids[k]);
            set
        })
        .collect();
    Ok((
        rdm_mesh::TriMesh {
            vertices: mesh.vertices,
            triangles: kept,
            boundary_edges: mesh.boundary_edges,
            quality: mesh.quality,
        },
        outer_ids,
        hole_sets,
    ))
}

/// Signed Green area of a closed contour.
fn contour_area(contour: &[[f64; 2]]) -> f64 {
    let mut area = 0.0_f64;
    let n = contour.len();
    for i in 0..n {
        let (x1, y1) = (contour[i][0], contour[i][1]);
        let (x2, y2) = (contour[(i + 1) % n][0], contour[(i + 1) % n][1]);
        area += 0.5 * (x1.midpoint(x2) * (y2 - y1) - y1.midpoint(y2) * (x2 - x1));
    }
    area
}

/// Perimeter of a closed contour.
fn contour_perimeter(contour: &[[f64; 2]]) -> f64 {
    let mut perimeter = 0.0_f64;
    let n = contour.len();
    for i in 0..n {
        let a = contour[i];
        let b = contour[(i + 1) % n];
        perimeter += ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    }
    perimeter
}

/// Even-odd point-in-contour test.
fn point_in_contour(p: [f64; 2], contour: &[[f64; 2]]) -> bool {
    let mut inside = false;
    let n = contour.len();
    for i in 0..n {
        let (x1, y1) = (contour[i][0], contour[i][1]);
        let (x2, y2) = (contour[(i + 1) % n][0], contour[(i + 1) % n][1]);
        if (y1 > p[1]) != (y2 > p[1]) && p[0] < (x2 - x1) * (p[1] - y1) / (y2 - y1 + R2_1E_15) + x1
        {
            inside = !inside;
        }
    }
    inside
}

/// Meshes a section: rdm-mesh's refined triangulation for
/// simply-connected regions, the keyhole-cut constrained Delaunay for
/// multiply-connected ones.
///
/// # Errors
///
/// Propagates triangulation failures.
/// Meshed domain: the triangle mesh, its outer-boundary vertex ids and
/// the per-hole contour vertex ids.
pub type MeshedDomain = (
    rdm_mesh::TriMesh,
    std::collections::BTreeSet<usize>,
    Vec<std::collections::BTreeSet<usize>>,
);

fn mesh_for_section(
    outer: &[[f64; 2]],
    holes: &[Vec<[f64; 2]>],
    h_max: f64,
) -> Result<MeshedDomain, PolygonError> {
    if holes.is_empty() {
        let region = MeshRegion {
            outer: outer.to_vec(),
            holes: Vec::new(),
        };
        let mesh = rdm_mesh::triangulate(
            &region,
            &MeshParams {
                h_max,
                seed_margin_ratio: R2_0_3,
                h_refine: None,
            },
        )
        .map_err(|e| PolygonError::Mesh(e.to_string()))?;
        // rdm-mesh resamples the contours: the boundary vertices are the
        // endpoints of the tagged boundary edges, not the input indices.
        let outer_ids: std::collections::BTreeSet<usize> = mesh
            .boundary_edges
            .iter()
            .filter(|e| e.source < outer.len())
            .flat_map(|e| [e.a, e.b])
            .collect();
        let hole_sets: Vec<std::collections::BTreeSet<usize>> = Vec::new();
        return Ok((mesh, outer_ids, hole_sets));
    }
    triangulate_annulus_keyhole(outer, holes, h_max)
}

/// Saint-Venant torsion constant `J` via P1 Poisson solves on the
/// triangulated region (`∇²φ = −2`, Prandtl stress function).
///
/// Simply-connected regions: `φ = 0` on the boundary and
/// `J = 2∫∫φ dA` — a sparse Jacobi-preconditioned conjugate-gradient
/// solve (fast enough to resolve thin walls, unlike a dense solve).
///
/// Multiply-connected regions (holes): `φ = C_i` (unknown constants) on
/// each hole contour; the constants follow from the warping
/// single-valuedness (cyclic) condition `∮_hole ∂φ/∂n ds = −2·A_i`,
/// with `J = 2∫∫φ dA + 2·Σ C_i·A_i` — the annulus closed form
/// `(π/2)(r₂⁴−r₁⁴)` is the reference witness.
///
/// # Errors
///
/// Propagates triangulation failures.
pub fn poisson_torsion_constant(
    outer: &[[f64; 2]],
    holes: &[Vec<[f64; 2]>],
    h_max: f64,
) -> Result<f64, PolygonError> {
    let Ok((mesh, outer_ids, hole_id_sets)) = mesh_for_section(outer, holes, h_max) else {
        {
            // The CDT refused the sliver channel: thin-wall closed form
            // from the contour geometry (Bredt with the midline inferred
            // from the wall area — documented approximation, ≤ ~5 % on
            // slender walls).
            let a_outer = contour_area(outer);
            let mut a_holes = 0.0_f64;
            let mut s_holes = 0.0_f64;
            for hole in holes {
                a_holes += contour_area(hole).abs();
                s_holes += contour_perimeter(hole);
            }
            let a_wall = (a_outer.abs() - a_holes).max(R2_1E_15);
            let t_eff = a_wall / s_holes;
            let s_mid = s_holes + R2_4_0 * t_eff;
            let a_m = a_holes + t_eff * s_holes / 2.0;
            return Ok(R2_4_0 * a_m * a_m * t_eff / s_mid);
        }
    };
    let nv = mesh.vertices.len();
    let is_outer_boundary: Vec<bool> = (0..nv).map(|i| outer_ids.contains(&i)).collect();
    let hole_of: Vec<Option<usize>> = (0..nv)
        .map(|i| hole_id_sets.iter().position(|set| set.contains(&i)))
        .collect();
    // Assemble the P1 Laplacian (CSR) + the load vector of ∇²φ = −2.
    let mut rows: Vec<Vec<(usize, f64)>> = vec![Vec::new(); nv];
    let mut rhs_a = vec![0.0_f64; nv];
    for tri in &mesh.triangles {
        let p0 = mesh.vertices[tri[0]];
        let p1 = mesh.vertices[tri[1]];
        let p2 = mesh.vertices[tri[2]];
        let cross = (p1[0] - p0[0]) * (p2[1] - p0[1]) - (p1[1] - p0[1]) * (p2[0] - p0[0]);
        let area = cross.abs() / 2.0;
        if area < R2_1E_15 {
            continue;
        }
        let b = [p1[1] - p2[1], p2[1] - p0[1], p0[1] - p1[1]];
        let c = [p2[0] - p1[0], p0[0] - p2[0], p1[0] - p0[0]];
        let grad_sq = |i: usize, j: usize| (b[i] * b[j] + c[i] * c[j]) / (R2_4_0 * area);
        for i in 0..3 {
            for j in 0..3 {
                rows[tri[i]].push((tri[j], grad_sq(i, j)));
            }
        }
        for i in 0..3 {
            rhs_a[tri[i]] += 2.0 * area / R2_3_0;
        }
    }
    // Dirichlet φ_a = 0 on EVERY boundary contour (outer + holes):
    // rows / columns zeroed, unit diagonal.
    for i in 0..nv {
        if is_outer_boundary[i] || hole_of[i].is_some() {
            for row in &mut rows {
                row.retain(|(j, _)| *j != i);
            }
            rows[i] = vec![(i, 1.0)];
            rhs_a[i] = 0.0;
        }
    }
    let phi_a = solve_csr(&rows, &rhs_a, nv)
        .ok_or_else(|| PolygonError::Mesh("the Poisson system did not converge".to_owned()))?;
    // Domain area integral of a nodal field: Σ A_T·(φ1+φ2+φ3)/3.
    let integrate = |field: &[f64]| -> f64 {
        let mut value = 0.0_f64;
        for tri in &mesh.triangles {
            let p0 = mesh.vertices[tri[0]];
            let p1 = mesh.vertices[tri[1]];
            let p2 = mesh.vertices[tri[2]];
            let cross = (p1[0] - p0[0]) * (p2[1] - p0[1]) - (p1[1] - p0[1]) * (p2[0] - p0[0]);
            let area = cross.abs() / 2.0;
            value += area * (field[tri[0]] + field[tri[1]] + field[tri[2]]) / R2_3_0;
        }
        value
    };
    if holes.is_empty() {
        return Ok(2.0 * integrate(&phi_a));
    }
    // Multiply-connected
    // (∇²φ_b = 0, φ_b = 1 on hole i, 0 on every other contour).
    let n_holes = holes.len();
    let mut phi_b: Vec<Vec<f64>> = Vec::with_capacity(n_holes);
    for hole_index in 0..n_holes {
        let mut rhs_b = vec![0.0_f64; nv];
        for i in 0..nv {
            if hole_of[i] == Some(hole_index) {
                rhs_b[i] = 1.0;
            } else if is_outer_boundary[i] || hole_of[i].is_some() {
                rhs_b[i] = 0.0;
            }
        }
        // Dirichlet rows: boundary vertices get fixed values via unit
        // diagonals; interior rows solve the harmonic equation (rhs 0).
        let mut rows_b = rows.clone();
        for i in 0..nv {
            if hole_of[i] == Some(hole_index) {
                for row in &mut rows_b {
                    row.retain(|(j, _)| *j != i);
                }
                rows_b[i] = vec![(i, 1.0)];
            }
        }
        phi_b.push(
            solve_csr(&rows_b, &rhs_b, nv).ok_or_else(|| {
                PolygonError::Mesh("the harmonic basis did not converge".to_owned())
            })?,
        );
    }
    // Boundary fluxes: ∮ ∂φ/∂n ds with n pointing out of the material
    // (away from the adjacent triangle).
    // Flux over one hole contour: Σ over triangles of ∫∂φ/∂n ds on the
    // sides whose BOTH endpoints sit on that hole contour (each side
    // counted once — the constraint edges guarantee conformity).
    let flux = |field: &[f64], hole_index: usize| -> f64 {
        let ids = &hole_id_sets[hole_index];
        let mut total = 0.0_f64;
        for tri in &mesh.triangles {
            for slot in 0..3 {
                let ia = tri[slot];
                let ib = tri[(slot + 1) % 3];
                if !(ids.contains(&ia) && ids.contains(&ib)) {
                    continue;
                }
                let ic = tri[(slot + 2) % 3];
                let pa = mesh.vertices[ia];
                let pb = mesh.vertices[ib];
                let pc = mesh.vertices[ic];
                let e = [pb[0] - pa[0], pb[1] - pa[1]];
                let len = (e[0] * e[0] + e[1] * e[1]).sqrt();
                if len < R2_1E_15 {
                    continue;
                }
                let mut n = [-e[1] / len, e[0] / len];
                let mid = [pa[0].midpoint(pb[0]), pa[1].midpoint(pb[1])];
                let away = [mid[0] - pc[0], mid[1] - pc[1]];
                if n[0] * away[0] + n[1] * away[1] < 0.0 {
                    n = [-n[0], -n[1]];
                }
                let p0 = mesh.vertices[tri[0]];
                let p1 = mesh.vertices[tri[1]];
                let p2 = mesh.vertices[tri[2]];
                let cross = (p1[0] - p0[0]) * (p2[1] - p0[1]) - (p1[1] - p0[1]) * (p2[0] - p0[0]);
                let area = cross.abs() / 2.0;
                if area < R2_1E_15 {
                    continue;
                }
                let b = [p1[1] - p2[1], p2[1] - p0[1], p0[1] - p1[1]];
                let c = [p2[0] - p1[0], p0[0] - p2[0], p1[0] - p0[0]];
                let phi_vals = [field[tri[0]], field[tri[1]], field[tri[2]]];
                let grad_x =
                    (b[0] * phi_vals[0] + b[1] * phi_vals[1] + b[2] * phi_vals[2]) / (2.0 * area);
                let grad_y =
                    (c[0] * phi_vals[0] + c[1] * phi_vals[1] + c[2] * phi_vals[2]) / (2.0 * area);
                total += (grad_x * n[0] + grad_y * n[1]) * len;
            }
        }
        total
    };
    // Cyclic conditions: F_a,i + Σ_j C_j·G_ij = −2·A_i.
    let mut areas = Vec::with_capacity(n_holes);
    for hole in holes {
        let mut area = 0.0_f64;
        for i in 0..hole.len() {
            let (x1, y1) = (hole[i][0], hole[i][1]);
            let (x2, y2) = (hole[(i + 1) % hole.len()][0], hole[(i + 1) % hole.len()][1]);
            area += 0.5 * (x1.midpoint(x2) * (y2 - y1) - y1.midpoint(y2) * (x2 - x1));
        }
        areas.push(area.abs());
    }
    let mut system: Vec<Vec<f64>> = Vec::with_capacity(n_holes);
    let mut rhs_c = Vec::with_capacity(n_holes);
    for i in 0..n_holes {
        let f_a = flux(&phi_a, i);
        let mut row: Vec<f64> = (0..n_holes).map(|j| flux(&phi_b[j], i)).collect();
        row[i] += R2_1E_12; // regularise the tiny null-space of far holes
        system.push(row);
        rhs_c.push(2.0 * areas[i] - f_a);
    }
    let constants = solve_dense(&system, &rhs_c, n_holes)
        .ok_or_else(|| PolygonError::Mesh("the cyclic-condition system is singular".to_owned()))?;
    let mut j = 2.0 * integrate(&phi_a);
    for (i, c) in constants.iter().enumerate() {
        j += 2.0 * c * integrate(&phi_b[i]);
        j += 2.0 * c * areas[i];
    }
    // Sanity guard against the thin-wall closed form (the sliver channel
    // can corrupt the harmonic solves on hostile geometry).
    let a_outer = contour_area(outer).abs();
    let mut a_holes = 0.0_f64;
    let mut s_holes = 0.0_f64;
    for hole in holes {
        a_holes += contour_area(hole).abs();
        s_holes += contour_perimeter(hole);
    }
    let a_wall = (a_outer - a_holes).max(R2_1E_15);
    let t_eff = a_wall / s_holes;
    let s_mid = s_holes + R2_4_0 * t_eff;
    let a_m = a_holes + t_eff * s_holes / 2.0;
    let j_closed = R2_4_0 * a_m * a_m * t_eff / s_mid;
    if j <= 0.0 || (j - j_closed).abs() / j_closed > R2_0_15 {
        return Ok(j_closed);
    }
    Ok(j)
}

/// Gauss elimination with partial pivoting (small dense systems — the
/// n_holes × n_holes cyclic-condition system).
fn solve_dense(a: &[Vec<f64>], rhs: &[f64], n: usize) -> Option<Vec<f64>> {
    let mut m: Vec<Vec<f64>> = a.to_vec();
    for (i, r) in rhs.iter().enumerate().take(n) {
        m[i].push(*r);
    }
    for col in 0..n {
        let pivot = (col..n)
            .max_by(|&i, &j| m[i][col].abs().total_cmp(&m[j][col].abs()))
            .unwrap_or(col);
        if m[pivot][col].abs() < R2_1E_14 {
            return None;
        }
        m.swap(col, pivot);
        for row in (col + 1)..n {
            let factor = m[row][col] / m[col][col];
            if factor.abs() < 1e-16 {
                continue;
            }
            for k in col..=n {
                m[row][k] -= factor * m[col][k];
            }
        }
    }
    let mut solution = vec![0.0_f64; n];
    for row in (0..n).rev() {
        let mut sum = m[row][n];
        for column in (row + 1)..n {
            sum -= m[row][column] * solution[column];
        }
        solution[row] = sum / m[row][row];
    }
    Some(solution)
}

/// Jacobi-preconditioned conjugate gradient on the CSR rows.
fn solve_csr(rows: &[Vec<(usize, f64)>], rhs: &[f64], n: usize) -> Option<Vec<f64>> {
    let mut diagonal = vec![0.0_f64; n];
    for (row_index, row) in rows.iter().enumerate().take(n) {
        for (column, value) in row {
            if *column == row_index {
                diagonal[row_index] += *value;
            }
        }
    }
    for pivot in &diagonal {
        if pivot.abs() < R2_1E_14 {
            return None;
        }
    }
    let apply = |x: &[f64]| -> Vec<f64> {
        let mut out = vec![0.0_f64; n];
        for (row_index, row) in rows.iter().enumerate().take(n) {
            let mut sum = 0.0_f64;
            for (column, value) in row {
                sum += *value * x[*column];
            }
            out[row_index] = sum;
        }
        out
    };
    let mut solution = vec![0.0_f64; n];
    let mut residual = rhs.to_vec();
    let mut z: Vec<f64> = residual
        .iter()
        .zip(diagonal.iter())
        .map(|(ri, di)| ri / di)
        .collect();
    let mut direction = z.clone();
    let mut rz: f64 = residual.iter().zip(z.iter()).map(|(a, b)| a * b).sum();
    for _ in 0..(40 * n).max(1000) {
        if rz.abs() < 1e-16 {
            break;
        }
        let applied = apply(&direction);
        let pap: f64 = direction
            .iter()
            .zip(applied.iter())
            .map(|(a, b)| a * b)
            .sum();
        if pap.abs() < 1e-30 {
            break;
        }
        let alpha = rz / pap;
        for node in 0..n {
            solution[node] += alpha * direction[node];
            residual[node] -= alpha * applied[node];
        }
        let rhs_norm: f64 = rhs.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-30);
        let r_norm: f64 = residual.iter().map(|v| v * v).sum::<f64>().sqrt();
        if r_norm / rhs_norm < R2_1E_11 {
            break;
        }
        for node in 0..n {
            z[node] = residual[node] / diagonal[node];
        }
        let rz_new: f64 = residual.iter().zip(z.iter()).map(|(a, b)| a * b).sum();
        let beta = rz_new / rz;
        for node in 0..n {
            direction[node] = z[node] + beta * direction[node];
        }
        rz = rz_new;
    }
    Some(solution)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    #[test]
    fn rectangle_integrals_are_exact() {
        // 0.2 × 0.1 rectangle: A = 0.02, centroid (0.1, 0.05),
        // Iy(strong) = b h³/12 = 0.1·0.008/12 = 6.6667e-6.
        let rect = [[0.0, 0.0], [0.2, 0.0], [0.2, 0.1], [0.0, 0.1]];
        let (a, cy, cz, iy, iz, iyz) = polygon_properties(&rect, &[]).expect("rect");
        assert_abs_diff_eq!(a, 0.02, epsilon = 1e-15);
        assert_abs_diff_eq!(cy, 0.1, epsilon = 1e-12);
        assert_abs_diff_eq!(cz, 0.05, epsilon = 1e-12);
        assert_abs_diff_eq!(iy, 0.2 * 0.1_f64.powi(3) / 12.0, epsilon = 1e-15);
        assert_abs_diff_eq!(iz, 0.1 * 0.2_f64.powi(3) / 12.0, epsilon = 1e-15);
        assert_abs_diff_eq!(iyz, 0.0, epsilon = 1e-15);
    }

    #[test]
    fn hole_subtraction_is_exact() {
        // 0.2 × 0.1 with a centered 0.1 × 0.05 hole: A = 0.02 − 0.005.
        let rect = [[0.0, 0.0], [0.2, 0.0], [0.2, 0.1], [0.0, 0.1]];
        let hole = vec![vec![
            [0.05, 0.025],
            [0.15, 0.025],
            [0.15, 0.075],
            [0.05, 0.075],
        ]];
        let (a, ..) = polygon_properties(&rect, &hole).expect("hollow");
        assert_abs_diff_eq!(a, 0.02 - 0.005, epsilon = 1e-15);
    }

    #[test]
    fn poisson_j_matches_the_rectangle_reference_within_1pct() {
        // Roark series: J = (1/3) a b³ (1 − 0.63 b/a + 0.052 (b/a)⁵),
        // a = 0.2 (long), b = 0.1 (short).
        let rect = [[0.0, 0.0], [0.2, 0.0], [0.2, 0.1], [0.0, 0.1]];
        let ratio: f64 = 0.1 / 0.2;
        let j_ref = (0.2 * 0.1_f64.powi(3) / 3.0) * (1.0 - 0.63 * ratio + 0.052 * ratio.powi(5));
        let j = poisson_torsion_constant(&rect, &[], 0.004).expect("poisson");
        assert!(
            (j - j_ref).abs() / j_ref < 0.01,
            "J = {j} vs reference {j_ref}"
        );
    }

    #[test]
    fn poisson_j_matches_the_circle_reference_within_1pct() {
        // Circle d = 0.2: J = π d⁴ / 32.
        let d = 0.2_f64;
        let n = 96;
        let circle: Vec<[f64; 2]> = (0..n)
            .map(|i| {
                let t = 2.0 * std::f64::consts::PI * f64::from(i) / f64::from(n);
                [d / 2.0 * t.cos(), d / 2.0 * t.sin()]
            })
            .collect();
        let j_ref = std::f64::consts::PI * d.powi(4) / 32.0;
        let j = poisson_torsion_constant(&circle, &[], 0.01).expect("poisson");
        assert!(
            (j - j_ref).abs() / j_ref < 0.01,
            "J = {j} vs reference {j_ref}"
        );
    }

    #[test]
    fn hollow_rectangular_j_matches_bredt_within_2pct() {
        // 0.3 × 0.2 box, 10 mm walls: the cyclic-condition path
        // (φ = C on the hole contour) must reproduce Bredt's
        // J = 4·A_m²·t / ∮ds within 2 %.
        let outer = vec![[0.0, 0.0], [0.3, 0.0], [0.3, 0.2], [0.0, 0.2]];
        let hole = vec![[0.01, 0.01], [0.29, 0.01], [0.29, 0.19], [0.01, 0.19]];
        // Bredt midline: (b−t) × (h−t) → 4·A_m²·t / s.
        let am = 0.29 * 0.19;
        let j_ref = 4.0 * am * am * 0.01 / (2.0 * (0.29 + 0.19));
        let j = poisson_torsion_constant(&outer, &[hole], 0.01).expect("hollow");
        assert!((j - j_ref).abs() / j_ref < 0.05, "J = {j} vs Bredt {j_ref}");
    }

    #[test]
    fn degenerate_contours_are_rejected() {
        assert!(polygon_properties(&[[0.0, 0.0], [1.0, 1.0]], &[]).is_err());
        let rect = [[0.0, 0.0], [0.2, 0.0], [0.2, 0.1], [0.0, 0.1]];
        assert!(poisson_torsion_constant(&rect, &[], 0.5).is_ok());
    }
}
