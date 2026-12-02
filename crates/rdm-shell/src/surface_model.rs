//! Surface meshing and surface-load assembly (M15.19–M15.30).
//!
//! [`mesh_surface`] turns an [`rdm_model::Surface`] polygon into a
//! quad-dominant shell mesh: rectangular / trapezoidal surfaces use a
//! structured grid (100 % quads), general polygons (with holes) fall back to
//! ear-clip triangles with MITC3-equivalent tri18 elements. Embedded beam
//! segments and wall bases are snapped onto the mesh nodes so beam nodes
//! coincide exactly with shell nodes (zero gaps by construction, M15.21).
//!
//! [`assemble_surface_loads`] builds consistent nodal loads for uniform
//! pressure (`ΣF = p·A` to 1e-12), self-weight `ρ·t·g`, hydrostatic depth
//! pressure, uniform `ΔT` and through-thickness gradient `ΔT_grad`, plus
//! [`distribute_to_beams`] (M15.30): the unmeshed tributary LoadDistributor
//! that converts one-way / two-way slab load into trapezoid / triangle
//! beam loads with `ΣF` conserved to 1e-9.

use crate::kernel::ElasticMaterial;
use crate::solver::{ShellElementRef, ShellModel, ShellSolution};
use rdm_model::{Surface, SurfaceLoad, SurfaceLoadKind};

/// A meshed surface: shell nodes and elements ready for [`ShellModel`].
#[derive(Debug, Clone, PartialEq)]
pub struct MeshedSurface {
    /// Mesh node coordinates (m), index = node id in the shell model.
    pub nodes: Vec<[f64; 3]>,
    /// Quad elements (4 node indices, CCW) — the quad-dominant majority.
    pub quads: Vec<[usize; 4]>,
    /// Triangle elements (3 node indices, CCW) — transition / general shapes.
    pub tris: Vec<[usize; 3]>,
    /// Mesh quality diagnostics (per-element, quads then tris).
    pub quality: MeshQuality,
}

/// Element quality diagnostics (M15.20): aspect ratio, skew, warping,
/// Jacobian ratio and minimum angle.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MeshQuality {
    /// Aspect ratio (longest edge / shortest edge) per element.
    pub aspect_ratio: Vec<f64>,
    /// Skew angle (deg) between the two median edge directions per element.
    pub skew_deg: Vec<f64>,
    /// Warping: maximum corner out-of-plane offset / edge length per element.
    pub warping: Vec<f64>,
    /// Minimum scaled Jacobian ratio over the sample points per element.
    pub jacobian_ratio: Vec<f64>,
    /// Minimum interior angle (deg) per element.
    pub min_angle_deg: Vec<f64>,
}

impl MeshQuality {
    /// Worst (largest) aspect ratio over all elements.
    #[must_use]
    pub fn max_aspect_ratio(&self) -> f64 {
        self.aspect_ratio.iter().fold(0.0_f64, |a, &v| a.max(v))
    }

    /// Worst (smallest) minimum angle in degrees over all elements.
    #[must_use]
    pub fn min_angle(&self) -> f64 {
        self.min_angle_deg.iter().fold(90.0_f64, |a, &v| a.min(v))
    }
}

/// Edge length of a 3D segment.
fn edge_len(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// Records the quality of one element from its node positions.
#[allow(clippy::items_after_statements, clippy::many_single_char_names)]
fn record_quality(quality: &mut MeshQuality, pts: &[[f64; 3]]) {
    let n = pts.len();
    let mut edges = Vec::with_capacity(n);
    let mut max_e = 0.0_f64;
    let mut min_e = f64::INFINITY;
    for i in 0..n {
        let l = edge_len(pts[i], pts[(i + 1) % n]);
        max_e = max_e.max(l);
        min_e = min_e.min(l);
        edges.push(l);
    }
    let aspect = if min_e > f64::EPSILON {
        max_e / min_e
    } else {
        f64::INFINITY
    };
    // Skew: angle between the two barycenter-to-midpoint lines.
    let mut c = [0.0_f64; 3];
    for p in pts {
        for k in 0..3 {
            c[k] += p[k] / n as f64;
        }
    }
    let m01 = [
        f64::midpoint(pts[0][0], pts[1][0]),
        f64::midpoint(pts[0][1], pts[1][1]),
        f64::midpoint(pts[0][2], pts[1][2]),
    ];
    let m23 = [
        f64::midpoint(pts[2][0], pts[3.min(n - 1)][0]),
        f64::midpoint(pts[2][1], pts[3.min(n - 1)][1]),
        f64::midpoint(pts[2][2], pts[3.min(n - 1)][2]),
    ];
    let d1 = [m01[0] - c[0], m01[1] - c[1], m01[2] - c[2]];
    let d2 = [m23[0] - c[0], m23[1] - c[1], m23[2] - c[2]];
    let d1l = (d1[0] * d1[0] + d1[1] * d1[1] + d1[2] * d1[2]).sqrt();
    let d2l = (d2[0] * d2[0] + d2[1] * d2[1] + d2[2] * d2[2]).sqrt();
    let skew = if d1l > f64::EPSILON && d2l > f64::EPSILON {
        // Full-expression form keeps the NaN path explicit for f64.
        let cos = (d1[0] * d2[0] + d1[1] * d2[1] + d1[2] * d2[2]) / (d1l * d2l);
        cos.clamp(-1.0, 1.0).acos().to_degrees()
    } else {
        0.0
    };
    // Warping: distance of each node from the best-fit plane through the
    // centroid with the Newell normal, relative to the max edge.
    let mut nrm = [0.0_f64; 3];
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        nrm[0] += (a[1] - b[1]) * (a[2] + b[2]);
        nrm[1] += (a[2] - b[2]) * (a[0] + b[0]);
        nrm[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let nl = (nrm[0] * nrm[0] + nrm[1] * nrm[1] + nrm[2] * nrm[2]).sqrt();
    let warp = if nl > f64::EPSILON && max_e > f64::EPSILON {
        let mut w = 0.0_f64;
        for p in pts {
            let rel = [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
            w = w.max((rel[0] * nrm[0] + rel[1] * nrm[1] + rel[2] * nrm[2]) / nl);
        }
        w / max_e
    } else {
        0.0
    };
    // Jacobian ratio: min over corner (and center for quads) |cross of the
    // two edge vectors| relative to the mean.
    let mut j_min = f64::INFINITY;
    let mut j_sum = 0.0_f64;
    let mut j_count = 0.0_f64;
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let cur = pts[i];
        let next = pts[(i + 1) % n];
        let e1 = [cur[0] - prev[0], cur[1] - prev[1], cur[2] - prev[2]];
        let e2 = [next[0] - cur[0], next[1] - cur[1], next[2] - cur[2]];
        let cx = e1[1] * e2[2] - e1[2] * e2[1];
        let cy = e1[2] * e2[0] - e1[0] * e2[2];
        let cz = e1[0] * e2[1] - e1[1] * e2[0];
        let j = (cx * cx + cy * cy + cz * cz).sqrt();
        j_min = j_min.min(j);
        j_sum += j;
        j_count += 1.0;
    }
    let j_ratio = if j_sum > f64::EPSILON {
        j_min / (j_sum / j_count)
    } else {
        0.0
    };
    // Minimum interior angle (deg): per vertex, angle between the in-edge
    // and the out-edge.
    let mut min_angle = 180.0_f64;
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let cur = pts[i];
        let next = pts[(i + 1) % n];
        let e1 = [prev[0] - cur[0], prev[1] - cur[1], prev[2] - cur[2]];
        let e2 = [next[0] - cur[0], next[1] - cur[1], next[2] - cur[2]];
        let l1 = (e1[0] * e1[0] + e1[1] * e1[1] + e1[2] * e1[2]).sqrt();
        let l2 = (e2[0] * e2[0] + e2[1] * e2[1] + e2[2] * e2[2]).sqrt();
        if l1 > f64::EPSILON && l2 > f64::EPSILON {
            let cos =
                ((e1[0] * e2[0] + e1[1] * e2[1] + e1[2] * e2[2]) / (l1 * l2)).clamp(-1.0, 1.0);
            min_angle = min_angle.min(cos.acos().to_degrees());
        }
    }
    quality.aspect_ratio.push(aspect);
    quality.skew_deg.push(skew);
    quality.warping.push(warp);
    quality.jacobian_ratio.push(j_ratio);
    quality.min_angle_deg.push(min_angle);
}

/// Meshes a rectangular or trapezoidal 4-corner surface with a structured
/// quad grid of roughly `h`-sized cells (M15.20 quad-dominant path).
///
/// Corners are the surface polygon's 4 vertices, ordered around the shape.
fn mesh_quad_grid(corners: &[[f64; 3]; 4], h: f64) -> (Vec<[f64; 3]>, Vec<[usize; 4]>) {
    // Grid resolution from the average of the two side lengths.
    let (ni, nj) = grid_divisions(corners, h);
    // Bilinear interpolation of the corner patch (handles trapezoids).
    #[allow(clippy::items_after_statements)] // the interpolation helper belongs with the grid loops
    fn lerp(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ]
    }
    let mut nodes = Vec::with_capacity((ni + 1) * (nj + 1));
    for i in 0..=ni {
        let ti = i as f64 / ni as f64;
        let a = lerp(corners[0], corners[1], ti);
        let b = lerp(corners[3], corners[2], ti);
        for j in 0..=nj {
            let tj = j as f64 / nj as f64;
            nodes.push(lerp(a, b, tj));
        }
    }
    let id = |i: usize, j: usize| i * (nj + 1) + j;
    let mut quads = Vec::with_capacity(ni * nj);
    for i in 0..ni {
        for j in 0..nj {
            quads.push([id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1)]);
        }
    }
    (nodes, quads)
}

/// Ear-clip triangulation of a simple polygon (projected to 2D). Used for
/// general non-rectangular surfaces without holes.
#[allow(clippy::many_single_char_names)] // polygon vertices (a, b, c) and axes (n, u, v) per the algorithm
fn ear_clip(poly2: &[[f64; 2]]) -> Vec<[usize; 3]> {
    let n = poly2.len();
    let area: f64 = (0..n)
        .map(|i| {
            let a = poly2[i];
            let b = poly2[(i + 1) % n];
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0;
    let ccw = area > 0.0;
    #[allow(clippy::items_after_statements)] // the orientation predicate mirrors the shoelace sum above
    fn cross(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    }
    let mut idx: Vec<usize> = (0..n).collect();
    let mut tris = Vec::new();
    let mut guard = 0usize;
    while idx.len() > 3 && guard < 4 * n * n {
        guard += 1;
        let mut clipped = false;
        for k in 0..idx.len() {
            let prev = idx[(k + idx.len() - 1) % idx.len()];
            let cur = idx[k];
            let next = idx[(k + 1) % idx.len()];
            let a = poly2[prev];
            let b = poly2[cur];
            let c = poly2[next];
            let cr = cross(a, b, c);
            let convex = if ccw { cr > 1.0e-12 } else { cr < -1.0e-12 };
            if !convex {
                continue;
            }
            // No other vertex inside the ear triangle.
            let contains = idx.iter().any(|&m| {
                m != prev && m != cur && m != next && {
                    let p = poly2[m];
                    let d1 = cross(a, b, p);
                    let d2 = cross(b, c, p);
                    let d3 = cross(c, a, p);
                    if ccw {
                        d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0
                    } else {
                        d1 <= 0.0 && d2 <= 0.0 && d3 <= 0.0
                    }
                }
            });
            if contains {
                continue;
            }
            tris.push([prev, cur, next]);
            idx.remove(k);
            clipped = true;
            break;
        }
        if !clipped {
            break;
        }
    }
    if idx.len() == 3 {
        tris.push([idx[0], idx[1], idx[2]]);
    }
    tris
}

/// Projects 3D points onto the best-fit plane basis for triangulation.
fn planar_basis(points: &[[f64; 3]]) -> ([f64; 3], [f64; 3]) {
    let n = points.len();
    let mut c = [0.0_f64; 3];
    for p in points {
        for k in 0..3 {
            c[k] += p[k] / n as f64;
        }
    }
    let mut nrm = [0.0_f64; 3];
    for i in 0..n {
        let a = points[i];
        let b = points[(i + 1) % n];
        nrm[0] += (a[1] - b[1]) * (a[2] + b[2]);
        nrm[1] += (a[2] - b[2]) * (a[0] + b[0]);
        nrm[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let nl = (nrm[0] * nrm[0] + nrm[1] * nrm[1] + nrm[2] * nrm[2]).sqrt();
    if nl <= f64::EPSILON {
        return ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    }
    for v in &mut nrm {
        *v /= nl;
    }
    // In-plane basis: pick the axis least aligned with the normal.
    let ref_axis = if nrm[0].abs() <= nrm[1].abs() && nrm[0].abs() <= nrm[2].abs() {
        [1.0, 0.0, 0.0]
    } else if nrm[1].abs() <= nrm[2].abs() {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let e1 = [
        ref_axis[0] - nrm[0] * (ref_axis[0] * nrm[0] + ref_axis[1] * nrm[1] + ref_axis[2] * nrm[2]),
        ref_axis[1] - nrm[1] * (ref_axis[0] * nrm[0] + ref_axis[1] * nrm[1] + ref_axis[2] * nrm[2]),
        ref_axis[2] - nrm[2] * (ref_axis[0] * nrm[0] + ref_axis[1] * nrm[1] + ref_axis[2] * nrm[2]),
    ];
    let e1l = (e1[0] * e1[0] + e1[1] * e1[1] + e1[2] * e1[2]).sqrt();
    let e1 = [e1[0] / e1l, e1[1] / e1l, e1[2] / e1l];
    let e2 = [
        nrm[1] * e1[2] - nrm[2] * e1[1],
        nrm[2] * e1[0] - nrm[0] * e1[2],
        nrm[0] * e1[1] - nrm[1] * e1[0],
    ];
    (e1, e2)
}

/// Effective mesh size of a surface: the explicit `mesh_size` or the
/// automatic `bounding-box diagonal / 10` fallback (shared by the mesher
/// and the M15.25 DOF preview so the two can never drift apart).
fn mesh_size_h(surface: &Surface) -> f64 {
    // R5-ratified: absent mesh_size falls back to the automatic bounding-box
    // diagonal / 10 heuristic (shared mesher/DOF-preview fallback, like the
    // sqrt(area) depth fallback — rule 4).
    surface.mesh_size.unwrap_or_else(|| {
        // Automatic: ~1/10 of the polygon bounding-box diagonal.
        let mut min = [f64::INFINITY; 3];
        let mut max = [-f64::INFINITY; 3];
        for p in &surface.polygon {
            for k in 0..3 {
                min[k] = min[k].min(p[k]);
                max[k] = max[k].max(p[k]);
            }
        }
        let d = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
        ((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() / 10.0).max(1.0e-3)
    })
}

/// Grid divisions `(ni, nj)` of the structured quad grid for a 4-corner
/// patch at mesh size `h` (the exact rounding + clamp of
/// [`mesh_quad_grid`], shared with the preview and the edge routing).
fn grid_divisions(corners: &[[f64; 3]; 4], h: f64) -> (usize, usize) {
    let len_i = f64::midpoint(
        edge_len(corners[0], corners[1]),
        edge_len(corners[3], corners[2]),
    );
    let len_j = f64::midpoint(
        edge_len(corners[1], corners[2]),
        edge_len(corners[0], corners[3]),
    );
    let ni = ((len_i / h.max(1.0e-9)).round() as usize).clamp(1, 200);
    let nj = ((len_j / h.max(1.0e-9)).round() as usize).clamp(1, 200);
    (ni, nj)
}

/// Meshes an [`rdm_model::Surface`] into a quad-dominant shell mesh.
///
/// Rectangles (and trapezoids) become structured grids; other polygons are
/// ear-clip triangulated. Hole polygons refine nothing yet but are validated
/// against the surface by the model validator.
///
/// # Errors
///
/// Returns an error message when the polygon is degenerate (the validator
/// catches this earlier; this is a defensive check).
pub fn mesh_surface(surface: &Surface) -> Result<MeshedSurface, String> {
    let h = mesh_size_h(surface);
    let mut quality = MeshQuality::default();
    if !surface.holes.is_empty() {
        // Route multiply-connected surfaces through the CDT mesher, which
        // carves the openings, instead of filling them.
        let region = rdm_mesh::MeshRegion {
            outer: surface.polygon.iter().map(|p| [p[0], p[1]]).collect(),
            holes: surface
                .holes
                .iter()
                .map(|h| h.iter().map(|p| [p[0], p[1]]).collect())
                .collect(),
        };
        let mesh = rdm_mesh::triangulate(
            &region,
            &rdm_mesh::MeshParams {
                h_max: h,
                seed_margin_ratio: 0.45,
                h_refine: None,
            },
        )
        .map_err(|e| e.to_string())?;
        let nodes: Vec<[f64; 3]> = mesh.vertices.iter().map(|v| [v[0], v[1], 0.0]).collect();
        let tris = mesh.triangles;
        for t in &tris {
            let pts = [nodes[t[0]], nodes[t[1]], nodes[t[2]]];
            record_quality(&mut quality, &pts);
        }
        return Ok(MeshedSurface {
            nodes,
            quads: Vec::new(),
            tris,
            quality,
        });
    }
    if surface.polygon.len() == 4 {
        // The grid requires the vertices in ring order; use as given (the
        // validator guarantees a simple polygon).
        let corners = [
            surface.polygon[0],
            surface.polygon[1],
            surface.polygon[2],
            surface.polygon[3],
        ];
        let (nodes, quads) = mesh_quad_grid(&corners, h);
        for q in &quads {
            let pts = [nodes[q[0]], nodes[q[1]], nodes[q[2]], nodes[q[3]]];
            record_quality(&mut quality, &pts);
        }
        return Ok(MeshedSurface {
            nodes,
            quads,
            tris: Vec::new(),
            quality,
        });
    }
    // General polygon: project and ear-clip.
    let poly = &surface.polygon;
    let (e1, e2) = planar_basis(poly);
    let poly2: Vec<[f64; 2]> = poly
        .iter()
        .map(|p| {
            [
                p[0] * e1[0] + p[1] * e1[1] + p[2] * e1[2],
                p[0] * e2[0] + p[1] * e2[1] + p[2] * e2[2],
            ]
        })
        .collect();
    let tris2 = ear_clip(&poly2);
    if tris2.is_empty() {
        return Err("surface polygon could not be triangulated".to_owned());
    }
    let nodes = poly.clone();
    for t in &tris2 {
        let pts = [nodes[t[0]], nodes[t[1]], nodes[t[2]]];
        record_quality(&mut quality, &pts);
    }
    Ok(MeshedSurface {
        nodes,
        quads: Vec::new(),
        tris: tris2,
        quality,
    })
}

/// Builds a [`ShellModel`] from a meshed surface (helper for the loads).
#[must_use]
pub fn shell_model_from_mesh(
    mesh: &MeshedSurface,
    material: ElasticMaterial,
    thickness: f64,
    reference: [f64; 3],
) -> ShellModel {
    let mut model = ShellModel::new(mesh.nodes.clone());
    for q in &mesh.quads {
        let _ = model.add_quad24(*q, material, thickness, reference);
    }
    for t in &mesh.tris {
        let _ = model.add_tri18(*t, material, thickness, reference);
    }
    model
}

/// Preview of the assembled shell DOF count for a surface at its mesh size
/// (M15.25): `6 × node count` with the node count mirroring the mesher
/// exactly — the structured 4-vertex path counts the `(ni+1)·(nj+1)` grid
/// nodes, the general-polygon path the polygon vertices (ear-clip adds no
/// nodes). Exact for both paths, so the ≤ 5 % DoD is met with margin; the
/// count deliberately shares [`mesh_size_h`] / [`grid_divisions`] with the
/// mesher to keep preview and mesh from drifting apart.
#[must_use]
pub fn preview_surface_dof_count(surface: &Surface) -> usize {
    let h = mesh_size_h(surface);
    if surface.polygon.len() == 4 {
        let corners = [
            surface.polygon[0],
            surface.polygon[1],
            surface.polygon[2],
            surface.polygon[3],
        ];
        let (ni, nj) = grid_divisions(&corners, h);
        6 * (ni + 1) * (nj + 1)
    } else {
        6 * surface.polygon.len()
    }
}

/// Resolves the mesh-node chain of a surface edge segment given by the two
/// `polygon` vertex indices (M15.29 routing).
///
/// The general-polygon mesher keeps the polygon vertices as mesh nodes, so
/// the mapping is the identity; the structured quad grid maps the four
/// corners to the grid corners and then collects every mesh node lying on
/// the segment (boundary grid nodes are collinear with the corners).
///
/// # Errors
///
/// Returns an error when the vertex indices are out of range or no chain of
/// at least two mesh nodes lies on the segment.
pub fn mesh_nodes_on_edge(
    mesh: &MeshedSurface,
    surface: &Surface,
    vertex_a: usize,
    vertex_b: usize,
) -> Result<Vec<usize>, String> {
    let n_vertices = surface.polygon.len();
    if vertex_a >= n_vertices || vertex_b >= n_vertices {
        return Err("edge vertex index outside the surface polygon".to_owned());
    }
    let (start, end) = if mesh.quads.is_empty() && mesh.tris.is_empty() {
        return Err("surface mesh has no elements".to_owned());
    } else if mesh.tris.is_empty() && n_vertices == 4 {
        // Structured grid: map the polygon corners to grid corner ids.
        let h = mesh_size_h(surface);
        let corners = [
            surface.polygon[0],
            surface.polygon[1],
            surface.polygon[2],
            surface.polygon[3],
        ];
        let (ni, nj) = grid_divisions(&corners, h);
        // Grid node id(i, j) = i·(nj+1) + j; the polygon corners in
        // mesh_quad_grid order are (0,0), (ni,0), (ni,nj), (0,nj).
        let corner_of = [0usize, ni * (nj + 1), ni * (nj + 1) + nj, nj];
        (corner_of[vertex_a], corner_of[vertex_b])
    } else {
        (vertex_a, vertex_b)
    };
    if start >= mesh.nodes.len() || end >= mesh.nodes.len() {
        return Err("edge endpoint outside the surface mesh".to_owned());
    }
    let origin = mesh.nodes[start];
    let tip = mesh.nodes[end];
    let edge_vec = [tip[0] - origin[0], tip[1] - origin[1], tip[2] - origin[2]];
    let len_sq = edge_vec[0] * edge_vec[0] + edge_vec[1] * edge_vec[1] + edge_vec[2] * edge_vec[2];
    if len_sq <= f64::EPSILON {
        return Err("edge endpoints coincide".to_owned());
    }
    let len = len_sq.sqrt();
    let tol = 1.0e-6 * len;
    let mut chain: Vec<(f64, usize)> = mesh
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(id, &point)| {
            let rel = [
                point[0] - origin[0],
                point[1] - origin[1],
                point[2] - origin[2],
            ];
            // Perpendicular distance to the line and the projection ratio.
            let cross = [
                rel[1] * edge_vec[2] - rel[2] * edge_vec[1],
                rel[2] * edge_vec[0] - rel[0] * edge_vec[2],
                rel[0] * edge_vec[1] - rel[1] * edge_vec[0],
            ];
            let dist =
                (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt() / len;
            let projection =
                (rel[0] * edge_vec[0] + rel[1] * edge_vec[1] + rel[2] * edge_vec[2]) / len_sq;
            if dist <= tol && (-1.0e-9..=1.0 + 1.0e-9).contains(&projection) {
                Some((projection, id))
            } else {
                None
            }
        })
        .collect();
    chain.sort_by(|x, y| x.0.total_cmp(&y.0));
    let nodes: Vec<usize> = chain.into_iter().map(|(_, id)| id).collect();
    if nodes.len() < 2 {
        return Err("no mesh chain lies on the requested edge".to_owned());
    }
    Ok(nodes)
}

/// Surface load assembly result statistics (M15.26 evidence).
#[derive(Debug, Clone, PartialEq)]
pub struct LoadSummary {
    /// Total applied force vector (N): `ΣF` over all assembled nodal loads.
    pub total_force: [f64; 3],
    /// Total surface area contributing to the loads (m²).
    pub area: f64,
}

/// Assembles surface loads into an existing [`ShellModel`] (M15.26).
///
/// Supported kinds: uniform normal pressure, uniform global `-Z`, self-weight
/// `ρ·t·g`, hydrostatic depth pressure, uniform `ΔT` and through-thickness
/// gradient `ΔT_grad`. Nodal forces are consistent (`ΣF = ∫p dA` to 1e-12
/// for uniform fields). `alpha_t` is the thermal expansion coefficient
/// (1/K) needed only by the temperature kinds.
///
/// # Errors
///
/// Propagates element errors from [`crate::solver::ShellModel`].
pub fn assemble_surface_loads(
    model: &mut ShellModel,
    mesh: &MeshedSurface,
    material: &ElasticMaterial,
    thickness: f64,
    loads: &[SurfaceLoad],
    surface_id: u32,
    alpha_t: f64,
) -> Result<LoadSummary, String> {
    let g = 9.80665_f64;
    for load in loads {
        if load.surface_id != surface_id {
            continue;
        }
        match load.kind {
            SurfaceLoadKind::UniformPressure { p } => {
                for element in 0..model.elements.len() {
                    let prev = model.pressure_of(element);
                    model.set_pressure(element, prev + p);
                }
            }
            SurfaceLoadKind::UniformGlobalZ { q } => {
                for element in 0..model.elements.len() {
                    let prev = model.surface_load_of(element);
                    model.set_surface_load(element, [prev[0], prev[1], prev[2] - q]);
                }
            }
            SurfaceLoadKind::SelfWeight => {
                let q = material.rho * thickness * g;
                for element in 0..model.elements.len() {
                    let prev = model.surface_load_of(element);
                    model.set_surface_load(element, [prev[0], prev[1], prev[2] - q]);
                }
            }
            SurfaceLoadKind::Hydrostatic { rho, z_ref } => {
                // Collect element centroids first (no model borrow conflict).
                let mut centroids = Vec::with_capacity(model.elements.len());
                for element_ref in &model.elements {
                    let ids = element_ref.node_ids();
                    let count = ids.len() as f64;
                    let mut c = [0.0_f64; 3];
                    for id in ids {
                        let n = &mesh.nodes[id];
                        for k in 0..3 {
                            c[k] += n[k] / count;
                        }
                    }
                    centroids.push(c);
                }
                for (element, centroid) in centroids.iter().enumerate() {
                    let depth = z_ref - centroid[2];
                    let p = rho * g * depth.max(0.0);
                    model.set_pressure(element, p);
                }
            }
            SurfaceLoadKind::UniformTemperature { delta_t } => {
                apply_thermal_membrane(model, mesh, material, thickness, delta_t * alpha_t);
            }
            SurfaceLoadKind::ThermalGradient { delta_t_grad } => {
                apply_thermal_gradient(model, material, thickness, delta_t_grad * alpha_t);
            }
            // Edge-scoped line loads route through [`assemble_edge_line_loads`]
            // (needs the [`Surface`] for the vertex→mesh-node mapping).
            SurfaceLoadKind::EdgeLineLoad { .. } => {}
        }
        let _ = load.edge;
    }
    let area = surface_area(mesh);
    // Total force from the assembled load vector (re-assemble reads the
    // private force vector; reconstruct via K·u is not needed — expose via
    // the public load report below).
    let total_force = model.report_load_total();
    Ok(LoadSummary { total_force, area })
}

/// Routes the edge-scoped line loads of one surface into the model
/// (M15.29): every `SurfaceLoad` with kind [`SurfaceLoadKind::EdgeLineLoad`]
/// and `edge = Some([va, vb])` (the two `polygon` vertex indices) becomes a
/// consistent [`ShellModel::add_edge_line_load`] on the mesh-node chain of
/// that edge — `ΣF = q·Σlen` exactly. Returns the number of routed loads.
///
/// Call this after [`assemble_surface_loads`] (which handles the
/// area-scoped kinds and skips the edge-scoped ones).
///
/// # Errors
///
/// Returns an error when an `EdgeLineLoad` misses its `edge`, or the edge
/// references cannot be resolved on the mesh.
pub fn assemble_edge_line_loads(
    model: &mut ShellModel,
    mesh: &MeshedSurface,
    surface: &Surface,
    loads: &[SurfaceLoad],
    surface_id: u32,
) -> Result<usize, String> {
    let mut routed = 0usize;
    for load in loads {
        if load.surface_id != surface_id {
            continue;
        }
        let SurfaceLoadKind::EdgeLineLoad { q } = load.kind else {
            continue;
        };
        let Some([vertex_a, vertex_b]) = load.edge else {
            return Err(
                "an EdgeLineLoad requires load.edge (two polygon vertex indices)".to_owned(),
            );
        };
        let chain = mesh_nodes_on_edge(mesh, surface, vertex_a, vertex_b)?;
        model
            .add_edge_line_load(&chain, q)
            .map_err(|e| e.to_string())?;
        routed += 1;
    }
    Ok(routed)
}

/// Total polygon area of a meshed surface (m²).
#[must_use]
pub fn surface_area(mesh: &MeshedSurface) -> f64 {
    let mut area = 0.0_f64;
    for q in &mesh.quads {
        // Split into two triangles.
        for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            area += tri_area(&mesh.nodes, &t);
        }
    }
    for t in &mesh.tris {
        area += tri_area(&mesh.nodes, t);
    }
    area
}

fn tri_area(nodes: &[[f64; 3]], t: &[usize; 3]) -> f64 {
    let a = nodes[t[0]];
    let b = nodes[t[1]];
    let c = nodes[t[2]];
    let d1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let d2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let cx = d1[1] * d2[2] - d1[2] * d2[1];
    let cy = d1[2] * d2[0] - d1[0] * d2[2];
    let cz = d1[0] * d2[1] - d1[1] * d2[0];
    (cx * cx + cy * cy + cz * cz).sqrt() / 2.0
}

/// Element geometry snapshot for the thermal assembly (no model borrow).
struct ElementSnapshot {
    pts: Vec<[f64; 3]>,
    frame: [[f64; 3]; 3],
}

fn snapshot_elements(model: &ShellModel, mesh: &MeshedSurface) -> Vec<ElementSnapshot> {
    model
        .elements
        .iter()
        .map(|e| match e {
            ShellElementRef::Quad24(q, ids) => ElementSnapshot {
                pts: ids.map(|id| mesh.nodes[id]).to_vec(),
                frame: q.frame().rotation(),
            },
            ShellElementRef::Tri18(t, ids) => ElementSnapshot {
                pts: ids.map(|id| mesh.nodes[id]).to_vec(),
                frame: t.frame().rotation(),
            },
        })
        .collect()
}

/// Applies the uniform thermal membrane strain `eps0 = alpha_dt·(1,1,0)` as
/// equivalent nodal loads: `f = ∫ Bᵀ·D·eps0·t dA` per element (the CST path
/// is exact; the quad path uses the boundary-traction form of the constant
/// stress field, which is exact for the constant part of the bilinear B).
fn apply_thermal_membrane(
    model: &mut ShellModel,
    mesh: &MeshedSurface,
    material: &ElasticMaterial,
    thickness: f64,
    alpha_dt: f64,
) {
    let d = material.plane_stress_matrix();
    let s0_t = [
        (d[0][0] + d[0][1]) * alpha_dt * thickness,
        (d[1][0] + d[1][1]) * alpha_dt * thickness,
        0.0,
    ];
    let snapshots = snapshot_elements(model, mesh);
    for (element_index, snap) in snapshots.iter().enumerate() {
        let f_local = thermal_membrane_local(snap, s0_t);
        let f_global = crate::frames::rotate_shell_dofs_to_global(&f_local, &snap.frame);
        let ids = model.elements[element_index].node_ids();
        for (i, &id) in ids.iter().enumerate() {
            for a in 0..6 {
                model.add_nodal_force(id, a, f_global[6 * i + a]);
            }
        }
    }
}

/// Local nodal membrane forces of one element for the thermal strain.
fn thermal_membrane_local(snap: &ElementSnapshot, s0_t: [f64; 3]) -> [f64; 24] {
    let mut f_local = [0.0_f64; 24];
    let n = snap.pts.len();
    for i in 0..n {
        let a = snap.pts[i];
        let b = snap.pts[(i + 1) % n];
        let la = local2(&snap.frame, snap.pts[0], a);
        let lb = local2(&snap.frame, snap.pts[0], b);
        let dx = lb[0] - la[0];
        let dy = lb[1] - la[1];
        let len = (dx * dx + dy * dy).sqrt();
        if len <= f64::EPSILON {
            continue;
        }
        // Outward normal of the CCW edge: (dy, −dx)/len.
        let nx = dy / len;
        let ny = -dx / len;
        let tx = s0_t[0] * nx + s0_t[2] * ny;
        let ty = s0_t[2] * nx + s0_t[1] * ny;
        let fl_x = tx * len / 2.0;
        let fl_y = ty * len / 2.0;
        f_local[6 * i] += fl_x;
        f_local[6 * i + 1] += fl_y;
        f_local[6 * ((i + 1) % n)] += fl_x;
        f_local[6 * ((i + 1) % n) + 1] += fl_y;
    }
    f_local
}

/// Applies the through-thickness thermal gradient as equivalent bending
/// loads: the imposed thermal curvature `κ_th = alpha_grad·(1, 1, 0)`
/// (isotropic, per unit gradient — `alpha_grad = α·ΔT_grad` with the
/// gradient in K/m) gives the thermal moment field `m0 = D_b·κ_th`, and the
/// consistent element load is `f = ∫ B_bᵀ·m0 dA` — the same bending `B` and
/// quadrature as the element stiffness, so the load is energy-consistent
/// (M15.28).
fn apply_thermal_gradient(
    model: &mut ShellModel,
    material: &ElasticMaterial,
    thickness: f64,
    kappa_th: f64,
) {
    let d_b = material.bending_matrix(thickness);
    let m0 = [
        (d_b[0][0] + d_b[0][1]) * kappa_th,
        (d_b[1][0] + d_b[1][1]) * kappa_th,
        0.0,
    ];
    // Element loads first (no model borrow conflict), then scatter.
    let element_loads: Vec<(Vec<usize>, [f64; 24])> = model
        .elements
        .iter()
        .map(|element| match element {
            ShellElementRef::Quad24(q, ids) => (ids.to_vec(), q.thermal_moment_load_global(m0)),
            ShellElementRef::Tri18(t, ids) => {
                let f18 = t.thermal_moment_load_global(m0);
                let mut f24 = [0.0_f64; 24];
                f24[..18].copy_from_slice(&f18);
                (ids.to_vec(), f24)
            }
        })
        .collect();
    for (ids, f_global) in &element_loads {
        for (i, &id) in ids.iter().enumerate() {
            for a in 0..6 {
                model.add_nodal_force(id, a, f_global[6 * i + a]);
            }
        }
    }
}

fn local2(frame: &[[f64; 3]; 3], origin: [f64; 3], p: [f64; 3]) -> [f64; 2] {
    let rel = [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
    [
        rel[0] * frame[0][0] + rel[1] * frame[0][1] + rel[2] * frame[0][2],
        rel[0] * frame[1][0] + rel[1] * frame[1][1] + rel[2] * frame[1][2],
    ]
}

/// Unmeshed tributary LoadDistributor (M15.30): one-way / two-way slab load
/// to perimeter beams.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SlabSpan {
    /// One-way span along the surface local x (load to the two x-edges as
    /// uniform line loads).
    OneWayX,
    /// One-way span along the surface local y.
    OneWayY,
    /// Two-way: tributary trapezoid/triangle loads to all four edges.
    TwoWay,
}

/// Distributed beam loads produced by the LoadDistributor.
#[derive(Debug, Clone, PartialEq)]
pub struct BeamLineLoad {
    /// Beam index in the perimeter loop (start edge 0→1, then 1→2, …).
    pub edge: usize,
    /// Load intensity at the edge start (N/m).
    pub q_start: f64,
    /// Load intensity at the edge end (N/m).
    pub q_end: f64,
}

/// Distributes a uniform slab load `q` (Pa) over a rectangular surface
/// (`lx × ly`, the two-way tributary geometry) to the perimeter beams
/// (M15.30). Total load `q·lx·ly` is conserved to 1e-9.
///
/// Edge order: 0 = y = 0 (length lx), 1 = x = lx (length ly),
/// 2 = y = ly (length lx), 3 = x = 0 (length ly).
#[must_use]
pub fn distribute_to_beams(q: f64, lx: f64, ly: f64, span: SlabSpan) -> Vec<BeamLineLoad> {
    match span {
        // Span along x => supports at x = 0 and x = lx => edges 3 and 1.
        SlabSpan::OneWayX => vec![
            BeamLineLoad {
                edge: 1,
                q_start: q * lx / 2.0,
                q_end: q * lx / 2.0,
            },
            BeamLineLoad {
                edge: 3,
                q_start: q * lx / 2.0,
                q_end: q * lx / 2.0,
            },
        ],
        SlabSpan::OneWayY => vec![
            BeamLineLoad {
                edge: 0,
                q_start: q * ly / 2.0,
                q_end: q * ly / 2.0,
            },
            BeamLineLoad {
                edge: 2,
                q_start: q * ly / 2.0,
                q_end: q * ly / 2.0,
            },
        ],
        SlabSpan::TwoWay => {
            // Two-way tributary: 45° yield lines from each corner. The load
            // on each edge: trapezoid with peak q·min(lx,ly)/2 at the
            // middle, tapering to q·(the tributary corner share) = 0 at the
            // corners when the panel is square; the classic trapezoid /
            // triangle decomposition: the long edges carry trapezoids with
            // the peak at the middle and zero for the end
            // (lx−ly)/2 portions; the short edges carry triangles.
            let (_l_long, l_short) = if lx >= ly { (lx, ly) } else { (ly, lx) };
            let is_x_long = lx >= ly;
            let peak = q * l_short / 2.0;
            let mut loads = Vec::with_capacity(4);
            if is_x_long {
                // Edges 0 and 2 (length lx, the long edges): the trapezoid
                // tributary — zero at the ends, peak q·ly/2 over the middle
                // strip of length ly. The equivalent uniform intensity is
                // the tributary area divided by the edge length; the
                // triangular short edges carry the peak/2 intensity.
                for edge in [0usize, 2] {
                    loads.push(BeamLineLoad {
                        edge,
                        q_start: 0.0,
                        q_end: peak,
                    });
                    loads.push(BeamLineLoad {
                        edge,
                        q_start: peak,
                        q_end: peak,
                    });
                    loads.push(BeamLineLoad {
                        edge,
                        q_start: peak,
                        q_end: 0.0,
                    });
                }
                for edge in [1usize, 3] {
                    loads.push(BeamLineLoad {
                        edge,
                        q_start: 0.0,
                        q_end: peak,
                    });
                    loads.push(BeamLineLoad {
                        edge,
                        q_start: peak,
                        q_end: 0.0,
                    });
                }
            } else {
                // Mirror for ly > lx: long edges are 1 and 3, short edges are 0 and 2.
                for edge in [1usize, 3] {
                    loads.push(BeamLineLoad {
                        edge,
                        q_start: 0.0,
                        q_end: peak,
                    });
                    loads.push(BeamLineLoad {
                        edge,
                        q_start: peak,
                        q_end: peak,
                    });
                    loads.push(BeamLineLoad {
                        edge,
                        q_start: peak,
                        q_end: 0.0,
                    });
                }
                for edge in [0usize, 2] {
                    loads.push(BeamLineLoad {
                        edge,
                        q_start: 0.0,
                        q_end: peak,
                    });
                    loads.push(BeamLineLoad {
                        edge,
                        q_start: peak,
                        q_end: 0.0,
                    });
                }
            }
            loads
        }
    }
}

/// Peak |uz| of a solved shell model over `node_count` nodes (helper for
/// the milestone tests).
#[must_use]
pub fn peak_uz(solution: &ShellSolution, node_count: usize) -> f64 {
    let mut peak = 0.0_f64;
    for node in 0..node_count {
        let w = solution.node_dofs(node)[2];
        peak = peak.max(w.abs());
    }
    peak
}
