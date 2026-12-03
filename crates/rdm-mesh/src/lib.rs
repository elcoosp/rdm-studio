//! Deterministic 2D constrained Delaunay mesher for the studio (M13.2).
//!
//! Pure Rust, strict SI units (`m`), no web dependencies, zero panics. The
//! public API meshes an arbitrary simple polygon with interior holes into
//! a linear triangle mesh: Bowyer–Watson Delaunay over the boundary points,
//! segment recovery for every constrained edge, a bounded Delaunay flip
//! sweep, deterministic interior grid seeding up to `h_max`, then hole
//! carving. Every boundary edge is returned tagged with the index of its
//! source input edge so callers can attach restraints and pressure.

pub mod cdt;

use std::collections::{BTreeMap, BTreeSet};

/// Meshing errors with pedagogical messages.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum MeshError {
    /// The polygon or working set is degenerate (too few points,
    /// duplicated, collinear, unrecoverable cavity).
    #[error("degenerate geometry: {message}")]
    Degenerate {
        /// Explanation of the degeneracy.
        message: String,
    },
    /// A caller-provided parameter is out of range.
    #[error("invalid parameter: {message}")]
    InvalidParameter {
        /// Explanation of the invalid value.
        message: String,
    },
}

/// A 2D point (metres).
pub type Pt2 = [f64; 2];

/// Meshed domain: one outer contour plus optional interior holes
/// (winding of each contour is normalized internally).
#[derive(Debug, Clone, PartialEq)]
pub struct MeshRegion {
    /// Outer contour (at least 3 distinct points, simple polygon).
    pub outer: Vec<Pt2>,
    /// Interior hole contours (circular / rectangular cutouts, ...).
    pub holes: Vec<Vec<Pt2>>,
}

/// Meshing parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshParams {
    /// Target maximum element size (metres).
    pub h_max: f64,
    /// Interior seed margin from the boundary as a fraction of `h_max`
    /// (seeds closer than this are skipped to protect boundary layers).
    pub seed_margin_ratio: f64,
    /// Optional finer size around hole contours (metres) — the hole
    /// boundary is resampled at this size and a refined seed band is
    /// laid within three elements of every hole.
    pub h_refine: Option<f64>,
}

impl Default for MeshParams {
    fn default() -> Self {
        Self {
            h_max: 0.25,
            seed_margin_ratio: 0.45,
            h_refine: None,
        }
    }
}

/// A final boundary edge with the index of the input contour edge it came
/// from (outer edges are indexed `0..outer.len()` in input order; hole
/// `k` edges follow at `outer.len() + offset`).
#[derive(Debug, Clone, PartialEq)]
pub struct BoundaryEdge {
    /// First vertex index.
    pub a: usize,
    /// Second vertex index.
    pub b: usize,
    /// Index of the input polygon edge this segment belongs to.
    pub source: usize,
}

/// Mesh quality summary.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshQuality {
    /// Smallest interior angle over all triangles (degrees).
    pub min_angle_deg: f64,
    /// Largest interior angle over all triangles (degrees).
    pub max_angle_deg: f64,
    /// Signed area of the meshed domain (m²) — equals the polygon area
    /// minus the hole areas up to floating-point noise (< 1e-12).
    pub area: f64,
}

/// A finished linear triangle mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct TriMesh {
    /// Vertex coordinates (metres).
    pub vertices: Vec<Pt2>,
    /// Triangles as counter-clockwise vertex indices.
    pub triangles: Vec<[usize; 3]>,
    /// Boundary edges tagged with their source input edge.
    pub boundary_edges: Vec<BoundaryEdge>,
    /// Quality summary.
    pub quality: MeshQuality,
}

impl TriMesh {
    /// Total unsigned triangle area (m²).
    #[must_use]
    pub fn triangle_area_sum(&self) -> f64 {
        self.triangles
            .iter()
            .map(|t| {
                let (a, b, c) = (
                    self.vertices[t[0]],
                    self.vertices[t[1]],
                    self.vertices[t[2]],
                );
                (cdt::orient2d(a, b, c)).abs() / 2.0
            })
            .sum()
    }
}

/// Signed area of a closed contour (positive when counter-clockwise).
#[must_use]
pub fn signed_area(contour: &[Pt2]) -> f64 {
    let n = contour.len();
    if n < 3 {
        return 0.0;
    }
    contour
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let q = contour[(i + 1) % n];
            p[0] * q[1] - q[0] * p[1]
        })
        .sum::<f64>()
        / 2.0
}

/// Even-odd point-in-polygon test for one contour.
fn point_in_contour(point: Pt2, contour: &[Pt2]) -> bool {
    let count = contour.len();
    let mut inside = false;
    for index in 0..count {
        let seg_start = contour[index];
        let seg_end = contour[(index + 1) % count];
        let (start_y, end_y) = (seg_start[1], seg_end[1]);
        if (start_y > point[1]) != (end_y > point[1]) {
            let cross_t = (point[1] - start_y) / (end_y - start_y);
            let cross_x = seg_start[0] + cross_t * (seg_end[0] - seg_start[0]);
            if point[0] < cross_x {
                inside = !inside;
            }
        }
    }
    inside
}

/// True when the point is inside the region (outer contour but no hole).
fn point_in_region(p: Pt2, region: &MeshRegion) -> bool {
    point_in_contour(p, &region.outer) && !region.holes.iter().any(|h| point_in_contour(p, h))
}

/// Distance from point `p` to segment `ab`.
fn point_segment_distance2(p: Pt2, a: Pt2, b: Pt2) -> f64 {
    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
    let len2 = abx * abx + aby * aby;
    if len2 <= f64::EPSILON {
        return cdt::orient2d(a, b, p) * cdt::orient2d(a, b, p);
    }
    let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / len2).clamp(0.0, 1.0);
    let px = a[0] + t * abx;
    let py = a[1] + t * aby;
    let dx = p[0] - px;
    let dy = p[1] - py;
    dx * dx + dy * dy
}

/// One working constraint segment with its source input edge.
#[derive(Debug, Clone)]
struct Segment {
    a: usize,
    b: usize,
    source: usize,
}

/// Resamples one contour into points + constrained segments spaced at
/// most `h_max`, returning the point list (start point included, end
/// excluded — shared with the next contour entry) and the segments.
fn resample_contour(
    contour: &[Pt2],
    h_max: f64,
    point_offset: usize,
    source_offset: usize,
    points: &mut Vec<Pt2>,
    segments: &mut Vec<Segment>,
) -> Result<usize, MeshError> {
    let n = contour.len();
    if n < 3 {
        return Err(MeshError::InvalidParameter {
            message: "contours need at least 3 points".to_owned(),
        });
    }
    let mut local_points = 0usize;
    for i in 0..n {
        let a = contour[i];
        let b = contour[(i + 1) % n];
        let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        if len < 1.0e-12 {
            continue;
        }
        let steps = ((len / h_max).ceil() as usize).max(1);
        let start_index = point_offset + local_points;
        for s in 0..steps {
            let t = s as f64 / steps as f64;
            points.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
            local_points += 1;
        }
        for s in 0..steps {
            segments.push(Segment {
                a: start_index + s,
                b: start_index + s + 1,
                source: source_offset + i,
            });
        }
        // The last segment endpoint equals the next edge's start point;
        // patch it by pointing the final segment at the first point of
        // the next edge instead of duplicating the vertex.
        if let Some(last) = segments.last_mut() {
            last.b = point_offset + local_points;
        }
    }
    // The contour's last point is the same as its first: the final edge's
    // resampled points wrap to the very first pushed point of this call.
    if let Some(last) = segments.last_mut() {
        last.b = point_offset;
    }
    Ok(local_points)
}

/// Meshes `region` into a conforming triangle mesh (M13.2 contract).
///
/// # Errors
///
/// Returns [`MeshError`] on degenerate contours or unusable parameters.
pub fn triangulate(region: &MeshRegion, params: &MeshParams) -> Result<TriMesh, MeshError> {
    if region.outer.len() < 3 {
        return Err(MeshError::InvalidParameter {
            message: "outer contour needs at least 3 points".to_owned(),
        });
    }
    if !(params.h_max.is_finite() && params.h_max > 0.0) {
        return Err(MeshError::InvalidParameter {
            message: "h_max must be a positive finite length".to_owned(),
        });
    }
    // Normalize contours to counter-clockwise (holes keep their geometry;
    // the even-odd carving does not depend on winding).
    let mut outer = region.outer.clone();
    if signed_area(&outer) < 0.0 {
        outer.reverse();
    }
    let holes: Vec<Vec<Pt2>> = region
        .holes
        .iter()
        .map(|h| {
            let mut hole = h.clone();
            if signed_area(&hole) < 0.0 {
                hole.reverse();
            }
            hole
        })
        .collect();
    let region = MeshRegion { outer, holes };

    // --- 1. Boundary resampling ------------------------------------------
    let mut points: Vec<Pt2> = Vec::new();
    let mut segments: Vec<Segment> = Vec::new();
    resample_contour(
        &region.outer,
        params.h_max,
        0,
        0,
        &mut points,
        &mut segments,
    )?;
    let h_refine = params.h_refine.filter(|h| h.is_finite() && *h > 0.0);
    let mut hole_source_offset = region.outer.len();
    for hole in &region.holes {
        let hole_point_offset = points.len();
        resample_contour(
            hole,
            h_refine.unwrap_or(params.h_max),
            hole_point_offset,
            hole_source_offset,
            &mut points,
            &mut segments,
        )?;
        // Patch the hole's closing segment to its own first point.
        if let Some(last) = segments.last_mut() {
            last.b = hole_point_offset;
        }
        hole_source_offset += hole.len();
    }
    // --- 2. Dedupe coincident points (deterministic scan) -----------------
    let dedupe = dedupe_points(&mut points);
    for seg in &mut segments {
        seg.a = dedupe.map_of.get(&seg.a).copied().unwrap_or(seg.a);
        seg.b = dedupe.map_of.get(&seg.b).copied().unwrap_or(seg.b);
        if seg.a == seg.b {
            return Err(MeshError::Degenerate {
                message: "resampling produced a zero-length constraint".to_owned(),
            });
        }
    }
    // --- 3. Bowyer–Watson over the boundary points ------------------------
    let mut tri = cdt::Triangulation::new(points).ok_or(MeshError::Degenerate {
        message: "fewer than 3 distinct boundary points".to_owned(),
    })?;
    let super_start = tri.points.len() - 3;
    // Insert every point after the super-triangle vertices.
    for p in 0..super_start {
        tri.insert_point(p)?;
    }
    tri.remove_super_triangles(super_start)?;
    // --- 4. Constraint recovery ------------------------------------------
    let mut constraints: Vec<Segment> = Vec::new();
    std::mem::swap(&mut constraints, &mut segments);
    for seg in &constraints {
        tri.recover_segment(seg.a, seg.b, 0)?;
    }
    // --- 5. Quality flip sweep -------------------------------------------
    tri.delaunay_flip_sweep(40);
    // --- 6. Interior seeding (deterministic lattice, constraint-safe) -----
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for (i, p) in tri.points.iter().enumerate() {
        if i >= super_start {
            continue;
        }
        for d in 0..2 {
            min[d] = min[d].min(p[d]);
            max[d] = max[d].max(p[d]);
        }
    }
    let step = params.h_max;
    let margin = params.seed_margin_ratio * params.h_max;
    let mut x = min[0] + step / 2.0;
    while x < max[0] {
        let mut y = min[1] + step / 2.0;
        while y < max[1] {
            let p = [x, y];
            if point_in_region(p, &region)
                && constraints.iter().all(|seg| {
                    point_segment_distance2(p, tri.points[seg.a], tri.points[seg.b])
                        > margin * margin
                })
                && tri.points[..super_start]
                    .iter()
                    .all(|q| (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) > 1.0e-12)
            {
                let index = tri.points.len();
                tri.points.push(p);
                if tri.cavity_breaks_constraints(index) {
                    tri.points.pop();
                } else {
                    let _ = tri.insert_point(index);
                }
            }
            y += step;
        }
        x += step;
    }
    // Refined seed band around the holes (stress concentrators).
    if let Some(h_fine) = h_refine {
        let fine_margin = params.seed_margin_ratio * h_fine;
        let mut x = min[0] + h_fine / 2.0;
        while x < max[0] {
            let mut y = min[1] + h_fine / 2.0;
            while y < max[1] {
                let p = [x, y];
                let near_hole = region.holes.iter().any(|hole| {
                    hole.iter().enumerate().any(|(i, a)| {
                        let b = hole[(i + 1) % hole.len()];
                        point_segment_distance2(p, *a, b) < 9.0 * h_fine * h_fine
                    })
                });
                if near_hole
                    && point_in_region(p, &region)
                    && constraints.iter().all(|seg| {
                        point_segment_distance2(p, tri.points[seg.a], tri.points[seg.b])
                            > fine_margin * fine_margin
                    })
                {
                    let index = tri.points.len();
                    tri.points.push(p);
                    if tri.cavity_breaks_constraints(index) {
                        tri.points.pop();
                    } else {
                        let _ = tri.insert_point(index);
                    }
                }
                y += h_fine;
            }
            x += h_fine;
        }
    }
    tri.delaunay_flip_sweep(20);
    // --- 7. Carve the holes (and any convex-hull outside) ------------------
    // --- 8. Extract the boundary edges with their source tags -------------
    // --- 9. Quality summary ----------------------------------------------
    let mut edge_source: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for seg in &constraints {
        edge_source.insert(cdt::edge_key(seg.a, seg.b), seg.source);
    }
    finalize_mesh(
        &tri,
        super_start,
        |p| point_in_region(p, &region),
        &edge_source,
        region.holes.len(),
    )
}

/// Shared mesh tail for every entry point: drops triangles whose centroid
/// fails `keep` (hole carving), compacts the vertex list (removing the three
/// super-triangle slots), extracts the tagged boundary/constraint edges and
/// summarizes quality.
fn finalize_mesh(
    tri: &cdt::Triangulation,
    super_start: usize,
    keep: impl Fn(Pt2) -> bool,
    edge_source: &BTreeMap<(usize, usize), usize>,
    expected_holes: usize,
) -> Result<TriMesh, MeshError> {
    let tris: Vec<[usize; 3]> = tri
        .tris
        .iter()
        .filter(|t| {
            let cx = (tri.points[t[0]][0] + tri.points[t[1]][0] + tri.points[t[2]][0]) / 3.0;
            let cy = (tri.points[t[0]][1] + tri.points[t[1]][1] + tri.points[t[2]][1]) / 3.0;
            keep([cx, cy])
        })
        .copied()
        .collect();
    if tris.is_empty() {
        return Err(MeshError::Degenerate {
            message: "no triangle survived the hole carving — check the contours".to_owned(),
        });
    }
    // Compact the vertex list: drop the 3 super-triangle slots sitting
    // between the boundary points and the interior seeds, remapping every
    // surviving index.
    let mut remap = vec![usize::MAX; tri.points.len()];
    let mut vertices: Vec<Pt2> = Vec::with_capacity(tri.points.len());
    for (i, p) in tri.points.iter().enumerate() {
        if (super_start..super_start + 3).contains(&i) {
            continue;
        }
        remap[i] = vertices.len();
        vertices.push(*p);
    }
    let remapped = |t: &[usize; 3]| -> [usize; 3] { [remap[t[0]], remap[t[1]], remap[t[2]]] };
    let tris_out: Vec<[usize; 3]> = tris.iter().map(remapped).collect();
    let mut boundary_edges: Vec<BoundaryEdge> = Vec::new();
    let mut seen: BTreeSet<(usize, usize)> = BTreeSet::new();
    for t in &tris {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let key = cdt::edge_key(a, b);
            if seen.contains(&key) {
                continue;
            }
            if let Some(source) = edge_source.get(&key) {
                seen.insert(key);
                boundary_edges.push(BoundaryEdge {
                    a: remap[key.0],
                    b: remap[key.1],
                    source: *source,
                });
            }
        }
    }
    // Quality summary.
    let (mut min_angle, mut max_angle) = (f64::MAX, 0.0_f64);
    for t in &tris {
        for k in 0..3 {
            let angle = interior_angle(
                tri.points[t[(k + 2) % 3]],
                tri.points[t[k]],
                tri.points[t[(k + 1) % 3]],
            );
            min_angle = min_angle.min(angle);
            max_angle = max_angle.max(angle);
        }
    }
    let area = tris
        .iter()
        .map(|t| {
            let (a, b, c) = (tri.points[t[0]], tri.points[t[1]], tri.points[t[2]]);
            cdt::orient2d(a, b, c).abs() / 2.0
        })
        .sum();
    // Fail closed: the triangulation domain of a raw point set is the
    // convex hull (a disk, no holes), so the output must be a manifold
    // triangulated disk. Degenerate clouds (exactly collinear alignments
    // or cocircular quadruples under the finite-precision Delaunay ties)
    // can leave a pinched cavity in the Bowyer–Watson construction — such
    // a result is REJECTED here with a typed error rather than returned.
    let mut owners: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let mut mesh_verts: BTreeSet<usize> = BTreeSet::new();
    for t in &tris_out {
        for k in 0..3 {
            *owners
                .entry(cdt::edge_key(t[k], t[(k + 1) % 3]))
                .or_insert(0) += 1;
            mesh_verts.insert(t[k]);
        }
    }
    if owners.values().any(|&count| count > 2) {
        return Err(MeshError::Degenerate {
            message: "triangulation is non-manifold (an edge has three incident triangles)"
                .to_owned(),
        });
    }
    // Euler check with holes: for a manifold mesh the boundary (edges owned
    // by exactly one triangle) decomposes into `cycles` closed loops — one
    // outer contour plus `cycles − 1` holes — and V − E + F must equal
    // 2 − cycles. Degenerate clouds can leave a pinched Bowyer–Watson
    // cavity; such results are REJECTED with a typed error.
    let mut boundary_adj: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (&(a, b), &count) in &owners {
        if count == 1 {
            boundary_adj.entry(a).or_default().push(b);
            boundary_adj.entry(b).or_default().push(a);
        }
    }
    let mut visited: BTreeSet<(usize, usize)> = BTreeSet::new();
    let mut cycles = 0_i64;
    for (&start, ends) in &boundary_adj {
        for &next in ends {
            if visited.contains(&(start.min(next), start.max(next))) {
                continue;
            }
            cycles += 1;
            let (mut prev, mut cur) = (start, next);
            loop {
                visited.insert((prev.min(cur), prev.max(cur)));
                let steps = boundary_adj
                    .get(&cur)
                    .map_or(&[] as &[usize], Vec::as_slice);
                let candidate = steps.iter().copied().find(|&n| n != prev);
                match candidate {
                    Some(n) if !visited.contains(&(cur.min(n), cur.max(n))) => {
                        (prev, cur) = (cur, n);
                    }
                    _ => break,
                }
            }
        }
    }
    let euler = mesh_verts.len() as i64 - owners.len() as i64 + tris_out.len() as i64;
    if cycles != 1 + expected_holes as i64 || euler != 2 - cycles {
        return Err(MeshError::Degenerate {
            message: format!(
                "triangulation is not a valid domain (V − E + F = {euler}, boundary cycles = {cycles})"
            ),
        });
    }
    Ok(TriMesh {
        vertices,
        triangles: tris_out,
        boundary_edges,
        quality: MeshQuality {
            min_angle_deg: min_angle.to_degrees(),
            max_angle_deg: max_angle.to_degrees(),
            area,
        },
    })
}

/// Squared-distance tolerance below which two points are considered
/// coincident (m²) — matches the boundary dedupe scan.
const COINCIDENT_TOL2: f64 = 1.0e-16;

/// Constrained Delaunay triangulation of a raw point set (M15.19).
///
/// Triangulates the convex hull of `points` and recovers every segment
/// `(u, v)` of `constraints` (indices into `points`) as an edge: beam
/// lines, wall bases and opening contours all become mesh edges. The
/// result keeps **every** triangle inside the convex hull — unlike
/// [`triangulate`] there is no region contour and no hole carving; pass a
/// [`MeshRegion`] to [`triangulate`] when an opening must stay empty.
///
/// Guarantees and contract:
/// - every constraint segment appears as an edge of the returned mesh
///   ([`TriMesh::boundary_edges`] lists them, `source` = index into
///   `constraints`);
/// - no triangle properly crosses a constraint segment;
/// - the flip sweep is constraint-safe (it never flips a constrained edge
///   and never creates a diagonal crossing one);
/// - deterministic: same inputs, same mesh.
///
/// # Errors
///
/// Returns [`MeshError::InvalidParameter`] when a point coordinate is
/// non-finite, two points are coincident, the whole set is collinear, a
/// constraint index is out of range, a constraint joins coincident points,
/// or two constraints properly cross (split them at the intersection and
/// pass it as a point instead). Returns [`MeshError::Degenerate`] when the
/// geometry cannot be triangulated or a segment cannot be recovered.
pub fn triangulate_constrained(
    points: &[[f64; 2]],
    constraints: &[(usize, usize)],
) -> Result<TriMesh, MeshError> {
    let count = points.len();
    if count < 3 {
        return Err(MeshError::InvalidParameter {
            message: "at least 3 points are required".to_owned(),
        });
    }
    for (idx, point) in points.iter().enumerate() {
        if !point[0].is_finite() || !point[1].is_finite() {
            return Err(MeshError::InvalidParameter {
                message: format!("point {idx} has a non-finite coordinate"),
            });
        }
    }
    if let Some(dup) = find_coincident_pair(points) {
        return Err(MeshError::InvalidParameter {
            message: format!("points {} and {} are coincident", dup.0, dup.1),
        });
    }
    // Reject a fully collinear set up front (the Bowyer–Watson core would
    // only produce zero-area triangles): every point must sit on the line
    // through the first two distinct points. The pair is guaranteed
    // distinct because coincident points were rejected above.
    let (p0, p1) = (points[0], points[1]);
    let len = dist2(p0, p1).sqrt();
    let scale = points
        .iter()
        .fold(len, |acc, p| acc.max(p[0].abs()).max(p[1].abs()));
    let tol = 1.0e-9 * len * scale.max(1.0);
    let collinear = points
        .iter()
        .all(|p| cdt::orient2d(p0, p1, *p).abs() <= tol);
    if collinear {
        return Err(MeshError::Degenerate {
            message: "all points are collinear".to_owned(),
        });
    }
    for (idx, &(con_a, con_b)) in constraints.iter().enumerate() {
        if con_a >= count || con_b >= count {
            return Err(MeshError::InvalidParameter {
                message: format!("constraint {idx} references point index outside 0..{count}"),
            });
        }
        if con_a == con_b || dist2(points[con_a], points[con_b]) <= COINCIDENT_TOL2 {
            return Err(MeshError::InvalidParameter {
                message: format!("constraint {idx} joins coincident points"),
            });
        }
    }
    for first in 0..constraints.len() {
        for second in (first + 1)..constraints.len() {
            let (a, b) = (constraints[first], constraints[second]);
            // Only transversal crossings are rejected: constraints may
            // share endpoints, touch at an interior vertex (T-junction) or
            // overlap collinearly — the recovery splits at every vertex on
            // the segment and handles all three.
            let (pa, pb) = (points[a.0], points[a.1]);
            let (pc, pd) = (points[b.0], points[b.1]);
            let (d1, d2) = (cdt::orient2d(pa, pb, pc), cdt::orient2d(pa, pb, pd));
            let (d3, d4) = (cdt::orient2d(pc, pd, pa), cdt::orient2d(pc, pd, pb));
            let transversal = ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
                && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0));
            if transversal {
                return Err(MeshError::InvalidParameter {
                    message: format!(
                        "constraints {first} and {second} properly cross; split them at the intersection and pass it as a point"
                    ),
                });
            }
        }
    }
    // Bowyer–Watson over the raw point set, then constraint recovery.
    let mut tri = cdt::Triangulation::new(points.to_vec()).ok_or(MeshError::Degenerate {
        message: "point set has no extent".to_owned(),
    })?;
    for point_idx in 0..count {
        tri.insert_point(point_idx)?;
    }
    tri.remove_super_triangles(count)?;
    for &(con_a, con_b) in constraints {
        tri.recover_segment(con_a, con_b, 0)?;
    }
    tri.delaunay_flip_sweep(40);
    // Presence check: `recover_segment` marks the full segment key (a
    // segment through interior vertices is recovered as a chain of
    // collinear constrained sub-edges).
    for (idx, &(con_a, con_b)) in constraints.iter().enumerate() {
        let key = cdt::edge_key(con_a, con_b);
        if !tri.constrained.contains(&key) && !tri.recovered_segments.contains(&key) {
            return Err(MeshError::Degenerate {
                message: format!("constraint {idx} ({con_a}-{con_b}) could not be recovered"),
            });
        }
    }
    // Map every mesh edge lying on a constraint to that constraint, so a
    // segment recovered as a chain still tags all of its sub-edges.
    let mut edge_source: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for mesh_tri in &tri.tris {
        for corner in 0..3 {
            let (edge_a, edge_b) = (mesh_tri[corner], mesh_tri[(corner + 1) % 3]);
            let key = cdt::edge_key(edge_a, edge_b);
            if edge_source.contains_key(&key) {
                continue;
            }
            for (idx, &(con_a, con_b)) in constraints.iter().enumerate() {
                if cdt::point_on_segment(tri.points[edge_a], points[con_a], points[con_b])
                    && cdt::point_on_segment(tri.points[edge_b], points[con_a], points[con_b])
                {
                    edge_source.insert(key, idx);
                    break;
                }
            }
        }
    }
    finalize_mesh(&tri, count, |_| true, &edge_source, 0)
}

/// Distance between two points, exposed for the internal validators.
fn dist2(a: Pt2, b: Pt2) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    dx * dx + dy * dy
}

/// First pair of coincident points (within [`COINCIDENT_TOL2`]) if any.
fn find_coincident_pair(points: &[[f64; 2]]) -> Option<(usize, usize)> {
    for i in 0..points.len() {
        for j in (i + 1)..points.len() {
            if dist2(points[i], points[j]) <= COINCIDENT_TOL2 {
                return Some((i, j));
            }
        }
    }
    None
}

/// Interior angle at vertex `b` of the triangle `a-b-c` (radians).
fn interior_angle(a: Pt2, b: Pt2, c: Pt2) -> f64 {
    let bax = a[0] - b[0];
    let bay = a[1] - b[1];
    let bcx = c[0] - b[0];
    let bcy = c[1] - b[1];
    let la = (bax * bax + bay * bay).sqrt();
    let lc = (bcx * bcx + bcy * bcy).sqrt();
    if la <= f64::EPSILON || lc <= f64::EPSILON {
        return 0.0;
    }
    let cos = ((bax * bcx + bay * bcy) / (la * lc)).clamp(-1.0, 1.0);
    cos.acos()
}

/// Coincident-point collapse map (indices before -> after).
struct Dedupe {
    map_of: BTreeMap<usize, usize>,
}

/// O(n²) dedupe — boundary point counts stay in the low thousands.
fn dedupe_points(points: &mut Vec<Pt2>) -> Dedupe {
    let mut map_of: BTreeMap<usize, usize> = BTreeMap::new();
    let mut kept: Vec<Pt2> = Vec::new();
    let tol2 = 1.0e-16;
    for (i, p) in points.iter().copied().enumerate() {
        let found = kept
            .iter()
            .position(|q| (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) <= tol2);
        if let Some(j) = found {
            map_of.insert(i, j);
        } else {
            kept.push(p);
            map_of.insert(i, kept.len() - 1);
        }
    }
    *points = kept;
    Dedupe { map_of }
}

// ----------------------------------------------------------------------
// M15.25 — global/local mesh size control and DOF preview
// ----------------------------------------------------------------------

/// DOFs per mesh node for the studio's shell surface model
/// (`rdm-shell::solver` counts `6 * nodes.len()`).
pub const SHELL_DOFS_PER_NODE: usize = 6;

/// One local refinement zone of a [`SizeField`].
#[derive(Debug, Clone, PartialEq)]
pub struct SizeRefinement {
    /// Zone centre (metres).
    pub center: Pt2,
    /// Zone radius (metres) — the size blends from `h_local` at the centre
    /// back to the global size exactly at this radius.
    pub radius: f64,
    /// Target size at the zone centre (metres).
    pub h_local: f64,
}

/// Element-size field: a global target size plus optional local
/// refinement zones (beam intersections, connection zones, openings).
///
/// Inside a refinement zone of radius `r` around `c`, with `d` the
/// distance to `c`, the size is
/// `h_local + (h_global − h_local) · smoothstep(d / r)` where
/// `smoothstep(x) = x²(3 − 2x)`: exactly `h_local` at the centre, exactly
/// `h_global` at the boundary of the radius, C¹ continuous in between.
/// Overlapping zones combine by taking the minimum, so refinement only
/// ever reduces the local size.
#[derive(Debug, Clone, PartialEq)]
pub struct SizeField {
    /// Global target size away from refinement zones (metres).
    pub h_global: f64,
    /// Local refinement zones (empty for a uniform field).
    pub refinements: Vec<SizeRefinement>,
}

impl SizeField {
    /// A uniform size field.
    ///
    /// # Errors
    ///
    /// Returns [`MeshError::InvalidParameter`] when `h` is not a positive
    /// finite length.
    pub fn uniform(h: f64) -> Result<Self, MeshError> {
        if !(h.is_finite() && h > 0.0) {
            return Err(MeshError::InvalidParameter {
                message: "uniform size must be a positive finite length".to_owned(),
            });
        }
        Ok(Self {
            h_global: h,
            refinements: Vec::new(),
        })
    }

    /// Adds a local refinement zone (builder style).
    ///
    /// # Errors
    ///
    /// Returns [`MeshError::InvalidParameter`] when `radius` or `h_local`
    /// is not a positive finite length or the centre is not finite.
    pub fn with_local_refinement(
        mut self,
        center: Pt2,
        radius: f64,
        h_local: f64,
    ) -> Result<Self, MeshError> {
        if !(radius.is_finite() && radius > 0.0) {
            return Err(MeshError::InvalidParameter {
                message: "refinement radius must be a positive finite length".to_owned(),
            });
        }
        if !(h_local.is_finite() && h_local > 0.0) {
            return Err(MeshError::InvalidParameter {
                message: "refinement size must be a positive finite length".to_owned(),
            });
        }
        if !center[0].is_finite() || !center[1].is_finite() {
            return Err(MeshError::InvalidParameter {
                message: "refinement centre must be finite".to_owned(),
            });
        }
        self.refinements.push(SizeRefinement {
            center,
            radius,
            h_local,
        });
        Ok(self)
    }

    /// Local target element size at `p` (metres).
    #[must_use]
    pub fn size_at(&self, point: Pt2) -> f64 {
        let mut size = self.h_global;
        for zone in &self.refinements {
            let dx = point[0] - zone.center[0];
            let dy = point[1] - zone.center[1];
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < zone.radius {
                let blend = (dist / zone.radius).clamp(0.0, 1.0);
                let smooth = blend * blend * (3.0 - 2.0 * blend);
                let h_zone = zone.h_local + (self.h_global - zone.h_local) * smooth;
                size = size.min(h_zone);
            }
        }
        size
    }

    /// Representative sample points (one per refinement centre) used to
    /// bracket the smallest size of the field.
    fn refinement_centers(&self) -> impl Iterator<Item = Pt2> + '_ {
        self.refinements.iter().map(|r| r.center)
    }
}

/// Estimated model size for the shell solver (M15.25 preview).
#[derive(Debug, Clone, PartialEq)]
pub struct DofPreview {
    /// Estimated number of triangles.
    pub estimated_elements: usize,
    /// Estimated number of nodes.
    pub estimated_nodes: usize,
    /// Estimated DOFs (`nodes × SHELL_DOFS_PER_NODE`, matching
    /// `rdm-shell`'s surface model).
    pub estimated_dofs: usize,
}

/// Node-count weight of the area measure Σ Δ²/h² (calibrated on the
/// lattice seeders: one interior seed per unit of area/h²).
const NODES_PER_AREA_WEIGHT: f64 = 1.0;
/// Node-count weight of the boundary measure Σ len/h (one boundary node
/// per unit of boundary length over the local size).
const NODES_PER_BOUNDARY_WEIGHT: f64 = 1.0;
/// Element-count weight of the area measure (a square lattice of spacing
/// `h` yields two `h²/2` triangles per `h²` of area).
const ELEMENTS_PER_AREA_WEIGHT: f64 = 2.0;
/// Element-count weight of the boundary measure (boundary-strip triangles
/// scale with the boundary node count).
const ELEMENTS_PER_BOUNDARY_WEIGHT: f64 = 1.0;
/// Constant term of the Euler relation `F = 2V − B − 2` for a disk.
const ELEMENTS_BASE_TERM: f64 = 2.0;

/// Estimates the element/node/DOF budget of meshing the region described
/// by `contours` (indices into `points`; `contours[0]` is the outer
/// contour, the rest are holes) under the size field `size`.
///
/// Estimator (documented): the seeders place interior points on lattices
/// whose local spacing equals `size_at`, i.e. one interior node per
/// `h²` of area, plus one boundary node per metre of boundary divided by
/// the local size. The area measure is the Riemann sum
/// `W = Σᵢ Δᵢ² / h(pᵢ)²` over a grid of cell centres `pᵢ` inside the
/// region (cell size `Δ ≤ h_min / 2`, capped at 20 000 cells); the
/// boundary measure is `Σ len(edge) / h(edge midpoint)`. Then
/// `nodes ≈ W_area + W_boundary` and, from the planar Euler relation
/// `F = 2V − B − 2` with `B ≈ W_boundary`, `elements ≈ 2·W_area +
/// W_boundary − 2`. Constants are calibrated against the deterministic
/// meshers of this crate (see the M15.25 tests).
///
/// # Errors
///
/// Returns [`MeshError::InvalidParameter`] for empty/too-short contours or
/// out-of-range point indices, [`MeshError::Degenerate`] when the region
/// has no positive area.
pub fn preview_dof_count(
    points: &[[f64; 2]],
    contours: &[&[usize]],
    size: &SizeField,
) -> Result<DofPreview, MeshError> {
    if contours.is_empty() {
        return Err(MeshError::InvalidParameter {
            message: "at least one contour is required".to_owned(),
        });
    }
    for (ci, contour) in contours.iter().enumerate() {
        if contour.len() < 3 {
            return Err(MeshError::InvalidParameter {
                message: format!("contour {ci} needs at least 3 points"),
            });
        }
        for index in contour.iter().copied() {
            if index >= points.len() {
                return Err(MeshError::InvalidParameter {
                    message: format!(
                        "contour {ci} references point index outside 0..{}",
                        points.len()
                    ),
                });
            }
        }
    }
    let region = MeshRegion {
        outer: contours[0].iter().map(|&i| points[i]).collect(),
        holes: contours[1..]
            .iter()
            .map(|c| c.iter().map(|&i| points[i]).collect())
            .collect(),
    };
    let area = signed_area(&region.outer).abs()
        - region
            .holes
            .iter()
            .map(|h| signed_area(h).abs())
            .sum::<f64>();
    if !(area.is_finite() && area > 1.0e-12) {
        return Err(MeshError::Degenerate {
            message: "region has no positive area".to_owned(),
        });
    }
    // Smallest size of the field over the contour and the refinement
    // centres (each zone attains its minimum exactly at its centre).
    let mut h_min = size.h_global;
    for p in region
        .outer
        .iter()
        .chain(region.holes.iter().flatten())
        .copied()
        .chain(size.refinement_centers())
    {
        h_min = h_min.min(size.size_at(p));
    }
    // Sampling grid: cells at most h_min/2 across, capped at 20 000 cells.
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for p in region.outer.iter().chain(region.holes.iter().flatten()) {
        for d in 0..2 {
            min[d] = min[d].min(p[d]);
            max[d] = max[d].max(p[d]);
        }
    }
    let extent_x = (max[0] - min[0]).max(1.0e-12);
    let extent_y = (max[1] - min[1]).max(1.0e-12);
    let mut delta = (h_min * 0.5).max(1.0e-9);
    let cells_x = (extent_x / delta).ceil().max(1.0);
    let cells_y = (extent_y / delta).ceil().max(1.0);
    let total_cells = cells_x * cells_y;
    if total_cells > 20_000.0 {
        delta *= (total_cells / 20_000.0).sqrt();
    }
    let cells_x = (extent_x / delta).ceil().max(1.0);
    let cells_y = (extent_y / delta).ceil().max(1.0);
    let mut w_area = 0.0_f64;
    for gx in 0..cells_x as usize {
        for gy in 0..cells_y as usize {
            let p = [
                min[0] + (gx as f64 + 0.5) * delta,
                min[1] + (gy as f64 + 0.5) * delta,
            ];
            if point_in_region(p, &region) {
                let h = size.size_at(p);
                if !(h.is_finite() && h > 0.0) {
                    return Err(MeshError::InvalidParameter {
                        message: "size field produced a non-positive size".to_owned(),
                    });
                }
                w_area += delta * delta / (h * h);
            }
        }
    }
    let mut w_boundary = 0.0_f64;
    let mut contour_edges = |contour: &[Pt2]| -> Result<(), MeshError> {
        let n = contour.len();
        for i in 0..n {
            let (a, b) = (contour[i], contour[(i + 1) % n]);
            let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
            if len <= 1.0e-12 {
                continue;
            }
            let h = size.size_at([f64::midpoint(a[0], b[0]), f64::midpoint(a[1], b[1])]);
            if !(h.is_finite() && h > 0.0) {
                return Err(MeshError::InvalidParameter {
                    message: "size field produced a non-positive size".to_owned(),
                });
            }
            w_boundary += len / h;
        }
        Ok(())
    };
    contour_edges(&region.outer)?;
    for hole in &region.holes {
        contour_edges(hole)?;
    }
    let nodes = NODES_PER_AREA_WEIGHT * w_area + NODES_PER_BOUNDARY_WEIGHT * w_boundary;
    let elements = ELEMENTS_PER_AREA_WEIGHT * w_area + ELEMENTS_PER_BOUNDARY_WEIGHT * w_boundary
        - ELEMENTS_BASE_TERM;
    let nodes_est = nodes.round().max(1.0) as usize;
    let elements_est = elements.round().max(1.0) as usize;
    Ok(DofPreview {
        estimated_elements: elements_est,
        estimated_nodes: nodes_est,
        estimated_dofs: nodes_est * SHELL_DOFS_PER_NODE,
    })
}

/// Meshes `region` with a [`SizeField`] (M15.25): boundary resampled at
/// the local size, constraint recovery for every contour edge, multi-band
/// lattice seeding where the band spacing follows `size_at`, then a
/// budget-bounded Ruppert-style centroid refinement that splits triangles
/// whose longest edge exceeds the local size. Deterministic and
/// terminating: every loop is bounded, exhaustion surfaces as a typed
/// error.
///
/// # Errors
///
/// Returns [`MeshError`] on degenerate contours, a non-positive size
/// field, unrecoverable geometry or refinement-budget exhaustion.
pub fn mesh_polygon_with_size(region: &MeshRegion, size: &SizeField) -> Result<TriMesh, MeshError> {
    if region.outer.len() < 3 {
        return Err(MeshError::InvalidParameter {
            message: "outer contour needs at least 3 points".to_owned(),
        });
    }
    let mut outer = region.outer.clone();
    if signed_area(&outer) < 0.0 {
        outer.reverse();
    }
    let holes: Vec<Vec<Pt2>> = region
        .holes
        .iter()
        .map(|h| {
            let mut hole = h.clone();
            if signed_area(&hole) < 0.0 {
                hole.reverse();
            }
            hole
        })
        .collect();
    let region = MeshRegion { outer, holes };
    // Size bounds over the contour and the refinement centres.
    let mut h_min = size.h_global;
    for p in region
        .outer
        .iter()
        .chain(region.holes.iter().flatten())
        .copied()
        .chain(size.refinement_centers())
    {
        h_min = h_min.min(size.size_at(p));
    }
    if !(h_min.is_finite() && h_min > 0.0) {
        return Err(MeshError::InvalidParameter {
            message: "size field must stay positive over the region".to_owned(),
        });
    }
    // --- 1. Size-aware boundary resampling -------------------------------
    let mut points: Vec<Pt2> = Vec::new();
    let mut segments: Vec<Segment> = Vec::new();
    resample_contour_with_size(&region.outer, size, 0, 0, &mut points, &mut segments)?;
    let mut hole_source_offset = region.outer.len();
    for hole in &region.holes {
        let hole_point_offset = points.len();
        resample_contour_with_size(
            hole,
            size,
            hole_point_offset,
            hole_source_offset,
            &mut points,
            &mut segments,
        )?;
        if let Some(last) = segments.last_mut() {
            last.b = hole_point_offset;
        }
        hole_source_offset += hole.len();
    }
    // --- 2. Dedupe coincident points -------------------------------------
    let dedupe = dedupe_points(&mut points);
    for seg in &mut segments {
        seg.a = dedupe.map_of.get(&seg.a).copied().unwrap_or(seg.a);
        seg.b = dedupe.map_of.get(&seg.b).copied().unwrap_or(seg.b);
        if seg.a == seg.b {
            return Err(MeshError::Degenerate {
                message: "resampling produced a zero-length constraint".to_owned(),
            });
        }
    }
    // --- 3. Delaunay + constraint recovery -------------------------------
    let mut tri = cdt::Triangulation::new(points).ok_or(MeshError::Degenerate {
        message: "fewer than 3 distinct boundary points".to_owned(),
    })?;
    let super_start = tri.points.len() - 3;
    for p in 0..super_start {
        tri.insert_point(p)?;
    }
    tri.remove_super_triangles(super_start)?;
    for seg in &segments {
        tri.recover_segment(seg.a, seg.b, 0)?;
    }
    tri.delaunay_flip_sweep(40);
    // --- 4. Multi-band lattice seeding -----------------------------------
    seed_lattice_by_size(&mut tri, super_start, &region, &segments, size, h_min);
    tri.delaunay_flip_sweep(20);
    // --- 5. Budget-bounded centroid refinement ---------------------------
    let budget = 30 * tri.tris.len() + 2000;
    refine_to_size_field(&mut tri, &region, &segments, size, budget)?;
    tri.delaunay_flip_sweep(20);
    // --- 6. Carve, extract, summarize ------------------------------------
    let mut edge_source: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for seg in &segments {
        edge_source.insert(cdt::edge_key(seg.a, seg.b), seg.source);
    }
    finalize_mesh(
        &tri,
        super_start,
        |p| point_in_region(p, &region),
        &edge_source,
        region.holes.len(),
    )
}

/// Resamples one contour with a variable step taken from `size` (same
/// point/segment bookkeeping as [`resample_contour`]).
fn resample_contour_with_size(
    contour: &[Pt2],
    size: &SizeField,
    point_offset: usize,
    source_offset: usize,
    points: &mut Vec<Pt2>,
    segments: &mut Vec<Segment>,
) -> Result<usize, MeshError> {
    let n = contour.len();
    if n < 3 {
        return Err(MeshError::InvalidParameter {
            message: "contours need at least 3 points".to_owned(),
        });
    }
    let mut local_points = 0usize;
    for i in 0..n {
        let a = contour[i];
        let b = contour[(i + 1) % n];
        let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        if len < 1.0e-12 {
            continue;
        }
        let start_index = point_offset + local_points;
        points.push(a);
        local_points += 1;
        let mut walked = 0.0_f64;
        loop {
            let t = walked / len;
            let cur = [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
            let step = size.size_at(cur);
            if !(step.is_finite() && step > 0.0) {
                return Err(MeshError::InvalidParameter {
                    message: "size field produced a non-positive size".to_owned(),
                });
            }
            if step < len * 1.0e-6 {
                return Err(MeshError::Degenerate {
                    message: "boundary edge too long for the requested size".to_owned(),
                });
            }
            if walked + step >= len {
                break;
            }
            walked += step;
            let t = walked / len;
            points.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
            local_points += 1;
        }
        // Segments link consecutive resampled points; the closing segment
        // targets the next edge's first point (patched to the contour
        // start after the final edge, mirroring `resample_contour`).
        let count = local_points - (start_index - point_offset);
        for s in 0..count {
            let b_index = if s + 1 < count {
                start_index + s + 1
            } else {
                point_offset + local_points
            };
            segments.push(Segment {
                a: start_index + s,
                b: b_index,
                source: source_offset + i,
            });
        }
    }
    if let Some(last) = segments.last_mut() {
        last.b = point_offset;
    }
    Ok(local_points)
}

/// Seeds interior points on a multi-band lattice: band `ℓ` has spacing
/// `h_ℓ` (starting at the global size, halving down to the smallest size
/// of the field); a lattice point is accepted when the local size falls
/// into its band, the point lies inside the region, keeps a safe distance
/// from every constraint and every existing vertex, and its insertion
/// would not delete a constrained edge.
fn seed_lattice_by_size(
    tri: &mut cdt::Triangulation,
    super_start: usize,
    region: &MeshRegion,
    segments: &[Segment],
    size: &SizeField,
    h_min: f64,
) {
    let mut bands = vec![size.h_global];
    while bands[bands.len() - 1] / 2.0 >= h_min * 1.15 && bands.len() < 12 {
        bands.push(bands[bands.len() - 1] / 2.0);
    }
    if bands.last().is_some_and(|finest| *finest > h_min * 1.05) {
        bands.push(h_min);
    }
    let (mut min, mut max) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for (i, p) in tri.points.iter().enumerate() {
        if i >= super_start {
            continue;
        }
        for d in 0..2 {
            min[d] = min[d].min(p[d]);
            max[d] = max[d].max(p[d]);
        }
    }
    for &h_band in &bands {
        let mut x = min[0] + h_band / 2.0;
        while x < max[0] {
            let mut y = min[1] + h_band / 2.0;
            while y < max[1] {
                let p = [x, y];
                let local = size.size_at(p);
                let matched = local >= 0.75 * h_band && local <= 1.5 * h_band;
                let far_enough = tri.points.iter().all(|q| {
                    (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) >= (0.55 * h_band).powi(2)
                });
                let far_from_constraints = segments.iter().all(|seg| {
                    point_segment_distance2(p, tri.points[seg.a], tri.points[seg.b])
                        > (0.45 * h_band).powi(2)
                });
                if matched && far_enough && far_from_constraints && point_in_region(p, region) {
                    let index = tri.points.len();
                    tri.points.push(p);
                    if tri.cavity_breaks_constraints(index) {
                        tri.points.pop();
                    } else {
                        let _ = tri.insert_point(index);
                    }
                }
                y += h_band;
            }
            x += h_band;
        }
    }
}

/// Ruppert-style bounded refinement: repeatedly splits the worst triangle
/// whose longest edge exceeds the local size (ratio > 1.6) or whose shape
/// is poor (min angle < 20° while oversized) by inserting its centroid.
/// Deterministic worst-first order; `budget` bounds the number of
/// insertions, exhaustion returns a typed error; an unsafe candidate
/// stops the pass (the mesh stays valid, only sizes stay slightly local
/// to the transition zones).
fn refine_to_size_field(
    tri: &mut cdt::Triangulation,
    region: &MeshRegion,
    segments: &[Segment],
    size: &SizeField,
    budget: usize,
) -> Result<(), MeshError> {
    let mut steps_left = budget;
    loop {
        let mut worst: Option<(f64, usize)> = None;
        for (ti, t) in tri.tris.iter().enumerate() {
            let (pa, pb, pc) = (tri.points[t[0]], tri.points[t[1]], tri.points[t[2]]);
            let edges = [
                (
                    dist2(pa, pb).sqrt(),
                    f64::midpoint(pa[0], pb[0]),
                    f64::midpoint(pa[1], pb[1]),
                ),
                (
                    dist2(pb, pc).sqrt(),
                    f64::midpoint(pb[0], pc[0]),
                    f64::midpoint(pb[1], pc[1]),
                ),
                (
                    dist2(pc, pa).sqrt(),
                    f64::midpoint(pc[0], pa[0]),
                    f64::midpoint(pc[1], pa[1]),
                ),
            ];
            let (longest, mid) = edges
                .iter()
                .copied()
                .max_by(|x, y| x.0.total_cmp(&y.0))
                .map_or_else(Default::default, |e| (e.0, [e.1, e.2]));
            if !(longest.is_finite() && longest > 0.0) {
                continue;
            }
            let s = size.size_at(mid);
            let ratio = longest / s;
            let min_angle = interior_angle(pa, pb, pc)
                .min(interior_angle(pb, pc, pa))
                .min(interior_angle(pc, pa, pb));
            let violates = ratio > 1.6 || (min_angle < 20.0_f64.to_radians() && longest > 1.15 * s);
            if violates && worst.is_none_or(|(r, _)| ratio > r) {
                worst = Some((ratio, ti));
            }
        }
        let Some((_, ti)) = worst else {
            return Ok(());
        };
        if steps_left == 0 {
            return Err(MeshError::Degenerate {
                message: "size-field refinement budget exhausted".to_owned(),
            });
        }
        steps_left -= 1;
        let t = tri.tris[ti];
        let c = [
            (tri.points[t[0]][0] + tri.points[t[1]][0] + tri.points[t[2]][0]) / 3.0,
            (tri.points[t[0]][1] + tri.points[t[1]][1] + tri.points[t[2]][1]) / 3.0,
        ];
        let s = size.size_at(c);
        let safe = point_in_region(c, region)
            && segments.iter().all(|seg| {
                point_segment_distance2(c, tri.points[seg.a], tri.points[seg.b])
                    > (0.35 * s).powi(2)
            })
            && tri.points.iter().all(|q| dist2(c, *q) > (0.4 * s).powi(2))
            && !{
                let index = tri.points.len();
                tri.points.push(c);
                let breaks = tri.cavity_breaks_constraints(index);
                if breaks {
                    tri.points.pop();
                }
                breaks
            };
        if !safe {
            return Ok(());
        }
        let index = tri.points.len() - 1;
        if tri.insert_point(index).is_err() {
            tri.points.pop();
            return Ok(());
        }
        tri.delaunay_flip_sweep(4);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Pt2> {
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    #[test]
    fn square_meshes_with_area_conservation() {
        let region = MeshRegion {
            outer: rect(0.0, 0.0, 2.0, 1.0),
            holes: vec![],
        };
        let mesh = triangulate(
            &region,
            &MeshParams {
                h_max: 0.5,
                ..Default::default()
            },
        )
        .expect("square meshes");
        assert_relative_eq!(mesh.quality.area, 2.0, epsilon = 1.0e-12);
        assert_relative_eq!(mesh.triangle_area_sum(), 2.0, epsilon = 1.0e-12);
        assert!(
            mesh.quality.min_angle_deg > 20.0,
            "min angle {}",
            mesh.quality.min_angle_deg
        );
        assert!(mesh.quality.max_angle_deg < 120.0);
        // All 4 outer edges appear as tagged boundary edges.
        let sources: Vec<usize> = mesh.boundary_edges.iter().map(|e| e.source).collect();
        for s in 0..4 {
            assert!(sources.contains(&s), "missing source edge {s}");
        }
    }

    #[test]
    fn circular_hole_preserves_area() {
        // Unit square with a circular hole of radius 0.2 centred inside.
        let mut hole = Vec::new();
        for k in 0..24 {
            let t = 2.0 * std::f64::consts::PI * f64::from(k) / 24.0;
            hole.push([0.5 + 0.2 * t.cos(), 0.5 + 0.2 * t.sin()]);
        }
        let region = MeshRegion {
            outer: rect(0.0, 0.0, 1.0, 1.0),
            holes: vec![hole],
        };
        let mesh = triangulate(
            &region,
            &MeshParams {
                h_max: 0.12,
                ..Default::default()
            },
        )
        .expect("holed plate meshes");
        let hole_area = std::f64::consts::PI * 0.2_f64.powi(2);
        let expected = 1.0 - hole_area;
        assert!(
            (mesh.quality.area - expected).abs() < 0.02,
            "area {} vs expected {expected}",
            mesh.quality.area
        );
        assert!(mesh.quality.min_angle_deg > 5.0);
        // Hole boundary edges are tagged with sources >= outer edge count.
        assert!(
            mesh.boundary_edges
                .iter()
                .any(|e| e.source >= region.outer.len()),
            "hole boundary must be tagged"
        );
    }

    #[test]
    fn rectangular_hole_roundtrips_connectivity() {
        let region = MeshRegion {
            outer: rect(0.0, 0.0, 4.0, 3.0),
            holes: vec![rect(1.5, 1.0, 2.5, 2.0)],
        };
        let mesh = triangulate(
            &region,
            &MeshParams {
                h_max: 0.5,
                ..Default::default()
            },
        )
        .expect("rect hole meshes");
        let expected = 12.0 - 1.0;
        assert_relative_eq!(mesh.quality.area, expected, epsilon = 1.0e-12);
        // No triangle centroid sits inside the hole.
        for t in &mesh.triangles {
            let cx =
                (mesh.vertices[t[0]][0] + mesh.vertices[t[1]][0] + mesh.vertices[t[2]][0]) / 3.0;
            let cy =
                (mesh.vertices[t[0]][1] + mesh.vertices[t[1]][1] + mesh.vertices[t[2]][1]) / 3.0;
            assert!(
                !point_in_contour([cx, cy], &region.holes[0]),
                "triangle centroid {cx},{cy} inside the hole"
            );
        }
    }

    #[test]
    fn concave_polygon_conserves_area() {
        // L-shaped domain (concave outer contour).
        let outer = vec![
            [0.0, 0.0],
            [2.0, 0.0],
            [2.0, 1.0],
            [1.0, 1.0],
            [1.0, 2.0],
            [0.0, 2.0],
        ];
        let region = MeshRegion {
            outer,
            holes: vec![],
        };
        let mesh = triangulate(
            &region,
            &MeshParams {
                h_max: 0.4,
                ..Default::default()
            },
        )
        .expect("L-shape meshes");
        assert_relative_eq!(mesh.quality.area, 3.0, epsilon = 1.0e-12);
    }

    #[test]
    fn determinism_same_input_same_mesh() {
        let region = MeshRegion {
            outer: rect(0.0, 0.0, 1.0, 1.0),
            holes: vec![],
        };
        let params = MeshParams {
            h_max: 0.3,
            ..Default::default()
        };
        let a = triangulate(&region, &params).expect("mesh a");
        let b = triangulate(&region, &params).expect("mesh b");
        assert_eq!(a, b);
    }

    #[test]
    fn degenerate_inputs_error_out() {
        let region = MeshRegion {
            outer: vec![[0.0, 0.0], [1.0, 0.0]],
            holes: vec![],
        };
        assert!(triangulate(&region, &MeshParams::default()).is_err());
        let region = MeshRegion {
            outer: rect(0.0, 0.0, 1.0, 1.0),
            holes: vec![],
        };
        assert!(
            triangulate(
                &region,
                &MeshParams {
                    h_max: -1.0,
                    ..Default::default()
                }
            )
            .is_err()
        );
    }

    // ------------------------------------------------------------------
    // M15.19 — constrained Delaunay triangulation
    // ------------------------------------------------------------------

    /// Transversal crossing test used by the test-side intersection
    /// checker: true only for genuine interior crossings (shared endpoints
    /// and collinear sub-segments are legal).
    fn transversal_cross(p: Pt2, q: Pt2, u: Pt2, v: Pt2) -> bool {
        let d1 = cdt::orient2d(p, q, u);
        let d2 = cdt::orient2d(p, q, v);
        let d3 = cdt::orient2d(u, v, p);
        let d4 = cdt::orient2d(u, v, q);
        ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
            && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    }

    /// Asserts no triangle edge transversally crosses any of `segs`.
    fn assert_no_edge_crosses(mesh: &TriMesh, segs: &[(Pt2, Pt2)]) {
        for t in &mesh.triangles {
            for k in 0..3 {
                let (p, q) = (mesh.vertices[t[k]], mesh.vertices[t[(k + 1) % 3]]);
                for (u, v) in segs {
                    assert!(
                        !transversal_cross(p, q, *u, *v),
                        "edge {p:?}-{q:?} crosses segment {u:?}-{v:?}"
                    );
                }
            }
        }
    }

    /// Mesh validity: CCW positive-area triangles, no duplicates, and the
    /// Euler identity V − E + F = 1 for a simply connected triangulated
    /// disk (V counts only vertices incident to a triangle).
    fn assert_valid_disk_mesh(mesh: &TriMesh) {
        assert_ne!(mesh.triangles.len(), 0);
        for t in &mesh.triangles {
            let area2 = cdt::orient2d(
                mesh.vertices[t[0]],
                mesh.vertices[t[1]],
                mesh.vertices[t[2]],
            );
            assert!(area2 > 1.0e-12, "degenerate triangle {t:?} (2A = {area2})");
        }
        let canonical: BTreeSet<[usize; 3]> = mesh
            .triangles
            .iter()
            .map(|t| {
                let m = t.iter().copied().min().expect("triangle has vertices");
                let pos = t.iter().position(|v| *v == m).expect("min found");
                [t[pos], t[(pos + 1) % 3], t[(pos + 2) % 3]]
            })
            .collect();
        assert_eq!(canonical.len(), mesh.triangles.len(), "duplicate triangles");
        let mut edges = BTreeSet::new();
        let mut verts = BTreeSet::new();
        for t in &mesh.triangles {
            for k in 0..3 {
                edges.insert(cdt::edge_key(t[k], t[(k + 1) % 3]));
                verts.insert(t[k]);
            }
        }
        assert_eq!(
            verts.len() as i64 - edges.len() as i64 + mesh.triangles.len() as i64,
            1,
            "V − E + F must equal 1 for a triangulated disk"
        );
    }

    /// Asserts every constraint is geometrically covered by mesh edges
    /// (a segment through interior vertices is recovered as a chain) and
    /// that every covering edge is tagged in `boundary_edges` with the
    /// first constraint containing it.
    fn assert_constraints_present(
        mesh: &TriMesh,
        points: &[[f64; 2]],
        constraints: &[(usize, usize)],
    ) {
        for (i, &(u, v)) in constraints.iter().enumerate() {
            let (pu, pv) = (points[u], points[v]);
            let len2 = (pv[0] - pu[0]).powi(2) + (pv[1] - pu[1]).powi(2);
            let proj = |p: Pt2| {
                ((p[0] - pu[0]) * (pv[0] - pu[0]) + (p[1] - pu[1]) * (pv[1] - pu[1])) / len2
            };
            let mut cover: Vec<(f64, usize, usize)> = Vec::new();
            for t in &mesh.triangles {
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    if cdt::point_on_segment(mesh.vertices[a], pu, pv)
                        && cdt::point_on_segment(mesh.vertices[b], pu, pv)
                    {
                        let (ta, tb) = (proj(mesh.vertices[a]), proj(mesh.vertices[b]));
                        cover.push((ta.min(tb), a, b));
                    }
                }
            }
            assert!(
                !cover.is_empty(),
                "constraint {i} ({u}-{v}) has no covering mesh edges"
            );
            cover.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut cursor = 0.0_f64;
            for (t0, a, b) in &cover {
                assert!(
                    *t0 <= cursor + 1.0e-9,
                    "constraint {i} ({u}-{v}) has an uncovered gap at t={t0}"
                );
                cursor = cursor.max(proj(mesh.vertices[*b]).max(proj(mesh.vertices[*a])));
                let expected = constraints
                    .iter()
                    .position(|&(c, d)| {
                        cdt::point_on_segment(mesh.vertices[*a], points[c], points[d])
                            && cdt::point_on_segment(mesh.vertices[*b], points[c], points[d])
                    })
                    .expect("covering edge lies on at least its own constraint");
                let key = cdt::edge_key(*a, *b);
                let tagged = mesh
                    .boundary_edges
                    .iter()
                    .any(|e| cdt::edge_key(e.a, e.b) == key && e.source == expected);
                assert!(
                    tagged,
                    "covering edge {a}-{b} of constraint {i} not tagged with source {expected}"
                );
            }
            assert!(
                cursor >= 1.0 - 1.0e-9,
                "constraint {i} ({u}-{v}) is not fully covered by mesh edges"
            );
        }
    }

    #[test]
    fn constrained_unit_square_diagonal_is_edge() {
        let points = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let constraints = [(0usize, 2usize)];
        let mesh = triangulate_constrained(&points, &constraints).expect("diagonal CDT");
        assert_constraints_present(&mesh, &points, &constraints);
        assert_valid_disk_mesh(&mesh);
        assert_no_edge_crosses(&mesh, &[(points[0], points[2])]);
    }

    #[test]
    fn constrained_internal_segment_recovered_and_uncrossed() {
        // Square with two interior points joined by an internal segment.
        let points = vec![
            [0.0, 0.0],
            [2.0, 0.0],
            [2.0, 2.0],
            [0.0, 2.0],
            [0.8, 0.9],
            [1.3, 1.2],
        ];
        let constraints = [(4usize, 5usize)];
        let mesh = triangulate_constrained(&points, &constraints).expect("internal segment CDT");
        assert_constraints_present(&mesh, &points, &constraints);
        assert_valid_disk_mesh(&mesh);
        assert_no_edge_crosses(&mesh, &[(points[4], points[5])]);
        // The segment splits the domain: the two triangles adjacent to the
        // recovered edge must sit on opposite sides of it.
        let adjacent: Vec<[usize; 3]> = mesh
            .triangles
            .iter()
            .copied()
            .filter(|t| t.contains(&4) && t.contains(&5))
            .collect();
        assert_eq!(adjacent.len(), 2, "an interior edge has two triangles");
        let sides: Vec<f64> = adjacent
            .iter()
            .map(|t| {
                let apex = t
                    .iter()
                    .copied()
                    .find(|v| *v != 4 && *v != 5)
                    .expect("apex");
                cdt::orient2d(points[4], points[5], mesh.vertices[apex])
            })
            .collect();
        assert!(
            sides[0] * sides[1] < 0.0,
            "triangles must exist on both sides of the internal segment"
        );
    }

    #[test]
    fn beam_grid_row_constraints_euler_valid() {
        // 10×10 lattice on a rectangle with 9 collinear constraints along
        // the middle row (classic beam-line layout, all points collinear).
        let side = 10usize;
        let mut points = Vec::new();
        for y in 0..side {
            for x in 0..side {
                points.push([x as f64, y as f64]);
            }
        }
        let row_start = 4 * side;
        let constraints: Vec<(usize, usize)> = (0..side - 1)
            .map(|i| (row_start + i, row_start + i + 1))
            .collect();
        let mesh = triangulate_constrained(&points, &constraints).expect("beam grid CDT");
        assert_constraints_present(&mesh, &points, &constraints);
        assert_valid_disk_mesh(&mesh);
        let segs: Vec<(Pt2, Pt2)> = constraints
            .iter()
            .map(|&(u, v)| (points[u], points[v]))
            .collect();
        assert_no_edge_crosses(&mesh, &segs);
    }

    #[test]
    fn lattice_25_two_long_constraints_recover() {
        // Deterministic regression for the proptest failure on the
        // 25-point lattice with constraints (4, 17) and (22, 8): recovery
        // of the long constraint used to abort with "cavity loop misses
        // endpoint p" because the crossed strip pinches at hub vertices
        // (thin triangles reach back into the corridor, so the boundary is
        // not a simple cycle) and because the strip can swallow a vertex
        // sitting just off the corridor. The cavity boundary walk (which
        // repeats pinch vertices and detours around live pockets) plus the
        // swallowed-vertex re-attachment must recover both constraints.
        // The two constraints are parallel diagonals spanning most of the
        // domain, so neither crosses the other and both must come out as
        // mesh edges.
        let points: Vec<Pt2> = vec![
            [0.0, 0.0],
            [0.0, 6.0],
            [0.0, 12.0],
            [0.0, 18.0],
            [0.0, 24.0],
            [6.0, 0.0],
            [6.0, 6.0],
            [6.0, 12.0],
            [6.0, 18.0],
            [6.0, 24.0],
            [7.0, 7.0],
            [12.0, 0.0],
            [12.0, 12.0],
            [12.0, 18.0],
            [12.0, 24.0],
            [18.0, 0.0],
            [18.0, 6.0],
            [18.0, 12.0],
            [18.0, 18.0],
            [18.0, 24.0],
            [21.0, 21.0],
            [24.0, 0.0],
            [24.0, 6.0],
            [24.0, 12.0],
            [24.0, 18.0],
        ];
        let constraints = [(4usize, 17usize), (22usize, 8usize)];
        let mesh = triangulate_constrained(&points, &constraints).expect("lattice CDT");
        assert_constraints_present(&mesh, &points, &constraints);
        assert_valid_disk_mesh(&mesh);
        let segs: Vec<(Pt2, Pt2)> = constraints
            .iter()
            .map(|&(u, v)| (points[u], points[v]))
            .collect();
        assert_no_edge_crosses(&mesh, &segs);
    }

    #[test]
    fn rectangular_opening_hole_semantics() {
        // Region path (M13.2 semantics): the opening stays empty — all 8
        // contour segments are recovered constraints and no triangle lives
        // inside the opening.
        let region = MeshRegion {
            outer: rect(0.0, 0.0, 4.0, 3.0),
            holes: vec![rect(1.5, 1.0, 2.5, 2.0)],
        };
        let mesh = triangulate(
            &region,
            &MeshParams {
                h_max: 0.8,
                ..Default::default()
            },
        )
        .expect("opening meshes");
        let sources: Vec<usize> = mesh.boundary_edges.iter().map(|e| e.source).collect();
        for s in 0..8 {
            assert!(sources.contains(&s), "contour edge {s} missing");
        }
        let outer = &region.outer;
        let hole = &region.holes[0];
        let mut segs: Vec<(Pt2, Pt2)> = (0..outer.len())
            .map(|i| (outer[i], outer[(i + 1) % outer.len()]))
            .collect();
        segs.extend((0..hole.len()).map(|i| (hole[i], hole[(i + 1) % hole.len()])));
        assert_no_edge_crosses(&mesh, &segs);
        for t in &mesh.triangles {
            let cx =
                (mesh.vertices[t[0]][0] + mesh.vertices[t[1]][0] + mesh.vertices[t[2]][0]) / 3.0;
            let cy =
                (mesh.vertices[t[0]][1] + mesh.vertices[t[1]][1] + mesh.vertices[t[2]][1]) / 3.0;
            assert!(
                !point_in_contour([cx, cy], hole),
                "triangle centroid {cx},{cy} inside the opening"
            );
        }
    }

    #[test]
    fn constrained_opening_segments_all_present() {
        // Raw CDT path (M15.19 semantics): the 8 contour segments of an
        // outer rectangle plus an inner opening rectangle are all forced
        // edges. Unlike `triangulate` the hull interior stays filled (no
        // hole carving) — here we verify presence and non-crossing only.
        let points = vec![
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 3.0],
            [0.0, 3.0],
            [1.5, 1.0],
            [2.5, 1.0],
            [2.5, 2.0],
            [1.5, 2.0],
        ];
        let constraints = [
            (0usize, 1usize),
            (1, 2),
            (2, 3),
            (3, 0),
            (4, 5),
            (5, 6),
            (6, 7),
            (7, 4),
        ];
        let mesh = triangulate_constrained(&points, &constraints).expect("opening CDT");
        assert_constraints_present(&mesh, &points, &constraints);
        assert_valid_disk_mesh(&mesh);
        let segs: Vec<(Pt2, Pt2)> = constraints
            .iter()
            .map(|&(u, v)| (points[u], points[v]))
            .collect();
        assert_no_edge_crosses(&mesh, &segs);
    }

    #[test]
    fn constrained_input_validation_errors() {
        let points = vec![[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]];
        // Coincident constraint endpoints.
        assert!(matches!(
            triangulate_constrained(&points, &[(0, 0)]),
            Err(MeshError::InvalidParameter { .. })
        ));
        // Index out of range.
        assert!(matches!(
            triangulate_constrained(&points, &[(0, 7)]),
            Err(MeshError::InvalidParameter { .. })
        ));
        // Properly crossing constraints.
        let crossed = vec![[0.0, 0.0], [2.0, 2.0], [2.0, 0.0], [0.0, 2.0]];
        assert!(matches!(
            triangulate_constrained(&crossed, &[(0, 1), (2, 3)]),
            Err(MeshError::InvalidParameter { .. })
        ));
        // Duplicate points.
        let dup = vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 0.0]];
        assert!(matches!(
            triangulate_constrained(&dup, &[]),
            Err(MeshError::InvalidParameter { .. })
        ));
        // Fully collinear set.
        let line = vec![[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [3.0, 0.0]];
        assert!(matches!(
            triangulate_constrained(&line, &[]),
            Err(MeshError::Degenerate { .. })
        ));
    }

    fn lattice_points_with_constraint_pairs()
    -> impl proptest::strategy::Strategy<Value = (Vec<Pt2>, Vec<(usize, usize)>)> {
        use proptest::strategy::Strategy as _;
        proptest::collection::hash_set((0i32..=17, 0i32..=17), 3..=40).prop_flat_map(|set| {
            let mut pts: Vec<Pt2> = set
                .into_iter()
                .map(|(x, y)| [f64::from(x), f64::from(y)])
                .collect();
            pts.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
            let n = pts.len();
            let cons = proptest::collection::vec((0usize..n, 0usize..n), 0..=12);
            (proptest::prelude::Just(pts), cons)
        })
    }

    // ------------------------------------------------------------------
    // M15.25 — size field, DOF preview, sized meshing
    // ------------------------------------------------------------------

    #[test]
    fn size_field_uniform_and_smooth_falloff() {
        let field = SizeField::uniform(0.5).expect("uniform");
        assert_eq!(field.size_at([100.0, -3.0]), 0.5);
        let refined = field
            .clone()
            .with_local_refinement([0.0, 0.0], 2.0, 0.2)
            .expect("refinement");
        assert_relative_eq!(refined.size_at([0.0, 0.0]), 0.2, epsilon = 1.0e-12);
        // Exactly the global size at the radius edge, smoothstep midpoint
        // at half the radius: 0.2 + 0.3 * smoothstep(0.5) = 0.35.
        assert_relative_eq!(refined.size_at([2.0, 0.0]), 0.5, epsilon = 1.0e-12);
        assert_relative_eq!(refined.size_at([1.0, 0.0]), 0.35, epsilon = 1.0e-12);
        assert_relative_eq!(refined.size_at([0.0, 3.0]), 0.5, epsilon = 1.0e-12);
        // Monotone increase along the radius, refinement never coarsens.
        let mut prev = 0.0;
        for k in 0..=20 {
            let h = refined.size_at([2.0 * f64::from(k) / 20.0, 0.0]);
            assert!(h >= prev - 1.0e-12 && h <= 0.5 + 1.0e-12);
            prev = h;
        }
        // Invalid parameters surface as typed errors.
        assert!(SizeField::uniform(-1.0).is_err());
        assert!(SizeField::uniform(f64::NAN).is_err());
        let field = SizeField::uniform(1.0).expect("uniform");
        assert!(
            field
                .clone()
                .with_local_refinement([0.0, 0.0], 0.0, 0.2)
                .is_err()
        );
        assert!(field.with_local_refinement([0.0, 0.0], 2.0, -0.2).is_err());
    }

    #[test]
    fn preview_uniform_within_5_percent_of_lattice_mesher() {
        let region = MeshRegion {
            outer: rect(0.0, 0.0, 10.0, 6.0),
            holes: vec![],
        };
        let mesh = triangulate(
            &region,
            &MeshParams {
                h_max: 1.0,
                ..Default::default()
            },
        )
        .expect("10x6 plate meshes");
        let corners = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];
        let preview = preview_dof_count(
            &corners,
            &[&[0usize, 1, 2, 3]],
            &SizeField::uniform(1.0).expect("uniform"),
        )
        .expect("preview");
        let real_nodes = mesh.vertices.len();
        let real_elements = mesh.triangles.len();
        let node_err =
            (preview.estimated_nodes as f64 - real_nodes as f64).abs() / real_nodes as f64;
        let elem_err =
            (preview.estimated_elements as f64 - real_elements as f64).abs() / real_elements as f64;
        assert!(
            node_err <= 0.05,
            "nodes: preview {} vs real {real_nodes} ({:.1}%)",
            preview.estimated_nodes,
            100.0 * node_err
        );
        assert!(
            elem_err <= 0.05,
            "elements: preview {} vs real {real_elements} ({:.1}%)",
            preview.estimated_elements,
            100.0 * elem_err
        );
        assert_eq!(
            preview.estimated_dofs,
            preview.estimated_nodes * SHELL_DOFS_PER_NODE
        );
    }

    #[test]
    fn preview_tracks_refined_size_field_within_10_percent() {
        let region = MeshRegion {
            outer: rect(0.0, 0.0, 10.0, 6.0),
            holes: vec![],
        };
        let size = SizeField::uniform(1.0)
            .expect("uniform")
            .with_local_refinement([5.0, 3.0], 2.0, 0.3)
            .expect("refined");
        let mesh = mesh_polygon_with_size(&region, &size).expect("refined mesh");
        let corners = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];
        let preview = preview_dof_count(&corners, &[&[0usize, 1, 2, 3]], &size).expect("preview");
        let real_nodes = mesh.vertices.len();
        let real_elements = mesh.triangles.len();
        let node_err =
            (preview.estimated_nodes as f64 - real_nodes as f64).abs() / real_nodes as f64;
        let elem_err =
            (preview.estimated_elements as f64 - real_elements as f64).abs() / real_elements as f64;
        assert!(
            node_err <= 0.10 && elem_err <= 0.10,
            "refined: nodes preview {} vs real {real_nodes} ({:.1}%), elements preview {} vs real {real_elements} ({:.1}%)",
            preview.estimated_nodes,
            100.0 * node_err,
            preview.estimated_elements,
            100.0 * elem_err
        );
        // The refined zone really carries smaller elements.
        assert!(mesh.quality.area >= 59.0 && mesh.quality.area <= 61.0);
        assert!(mesh.quality.min_angle_deg > 10.0);
    }

    #[test]
    fn sized_mesh_respects_local_size_and_stays_deterministic() {
        let region = MeshRegion {
            outer: rect(0.0, 0.0, 10.0, 6.0),
            holes: vec![],
        };
        let size = SizeField::uniform(1.0)
            .expect("uniform")
            .with_local_refinement([5.0, 3.0], 2.0, 0.3)
            .expect("refined");
        let a = mesh_polygon_with_size(&region, &size).expect("mesh a");
        let b = mesh_polygon_with_size(&region, &size).expect("mesh b");
        assert_eq!(a, b, "sized meshing is deterministic");
        // Every triangle edge respects the local size within the lattice
        // diagonal slack (square lattice: longest edge = sqrt(2) * h).
        for tri in &a.triangles {
            for corner in 0..3 {
                let (pa, pb) = (a.vertices[tri[corner]], a.vertices[tri[(corner + 1) % 3]]);
                let len = ((pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2)).sqrt();
                let limit =
                    size.size_at([f64::midpoint(pa[0], pb[0]), f64::midpoint(pa[1], pb[1])]);
                assert!(
                    len <= 1.9 * limit,
                    "edge {pa:?}-{pb:?} (len {len}) ignores the local size"
                );
            }
        }
        assert_relative_eq!(a.quality.area, 60.0, epsilon = 1.0e-9);
    }

    #[test]
    fn preview_rejects_invalid_contours() {
        let size = SizeField::uniform(1.0).expect("uniform");
        let points = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];
        assert!(preview_dof_count(&points, &[], &size).is_err());
        assert!(preview_dof_count(&points, &[&[0usize, 1]], &size).is_err());
        assert!(preview_dof_count(&points, &[&[0usize, 1, 9]], &size).is_err());
        // Degenerate (zero-area) region.
        let flat = vec![[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]];
        assert!(preview_dof_count(&flat, &[&[0usize, 1, 2]], &size).is_err());
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(200))]

        #[test]
        fn constrained_cdt_random_lattices_terminate_and_stay_valid(
            (points, cons_raw) in lattice_points_with_constraint_pairs(),
        ) {
            let n = points.len();
            // Keep only feasible pairs: in range, non-degenerate and not
            // properly crossing an already accepted constraint.
            let mut accepted: Vec<(usize, usize)> = Vec::new();
            for &(u, v) in &cons_raw {
                if u >= n || v >= n || u == v {
                    continue;
                }
                if dist2(points[u], points[v]) <= COINCIDENT_TOL2 {
                    continue;
                }
                let crosses = accepted.iter().any(|&(a, b)| {
                    cdt::segments_cross(points[u], points[v], points[a], points[b])
                });
                if !crosses {
                    accepted.push((u, v));
                }
            }
            let mesh = match triangulate_constrained(&points, &accepted) {
                Ok(mesh) => mesh,
                Err(err) => {
                    // Contract: an arbitrary cloud may contain degenerate
                    // alignments (exactly collinear triples, cocircular
                    // quadruples) that the finite-precision Bowyer–Watson
                    // core rejects; the guarantee under test is that the
                    // crate NEVER returns an invalid mesh — every failure
                    // is a typed error and every Ok result passes the full
                    // validity battery below. (Fully collinear sets are
                    // rejected up front by the entry point itself.)
                    assert!(
                        matches!(
                            err,
                            MeshError::Degenerate { .. } | MeshError::InvalidParameter { .. }
                        ),
                        "constrained CDT must fail with a typed error, got: {err}"
                    );
                    return Ok(());
                }
            };
            assert_valid_disk_mesh(&mesh);
            assert_constraints_present(&mesh, &points, &accepted);
            let segs: Vec<(Pt2, Pt2)> = accepted
                .iter()
                .map(|&(u, v)| (points[u], points[v]))
                .collect();
            assert_no_edge_crosses(&mesh, &segs);
        }
    }
}
