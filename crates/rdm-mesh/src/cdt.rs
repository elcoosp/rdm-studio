//! Constrained Delaunay triangulation core (M13.2).
//!
//! Deterministic Bowyer–Watson insertion over a super-triangle, followed by
//! segment recovery through cavity retriangulation (walk + ear clipping) and
//! a bounded Delaunay flip sweep that respects constrained edges. Zero
//! panics: every degenerate input surfaces as a typed [`MeshError`].

use std::collections::{BTreeMap, BTreeSet};

use crate::MeshError;

/// One triangle as three vertex indices (normalized counter-clockwise).
pub type Tri = [usize; 3];

/// Relative geometric tolerance for orientation/on-segment predicates.
const GEOM_TOL: f64 = 1.0e-9;

/// Maximum recursion depth of [`Triangulation::recover_segment`]. Each
/// level splits off one vertex lying on the segment, so the depth bound
/// also bounds the number of collinear vertices a segment may pass
/// through; deeper segments surface as a typed error instead of recursing
/// forever.
const MAX_RECOVER_DEPTH: usize = 64;

#[inline]
fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let x = a + b;
    let bv = x - a;
    (x, (a - (x - bv)) + (b - bv))
}
#[inline]
fn two_prod(a: f64, b: f64) -> (f64, f64) {
    let x = a * b;
    (x, a.mul_add(b, -x))
}
fn exact_det2(m00: f64, m01: f64, m10: f64, m11: f64) -> f64 {
    let (p1, e1) = two_prod(m00, m11);
    let (p2, e2) = two_prod(m01, m10);
    let (sum, e3) = two_sum(p1, -p2);
    sum + (e1 - e2 + e3)
}

/// Exact-filtered 2D orientation predicate (`> 0` when `c` is left of `ab`).
pub fn orient2d(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    let (acx, acy, bcx, bcy) = (a[0] - c[0], a[1] - c[1], b[0] - c[0], b[1] - c[1]);
    let det = acx * bcy - acy * bcx;
    let err = (acx.abs() * bcy.abs() + acy.abs() * bcx.abs()) * 3.330_669_073_875_471_6e-16;
    if det.abs() > err { det } else { exact_det2(acx, acy, bcx, bcy) }
}

/// Squared distance between two points.
fn dist2(a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    dx * dx + dy * dy
}

/// Circumcircle test: `true` when `p` lies strictly inside the circle
/// through `a, b, c` (relative epsilon treats near-cocircular ties as out).
pub(crate) fn in_circumcircle(a: [f64; 2], b: [f64; 2], c: [f64; 2], p: [f64; 2]) -> bool {
    let (ax, ay, bx, by, cx, cy) = (a[0] - p[0], a[1] - p[1], b[0] - p[0], b[1] - p[1], c[0] - p[0], c[1] - p[1]);
    let (ab, bc, ca) = (exact_det2(ax, ay, bx, by), exact_det2(bx, by, cx, cy), exact_det2(cx, cy, ax, ay));
    let (alift, blift, clift) = (ax.mul_add(ax, ay * ay), bx.mul_add(bx, by * by), cx.mul_add(cx, cy * cy));
    let det = alift * bc + blift * ca + clift * ab;
    let perm = (ax.abs() * by.abs() + ay.abs() * bx.abs()) * clift
        + (bx.abs() * cy.abs() + by.abs() * cx.abs()) * alift
        + (cx.abs() * ay.abs() + cy.abs() * ax.abs()) * blift;
    let eps = perm * 1.0e-14;
    if orient2d(a, b, c) > 0.0 { det > eps } else { det < -eps }
}

/// True when the point sits on segment `ab` within a relative tolerance.
pub(crate) fn point_on_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> bool {
    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
    let len2 = abx * abx + aby * aby;
    if len2 <= f64::EPSILON {
        return false;
    }
    let t = ((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / len2;
    if !(-GEOM_TOL..=1.0 + GEOM_TOL).contains(&t) {
        return false;
    }
    let px = a[0] + t * abx;
    let py = a[1] + t * aby;
    dist2(p, [px, py]) <= GEOM_TOL * GEOM_TOL * len2
}

/// Proper crossing test of the OPEN segment `pq` against segment `ab`:
/// interiors overlap, or `pq` passes strictly through `a` or `b`.
pub(crate) fn segments_cross(p: [f64; 2], q: [f64; 2], a: [f64; 2], b: [f64; 2]) -> bool {
    if dist2(p, q) <= f64::EPSILON {
        return false;
    }
    let ends_eps = GEOM_TOL * GEOM_TOL * dist2(p, q);
    let a_touches = point_on_segment(a, p, q) && dist2(a, p) > ends_eps && dist2(a, q) > ends_eps;
    let b_touches = point_on_segment(b, p, q) && dist2(b, p) > ends_eps && dist2(b, q) > ends_eps;
    if a_touches || b_touches {
        return true;
    }
    let d1 = orient2d(p, q, a);
    let d2 = orient2d(p, q, b);
    if !((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) {
        return false;
    }
    let d3 = orient2d(a, b, p);
    let d4 = orient2d(a, b, q);
    (d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0)
}

/// Open key of an undirected edge.
pub fn edge_key(a: usize, b: usize) -> (usize, usize) {
    if a <= b { (a, b) } else { (b, a) }
}

/// Strict-inside triangle test with a relative epsilon.
pub(crate) fn point_in_triangle(p: [f64; 2], a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> bool {
    let d1 = orient2d(a, b, p);
    let d2 = orient2d(b, c, p);
    let d3 = orient2d(c, a, p);
    let scale = (a[0].abs() + a[1].abs() + b[0].abs() + b[1].abs() + c[0].abs() + c[1].abs())
        .powi(2)
        * 1.0e-14;
    d1 > scale && d2 > scale && d3 > scale
}

/// A live triangulation of the working point set (super-triangle included).
pub(crate) struct Triangulation {
    pub points: Vec<[f64; 2]>,
    pub tris: Vec<Tri>,
    /// Constrained edges that retriangulation must never delete.
    pub constrained: BTreeSet<(usize, usize)>,
    /// Index of the first of the three super-triangle vertices appended to
    /// `points` (they occupy exactly `super_start..super_start + 3`).
    pub super_start: usize,
}

impl Triangulation {
    /// Builds the super-triangle sized well beyond the working bounds.
    pub(crate) fn new(points: Vec<[f64; 2]>) -> Option<Self> {
        if points.len() < 3 {
            return None;
        }
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for p in &points {
            for d in 0..2 {
                min[d] = min[d].min(p[d]);
                max[d] = max[d].max(p[d]);
            }
        }
        if (max[0] - min[0]).max(max[1] - min[1]) <= f64::EPSILON {
            return None;
        }
        let cx = f64::midpoint(min[0], max[0]);
        let cy = f64::midpoint(min[1], max[1]);
        let d = (max[0] - min[0]).max(max[1] - min[1]) * 40.0 + 10.0;
        let mut points = points;
        let s0 = points.len();
        points.push([cx - d, cy - d]);
        let s1 = points.len();
        points.push([cx + d, cy - d]);
        let s2 = points.len();
        points.push([cx, cy + d]);
        let tris = vec![normalize([s0, s1, s2], &points)];
        Some(Self {
            points,
            tris,
            constrained: BTreeSet::new(),
            super_start: s0,
        })
    }

    /// Indices of triangles whose circumcircle contains `p` (brute force —
    /// meshes stay in the low thousands of triangles by design).
    fn bad_triangles(&self, p: usize) -> Vec<usize> {
        let pt = self.points[p];
        self.tris
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                in_circumcircle(self.points[t[0]], self.points[t[1]], self.points[t[2]], pt)
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Cavity boundary of the bad set: undirected edges owned by exactly
    /// one bad triangle, plus the vertex adjacency used to order the loop.
    fn cavity_boundary(&self, bad: &[usize]) -> CavityBoundary {
        let mut owners: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for &t in bad {
            for k in 0..3 {
                let a = self.tris[t][k];
                let b = self.tris[t][(k + 1) % 3];
                *owners.entry(edge_key(a, b)).or_insert(0) += 1;
            }
        }
        let mut out = CavityBoundary::default();
        for &t in bad {
            for k in 0..3 {
                let a = self.tris[t][k];
                let b = self.tris[t][(k + 1) % 3];
                let key = edge_key(a, b);
                if owners.get(&key).copied() != Some(1) {
                    continue;
                }
                out.owners.insert(key, t);
            }
        }
        for ((a, b), n) in &owners {
            if *n == 1 {
                out.edges.push((*a, *b));
                out.adjacency.entry(*a).or_default().push(*b);
                out.adjacency.entry(*b).or_default().push(*a);
            }
        }
        out
    }

    /// Removes the given triangles from the live list.
    fn remove_triangles(&mut self, bad: &[usize]) {
        let bad_set: BTreeSet<usize> = bad.iter().copied().collect();
        let old = std::mem::take(&mut self.tris);
        self.tris = old
            .into_iter()
            .enumerate()
            .filter(|(i, _)| !bad_set.contains(i))
            .map(|(_, t)| t)
            .collect();
    }

    /// Bowyer–Watson point insertion (callers needing constraint safety
    /// check [`Self::cavity_breaks_constraints`] first).
    ///
    /// # Errors
    ///
    /// Returns [`MeshError::Degenerate`] when no circumcircle contains the
    /// point (i.e. it lies outside the triangulated hull).
    pub fn insert_point(&mut self, p: usize) -> Result<(), MeshError> {
        let bad = self.bad_triangles(p);
        if bad.is_empty() {
            return Err(MeshError::Degenerate {
                message: format!("point {p} lies outside the triangulated hull"),
            });
        }
        self.insert_via_cavity(p)
    }

    /// Bowyer–Watson cavity re-triangulation around `p` (the caller checked
    /// that some circumcircle contains it) plus re-attachment of any real
    /// vertex the cavity swallowed.
    ///
    /// # Errors
    ///
    /// Returns [`MeshError::Degenerate`] when a swallowed vertex cannot be
    /// re-attached (degenerate geometry).
    fn insert_via_cavity(&mut self, p: usize) -> Result<(), MeshError> {
        let bad = self.bad_triangles(p);
        let boundary = self.cavity_boundary(&bad);
        // Vertices owned by the killed triangles, captured before removal:
        // with a super-triangle-seeded hull the early fan triangles have
        // enormous circumcircles, so a later point's cavity can contain
        // previously inserted vertices strictly inside — off the cavity
        // boundary ring. Without re-attachment those points would vanish
        // from the mesh (and a fully swallowed initial hull would leave
        // zero triangles after the super removal).
        let killed_vertices: BTreeSet<usize> = bad.iter().flat_map(|&t| self.tris[t]).collect();
        let boundary_vertices: BTreeSet<usize> =
            boundary.edges.iter().flat_map(|&(a, b)| [a, b]).collect();
        self.remove_triangles(&bad);
        for (a, b) in &boundary.edges {
            if *a == p || *b == p {
                continue;
            }
            // A point lying on a cavity boundary edge (collinear lattice
            // points on a hull edge are the common case) would fan a
            // zero-area triangle over that edge; skipping it is exact — the
            // uncovered wedge has zero width — and the neighbouring fan
            // triangles still carry the edges (p, a) and (p, b).
            let fan_area = orient2d(self.points[p], self.points[*a], self.points[*b]).abs();
            let edge_len2 = dist2(self.points[*a], self.points[*b]);
            if fan_area <= GEOM_TOL * GEOM_TOL * edge_len2.max(1.0) {
                continue;
            }
            self.tris.push(normalize([p, *a, *b], &self.points));
        }
        let mut swallowed: Vec<usize> = Vec::new();
        for &w in &killed_vertices {
            if w == p || boundary_vertices.contains(&w) || self.is_super(w) {
                continue;
            }
            self.reattach_cavity_vertex(w)?;
            swallowed.push(w);
        }
        // The re-attachment splits leave the mesh non-Delaunay; restore
        // legality so the NEXT insertion sees a Delaunay mesh and its
        // cavity is guaranteed star-shaped (the fan re-triangulation of a
        // non-star-shaped cavity would overlap or punch holes).
        // v2.3.1: the legalization is INCREMENTAL — seeded from the edges
        // the insertion actually touched (cavity boundary, fan spokes and
        // the re-attach split triangles) — instead of a full global flip
        // sweep whose O(T²)-per-pass edge scan made dense meshes quadratic
        // (~48 s for a 2 000-point plate). Same Guibas–Stolfi guarantee:
        // starting Delaunay, the mesh is Delaunay again once the queue
        // drains, at O(affected region) cost per insertion.
        let mut seeds: Vec<(usize, usize)> = boundary
            .edges
            .iter()
            .flat_map(|&(a, b)| [(a, b), (p, a), (p, b)])
            .collect();
        for &w in &swallowed {
            seeds.extend(
                self.tris
                    .iter()
                    .filter(|t| t.contains(&w))
                    .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]),
            );
        }
        self.legalize_from_edges(seeds, 4096);
        Ok(())
    }

    /// True when `v` is one of the three super-triangle vertices.
    fn is_super(&self, v: usize) -> bool {
        (self.super_start..self.super_start + 3).contains(&v)
    }

    /// Re-attaches a vertex swallowed by an insertion cavity: splits the
    /// live triangle strictly containing it into three, or the live
    /// triangle whose edge it lies on into two. Splitting only adds
    /// triangles, so no existing edge (constrained ones included) is
    /// destroyed; the caller's flip sweep restores Delaunay legality.
    ///
    /// # Errors
    ///
    /// Returns [`MeshError::Degenerate`] when the vertex lies in no live
    /// triangle (degenerate geometry).
    fn reattach_cavity_vertex(&mut self, vertex: usize) -> Result<(), MeshError> {
        let vertex_pt = self.points[vertex];
        let inside = self.tris.iter().position(|tri| {
            point_in_triangle(
                vertex_pt,
                self.points[tri[0]],
                self.points[tri[1]],
                self.points[tri[2]],
            )
        });
        if let Some(idx) = inside {
            let corners = self.tris[idx];
            let (first, second, third) = (corners[0], corners[1], corners[2]);
            self.tris[idx] = normalize([first, second, vertex], &self.points);
            self.tris
                .push(normalize([second, third, vertex], &self.points));
            self.tris
                .push(normalize([third, first, vertex], &self.points));
            return Ok(());
        }
        let mut on_edge: Option<(usize, usize)> = None;
        for (idx, tri) in self.tris.iter().enumerate() {
            for corner in 0..3 {
                let (from, to) = (tri[corner], tri[(corner + 1) % 3]);
                if from == vertex || to == vertex {
                    continue;
                }
                if point_on_segment(vertex_pt, self.points[from], self.points[to]) {
                    on_edge = Some((idx, corner));
                    break;
                }
            }
            if on_edge.is_some() {
                break;
            }
        }
        if let Some((idx, corner)) = on_edge {
            let tri = self.tris[idx];
            let (from, to) = (tri[corner], tri[(corner + 1) % 3]);
            let key = edge_key(from, to);
            // Split EVERY triangle owning the edge (one on the domain
            // boundary, two inside the mesh): the vertex sits ON the edge,
            // so both sides must be subdivided — splitting only one side
            // leaves the neighbour owning an edge that improperly passes
            // through the vertex, the seed of pinched non-manifold cavities
            // later on.
            let owners: Vec<usize> = self
                .tris
                .iter()
                .enumerate()
                .filter(|(_, tri)| {
                    (0..3).any(|slot| edge_key(tri[slot], tri[(slot + 1) % 3]) == key)
                })
                .map(|(idx, _)| idx)
                .collect();
            let mut replacement: Vec<Tri> = Vec::new();
            for &owner in &owners {
                let corners = self.tris[owner];
                for slot in 0..3 {
                    let (from, to, third) = (
                        corners[slot],
                        corners[(slot + 1) % 3],
                        corners[(slot + 2) % 3],
                    );
                    if edge_key(from, to) == key {
                        replacement.push(normalize([from, vertex, third], &self.points));
                        replacement.push(normalize([vertex, to, third], &self.points));
                        break;
                    }
                }
            }
            for (slot, &owner) in owners.iter().enumerate() {
                self.tris[owner] = replacement[slot * 2];
                self.tris.push(replacement[slot * 2 + 1]);
            }
            return Ok(());
        }
        Err(MeshError::Degenerate {
            message: format!("swallowed vertex {vertex} lies in no live triangle"),
        })
    }

    /// True when inserting `p` would delete a constrained edge (the cavity
    /// owns both of its triangles).
    pub fn cavity_breaks_constraints(&self, p: usize) -> bool {
        let bad = self.bad_triangles(p);
        let mut owners: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for &t in &bad {
            for k in 0..3 {
                let a = self.tris[t][k];
                let b = self.tris[t][(k + 1) % 3];
                *owners.entry(edge_key(a, b)).or_insert(0) += 1;
            }
        }
        self.constrained
            .iter()
            .any(|e| owners.get(e).copied().unwrap_or(0) == 2)
    }

    /// Whether the undirected edge exists in the current triangulation.
    pub fn has_edge(&self, a: usize, b: usize) -> bool {
        let key = edge_key(a, b);
        self.tris.iter().any(|t| {
            edge_key(t[0], t[1]) == key
                || edge_key(t[1], t[2]) == key
                || edge_key(t[2], t[0]) == key
        })
    }

    /// True when the open segment `(c, d)` properly crosses any constrained
    /// edge. Used by the flip sweep to guarantee that recovering a diagonal
    /// can never slice through a constraint.
    fn diagonal_crosses_constraints(&self, c: usize, d: usize) -> bool {
        if self.constrained.is_empty() {
            return false;
        }
        let (pc, pd) = (self.points[c], self.points[d]);
        if dist2(pc, pd) <= f64::EPSILON {
            return false;
        }
        self.constrained
            .iter()
            .any(|&(u, v)| segments_cross(pc, pd, self.points[u], self.points[v]))
    }

    /// Recovers the segment `(p, q)` as a triangulation edge, splitting it
    /// at any vertex that lies on it. Deterministic and recursion-bounded.
    ///
    /// # Errors
    ///
    /// Returns [`MeshError::Degenerate`] when the segment cannot be walked
    /// or when it passes through more vertices than the recovery depth
    /// budget allows.
    pub fn recover_segment(&mut self, p: usize, q: usize, depth: usize) -> Result<(), MeshError> {
        if p == q {
            return Ok(());
        }
        if depth > MAX_RECOVER_DEPTH {
            return Err(MeshError::Degenerate {
                message: format!(
                    "segment {p}-{q} passes through too many vertices ({depth} splits)"
                ),
            });
        }
        if self.has_edge(p, q) {
            self.constrained.insert(edge_key(p, q));
            return Ok(());
        }
        // Split at any mesh vertex strictly inside the open segment first:
        // collinear walks are the classic failure mode of cavity recovery.
        let (pp, qq) = (self.points[p], self.points[q]);
        let ends_eps = GEOM_TOL * GEOM_TOL * dist2(pp, qq);
        let split = (0..self.points.len()).find(|&i| {
            i != p
                && i != q
                && point_on_segment(self.points[i], pp, qq)
                && dist2(self.points[i], pp) > ends_eps
                && dist2(self.points[i], qq) > ends_eps
        });
        if let Some(v) = split {
            self.recover_segment(p, v, depth + 1)?;
            self.recover_segment(v, q, depth + 1)?;
            // The full segment is recovered as a chain: mark it so callers
            // can test presence and the flip sweep keeps protecting it.
            self.constrained.insert(edge_key(p, q));
            return Ok(());
        }
        let mut killed = self.walk_cavity(p, q);
        if killed.is_empty() {
            return Err(MeshError::Degenerate {
                message: format!("segment {p}-{q} crosses no triangle"),
            });
        }
        // Trace the cavity boundary as closed walks through the killed
        // strip. The walk follows the strip triangle-by-triangle, so it
        // stays exact even when the strip touches itself at a mesh vertex
        // (thin hub triangles reach back into the corridor): the walk then
        // repeats that vertex and detours around the live pocket, and the
        // ear clipper splits the weakly-simple loop at `p` and `q` without
        // covering the pocket.
        let loop_vertices = self.cavity_walk(p, q, &mut killed)?;
        // The strip can swallow a mesh vertex whole: a vertex just off the
        // segment can lose its entire fan to the corridor and then sit
        // strictly inside the cavity polygon, off the boundary walk. Such
        // vertices are re-inserted after the retriangulation (orphaning
        // them would leave them disconnected from the mesh), guarded by
        // the constraint-safety check so no constrained edge is deleted.
        let swallowed: BTreeSet<usize> = killed
            .iter()
            .flat_map(|t| self.tris[*t])
            .filter(|v| !loop_vertices.contains(v))
            .collect();
        let killed_list: Vec<usize> = killed.iter().copied().collect();
        self.remove_triangles(&killed_list);
        self.retriangulate_cavity(&loop_vertices, p, q)?;
        // Mark the recovered segment first so the re-attachments below
        // work on the final constraint set.
        self.constrained.insert(edge_key(p, q));
        for v in swallowed {
            self.reattach_swallowed_vertex(v);
        }
        Ok(())
    }

    /// Re-attaches a swallowed vertex by splitting the triangle (or the
    /// edge) that now contains its position. Splitting only ever adds
    /// edges, so it can never destroy the recovered segment or any other
    /// constrained edge; the trailing flip sweep restores Delaunay
    /// quality. Vertices that land nowhere (cannot happen for a vertex
    /// swallowed by the cavity, kept for safety) are left untouched.
    fn reattach_swallowed_vertex(&mut self, vertex: usize) {
        let point = self.points[vertex];
        // Strict containment: split the host triangle into three.
        let hosts = self.triangles_containing(point);
        if hosts.len() == 1 {
            let host_tri = self.tris[hosts[0]];
            self.remove_triangles(&[hosts[0]]);
            for corner in 0..3 {
                let from = host_tri[corner];
                let to = host_tri[(corner + 1) % 3];
                self.tris.push(normalize([from, to, vertex], &self.points));
            }
            return;
        }
        // On-edge (degenerate): split every triangle whose boundary
        // carries the point into two around it.
        let hosts: Vec<usize> = self
            .tris
            .iter()
            .enumerate()
            .filter(|(_, tri)| {
                (0..3).any(|corner| {
                    point_on_segment(
                        point,
                        self.points[tri[corner]],
                        self.points[tri[(corner + 1) % 3]],
                    )
                })
            })
            .map(|(idx, _)| idx)
            .collect();
        if hosts.is_empty() {
            return;
        }
        let mut replacements: Vec<Tri> = Vec::new();
        for &host in &hosts {
            let host_tri = self.tris[host];
            let mut split_at: Option<[usize; 2]> = None;
            for corner in 0..3 {
                let edge_a = host_tri[corner];
                let edge_b = host_tri[(corner + 1) % 3];
                if point_on_segment(point, self.points[edge_a], self.points[edge_b]) {
                    split_at = Some([edge_a, edge_b]);
                    break;
                }
            }
            let Some([edge_a, edge_b]) = split_at else {
                continue;
            };
            let apex = *host_tri
                .iter()
                .find(|x| **x != edge_a && **x != edge_b)
                .unwrap_or(&edge_a);
            if apex == edge_a || apex == edge_b {
                continue;
            }
            replacements.push(normalize([edge_a, vertex, apex], &self.points));
            replacements.push(normalize([vertex, edge_b, apex], &self.points));
        }
        self.remove_triangles(&hosts);
        self.tris.extend(replacements);
        let seeds: Vec<(usize, usize)> = self
            .tris
            .iter()
            .filter(|t| t.contains(&vertex))
            .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
            .collect();
        self.legalize_from_edges(seeds, 4096);
    }

    /// Strip of triangles the open segment `(p, q)` passes through.
    ///
    /// Seeded two ways (deduped by the killed set): triangles incident to
    /// `p` or `q` that the segment enters wedge-first, and triangles
    /// located by epsilon-offset containment samples along the segment —
    /// the wedge scan alone can miss the triangle actually incident to an
    /// endpoint when the segment direction grazes a wedge boundary, so the
    /// containment samples guarantee at least one true strip seed.
    fn walk_cavity(&self, start: usize, end: usize) -> BTreeSet<usize> {
        let mut killed: BTreeSet<usize> = BTreeSet::new();
        // Seed: triangles incident to p or q that the segment enters.
        let mut stack: Vec<usize> = Vec::new();
        for (idx, tri) in self.tris.iter().enumerate() {
            if (tri.contains(&start) || tri.contains(&end))
                && self.segment_enters_wedge(start, end, tri)
            {
                stack.push(idx);
            }
        }
        // Seed: epsilon-offset containment samples along the segment.
        stack.extend(self.segment_sample_seeds(start, end));
        while let Some(tri_idx) = stack.pop() {
            if !killed.insert(tri_idx) {
                continue;
            }
            for corner in 0..3 {
                let edge_a = self.tris[tri_idx][corner];
                let edge_b = self.tris[tri_idx][(corner + 1) % 3];
                if self.crosses_shared_edge(start, end, edge_a, edge_b) {
                    for neighbor in self.edge_triangles(edge_a, edge_b) {
                        if neighbor != tri_idx && !killed.contains(&neighbor) {
                            stack.push(neighbor);
                        }
                    }
                }
            }
        }
        killed
    }

    /// Wedge test for a triangle sharing `p` or `q`: the segment direction
    /// points strictly into the triangle's angle at the shared vertex.
    fn segment_enters_wedge(&self, first: usize, second: usize, tri: &Tri) -> bool {
        let shared = if tri.contains(&first) && tri.contains(&second) {
            return false;
        } else if tri.contains(&first) {
            first
        } else {
            second
        };
        let apex = if shared == first { first } else { second };
        let other_end = if shared == first { second } else { first };
        let (sp, ep) = (self.points[apex], self.points[other_end]);
        let dir = [ep[0] - sp[0], ep[1] - sp[1]];
        let mut others: Vec<usize> = tri.iter().copied().filter(|v| *v != apex).collect();
        if others.len() != 2 {
            return false;
        }
        let first_other = others.pop().unwrap_or_default();
        let second_other = others.pop().unwrap_or_default();
        let d1 = orient2d(
            self.points[apex],
            self.points[first_other],
            [sp[0] + dir[0], sp[1] + dir[1]],
        );
        let d2 = orient2d(
            self.points[apex],
            self.points[second_other],
            [sp[0] + dir[0], sp[1] + dir[1]],
        );
        let e1 = orient2d(
            self.points[apex],
            self.points[first_other],
            self.points[second_other],
        );
        if e1 > 0.0 {
            // Interior sector runs counter-clockwise from `o1` to `o2`:
            // the direction must sit left of `o1` and right of `o2`.
            d1 > 0.0 && d2 < 0.0
        } else {
            // Clockwise sector: mirrored signs.
            d1 < 0.0 && d2 > 0.0
        }
    }

    /// Locates the strip triangles through containment sampling along the
    /// open segment `(p, q)`.
    ///
    /// Sample points sit on the segment (`t = 1e-6, 0.25, 0.5, 0.75,
    /// 1 − 1e-6`) plus a small perpendicular epsilon offset on both sides
    /// (scaled by the segment length, so the offset stays inside the local
    /// triangle strip while remaining far above orientation noise). Each
    /// triangle containing a sample is accepted only when the open segment
    /// genuinely reaches it — it properly crosses one of the triangle's
    /// edges or strictly contains an on-line sample — which keeps the seed
    /// set on the segment's triangle strip (adjacent off-strip triangles
    /// that a thin offset merely grazed are rejected, and the flood fill
    /// then keeps the cavity edge-connected around the endpoints).
    fn segment_sample_seeds(&self, p: usize, q: usize) -> Vec<usize> {
        let (pp, qq) = (self.points[p], self.points[q]);
        let len2 = dist2(pp, qq);
        if len2 <= f64::EPSILON {
            return Vec::new();
        }
        let len = len2.sqrt();
        let dir = [(qq[0] - pp[0]) / len, (qq[1] - pp[1]) / len];
        let normal = [-dir[1], dir[0]];
        let delta = 1.0e-6 * len;
        let ts = [1.0e-6, 0.25, 0.5, 0.75, 1.0 - 1.0e-6];
        let mut found: BTreeSet<usize> = BTreeSet::new();
        for &frac in &ts {
            let base = [
                pp[0] + frac * (qq[0] - pp[0]),
                pp[1] + frac * (qq[1] - pp[1]),
            ];
            for &side in &[0.0_f64, 1.0, -1.0] {
                let sample = [
                    base[0] + side * delta * normal[0],
                    base[1] + side * delta * normal[1],
                ];
                for tri in self.triangles_containing(sample) {
                    if self.segment_reaches(p, q, tri) {
                        found.insert(tri);
                    }
                }
            }
        }
        found.into_iter().collect()
    }

    /// Indices of triangles strictly containing `pt` (relative epsilon,
    /// boundary points excluded — on-edge samples are covered by the
    /// perpendicular offsets landing inside the flanking triangles).
    fn triangles_containing(&self, pt: [f64; 2]) -> Vec<usize> {
        self.tris
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                point_in_triangle(pt, self.points[t[0]], self.points[t[1]], self.points[t[2]])
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// True when the open segment `(src, dst)` genuinely passes through
    /// triangle `tri_idx`: it properly crosses one of the triangle's edges,
    /// or one of the on-line sample points sits strictly inside the
    /// triangle (the initial/final stretch case, where the segment only
    /// touches the two endpoint-incident edges, which never properly cross).
    fn segment_reaches(&self, src: usize, dst: usize, tri_idx: usize) -> bool {
        let tri = self.tris[tri_idx];
        let (src_pt, dst_pt) = (self.points[src], self.points[dst]);
        for corner in 0..3 {
            let edge_a = tri[corner];
            let edge_b = tri[(corner + 1) % 3];
            if edge_a == src || edge_a == dst || edge_b == src || edge_b == dst {
                continue;
            }
            if segments_cross(src_pt, dst_pt, self.points[edge_a], self.points[edge_b]) {
                return true;
            }
        }
        for &frac in &[1.0e-6, 0.25, 0.5, 0.75, 1.0 - 1.0e-6] {
            let sample = [
                src_pt[0] + frac * (dst_pt[0] - src_pt[0]),
                src_pt[1] + frac * (dst_pt[1] - src_pt[1]),
            ];
            if point_in_triangle(
                sample,
                self.points[tri[0]],
                self.points[tri[1]],
                self.points[tri[2]],
            ) {
                return true;
            }
        }
        false
    }

    /// Does the open segment properly cross the edge `(a, b)`?
    fn crosses_shared_edge(&self, p: usize, q: usize, a: usize, b: usize) -> bool {
        segments_cross(
            self.points[p],
            self.points[q],
            self.points[a],
            self.points[b],
        )
    }

    /// Triangles incident to an undirected edge.
    fn edge_triangles(&self, a: usize, b: usize) -> Vec<usize> {
        let key = edge_key(a, b);
        self.tris
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                edge_key(t[0], t[1]) == key
                    || edge_key(t[1], t[2]) == key
                    || edge_key(t[2], t[0]) == key
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Traces the cavity boundary as closed vertex walks through the
    /// killed strip and, when the strip fully encloses live pockets
    /// (separate boundary components), absorbs those pockets, until a
    /// single closed walk through both endpoints remains.
    ///
    /// The walk follows killed triangles from boundary edge to boundary
    /// edge. At a pinch vertex — where the strip touches itself and the
    /// boundary degree exceeds two — it stays within the angular run it
    /// arrived through, so the traced loop repeats the pinch vertex and
    /// detours around the live pocket instead of jumping across it; the
    /// resulting weakly-simple loop encloses exactly the killed region,
    /// pockets excluded, which is precisely what the ear-clip retriangu-
    /// lation must cover.
    ///
    /// # Errors
    ///
    /// Returns [`MeshError::Degenerate`] when the boundary cannot be
    /// traced or a pocket cannot be absorbed.
    fn cavity_walk(
        &self,
        p: usize,
        q: usize,
        killed: &mut BTreeSet<usize>,
    ) -> Result<Vec<usize>, MeshError> {
        for _ in 0..=self.tris.len() {
            let killed_list: Vec<usize> = killed.iter().copied().collect();
            let boundary = self.cavity_boundary(&killed_list);
            let walks = self.boundary_walks(&boundary, killed)?;
            if let [loop_vertices] = walks.as_slice() {
                return Ok(loop_vertices.clone());
            }
            // Several boundary components: the walk holding an endpoint is
            // the cavity; every other one encloses a live pocket that the
            // retriangulation must not cover — absorb its interior.
            let mut absorbed = false;
            for walk in &walks {
                if walk.contains(&p) || walk.contains(&q) {
                    continue;
                }
                if self.fill_enclosed_pocket(walk, p, q, killed) {
                    absorbed = true;
                }
            }
            if !absorbed {
                return Err(MeshError::Degenerate {
                    message: format!(
                        "cavity boundary for {p}-{q} splits into components that cannot be filled"
                    ),
                });
            }
        }
        Err(MeshError::Degenerate {
            message: "cavity boundary walk did not converge".to_owned(),
        })
    }

    /// Walks every boundary component of the cavity as a closed vertex
    /// sequence (pinch vertices may repeat). Deterministic: components and
    /// starting edges follow the sorted boundary-edge order.
    ///
    /// # Errors
    ///
    /// Returns [`MeshError::Degenerate`] when a walk stalls before closing.
    fn boundary_walks(
        &self,
        boundary: &CavityBoundary,
        killed: &BTreeSet<usize>,
    ) -> Result<Vec<Vec<usize>>, MeshError> {
        let mut used: BTreeSet<(usize, usize)> = BTreeSet::new();
        let mut walks = Vec::new();
        for (&(a, b), &start_tri) in &boundary.owners {
            if used.contains(&(a, b)) {
                continue;
            }
            used.insert((a, b));
            let start_edge = (a, b);
            let mut walk = vec![a, b];
            let (mut prev, mut cur, mut tri) = (a, b, start_tri);
            for _ in 0..=boundary.owners.len() {
                // From the current killed triangle, follow the boundary
                // around `cur`: cross interior edges of the killed fan
                // until the fan run's next boundary edge appears. The walk
                // closes on the start EDGE (not the start vertex) so a
                // pinch at the starting vertex is traversed twice, once
                // per boundary component passing through it.
                let mut crossed = edge_key(prev, cur);
                let mut guard = 0usize;
                let next = loop {
                    guard += 1;
                    if guard > self.tris.len() + 4 {
                        break None;
                    }
                    let t = self.tris[tri];
                    let other = (0..3)
                        .map(|k| edge_key(t[k], t[(k + 1) % 3]))
                        .find(|&e| e != crossed && (e.0 == cur || e.1 == cur));
                    let Some(other) = other else {
                        break None;
                    };
                    if other == start_edge {
                        break Some((other, start_tri));
                    }
                    if let Some(&next_tri) = boundary.owners.get(&other) {
                        if used.contains(&other) {
                            break None;
                        }
                        break Some((other, next_tri));
                    }
                    // Interior edge of the killed fan: hop to the killed
                    // triangle across it and keep circling `cur`.
                    crossed = other;
                    let hop = self
                        .edge_triangles(other.0, other.1)
                        .into_iter()
                        .find(|n| *n != tri && killed.contains(n));
                    match hop {
                        Some(n) => tri = n,
                        None => break None,
                    }
                };
                let Some((edge, next_tri)) = next else {
                    return Err(MeshError::Degenerate {
                        message: "cavity boundary walk stalled".to_owned(),
                    });
                };
                used.insert(edge);
                let w = if edge.0 == cur { edge.1 } else { edge.0 };
                if edge == start_edge {
                    break;
                }
                walk.push(w);
                prev = cur;
                cur = w;
                tri = next_tri;
            }
            walks.push(walk);
        }
        Ok(walks)
    }

    /// Absorbs the live triangles enclosed by a boundary component that
    /// holds neither endpoint: every unkilled triangle whose centroid lies
    /// inside the component polygon, except triangles flanking constrained
    /// edges or touching the endpoints.
    fn fill_enclosed_pocket(
        &self,
        walk: &[usize],
        first: usize,
        second: usize,
        killed: &mut BTreeSet<usize>,
    ) -> bool {
        let poly: Vec<[f64; 2]> = walk.iter().map(|v| self.points[*v]).collect();
        let mut absorbed = false;
        for (tri_idx, tri) in self.tris.iter().enumerate() {
            if killed.contains(&tri_idx) || tri.contains(&first) || tri.contains(&second) {
                continue;
            }
            if self.triangle_has_constrained_edge(tri_idx) {
                continue;
            }
            let centroid = [
                (self.points[tri[0]][0] + self.points[tri[1]][0] + self.points[tri[2]][0]) / 3.0,
                (self.points[tri[0]][1] + self.points[tri[1]][1] + self.points[tri[2]][1]) / 3.0,
            ];
            if point_in_polygon(centroid, &poly) {
                killed.insert(tri_idx);
                absorbed = true;
            }
        }
        absorbed
    }

    /// True when triangle `t` has one of its edges in the constrained set.
    fn triangle_has_constrained_edge(&self, t: usize) -> bool {
        (0..3).any(|k| {
            let (a, b) = (self.tris[t][k], self.tris[t][(k + 1) % 3]);
            self.constrained.contains(&edge_key(a, b))
        })
    }

    /// Retriangulates the cavity loop with `pq` as an internal edge: the
    /// two side polygons are ear-clipped (robust for any simple polygon).
    fn retriangulate_cavity(
        &mut self,
        loop_vertices: &[usize],
        p: usize,
        q: usize,
    ) -> Result<(), MeshError> {
        let Some(p_pos) = loop_vertices.iter().position(|v| *v == p) else {
            return Err(MeshError::Degenerate {
                message: "cavity loop misses endpoint p".to_owned(),
            });
        };
        let Some(q_pos) = loop_vertices.iter().position(|v| *v == q) else {
            return Err(MeshError::Degenerate {
                message: "cavity loop misses endpoint q".to_owned(),
            });
        };
        let take = |from: usize, to: usize| -> Vec<usize> {
            if from <= to {
                loop_vertices[from..=to].to_vec()
            } else {
                loop_vertices[from..]
                    .iter()
                    .chain(loop_vertices[..=to].iter())
                    .copied()
                    .collect()
            }
        };
        self.triangulate_chain(&take(p_pos, q_pos))?;
        self.triangulate_chain(&take(q_pos, p_pos))?;
        Ok(())
    }

    /// Ear-clips a simple polygon given as a closed vertex chain.
    fn triangulate_chain(&mut self, chain: &[usize]) -> Result<(), MeshError> {
        if chain.len() < 3 {
            return Ok(()); // degenerate side (p and q adjacent on the loop)
        }
        let mut poly: Vec<usize> = chain.to_vec();
        let area: f64 = poly
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let b = self.points[poly[(i + 1) % poly.len()]];
                let a = self.points[*v];
                a[0] * b[1] - b[0] * a[1]
            })
            .sum();
        if area < 0.0 {
            poly.reverse();
        }
        let mut guard = 0usize;
        while poly.len() > 3 {
            guard += 1;
            if guard > poly.len() * poly.len() + 16 {
                return Err(MeshError::Degenerate {
                    message: "ear clipping failed to converge".to_owned(),
                });
            }
            let mut clipped = false;
            for i in 0..poly.len() {
                let a = poly[(i + poly.len() - 1) % poly.len()];
                let b = poly[i];
                let c = poly[(i + 1) % poly.len()];
                // A pinch can leave the two copies of a vertex adjacent
                // once the material between them is clipped away; such a
                // zero-width sliver is dropped without emitting a triangle.
                if b == a || b == c {
                    poly.remove(i);
                    clipped = true;
                    break;
                }
                if orient2d(self.points[a], self.points[b], self.points[c]) <= 1.0e-15 {
                    continue;
                }
                let reflex_free = poly.iter().all(|v| {
                    let blocks = *v != a
                        && *v != b
                        && *v != c
                        && (point_in_triangle(
                            self.points[*v],
                            self.points[a],
                            self.points[b],
                            self.points[c],
                        ) || point_on_segment(self.points[*v], self.points[a], self.points[b])
                            || point_on_segment(self.points[*v], self.points[b], self.points[c])
                            || point_on_segment(self.points[*v], self.points[c], self.points[a]));
                    !blocks
                });
                if !reflex_free {
                    continue;
                }
                self.tris.push(normalize([a, b, c], &self.points));
                poly.remove(i);
                clipped = true;
                break;
            }
            if !clipped {
                return Err(MeshError::Degenerate {
                    message: "cavity side polygon is not simple".to_owned(),
                });
            }
        }
        // The clipped ears plus the remainder tile the original region, so
        // a degenerate remainder (a pinch collapsing to a repeated vertex)
        // contributes zero area and must not be emitted.
        let (x, y, z) = (poly[0], poly[1], poly[2]);
        if x != y
            && y != z
            && z != x
            && orient2d(self.points[x], self.points[y], self.points[z]) != 0.0
        {
            self.tris.push(normalize([x, y, z], &self.points));
        }
        Ok(())
    }

    /// Bounded deterministic Delaunay flip sweep. Constraint-safe by
    /// construction: a constrained edge is never selected as the flip
    /// diagonal (so it can never disappear), and a candidate flip whose
    /// new diagonal would properly cross a constrained edge is refused.
    pub fn delaunay_flip_sweep(&mut self, max_passes: usize) {
        for _ in 0..max_passes {
            let mut flipped = false;
            let keys: Vec<(usize, usize)> = self
                .tris
                .iter()
                .flat_map(|t| {
                    [
                        edge_key(t[0], t[1]),
                        edge_key(t[1], t[2]),
                        edge_key(t[2], t[0]),
                    ]
                })
                .collect();
            for (a, b) in keys {
                if self.constrained.contains(&(a, b)) {
                    continue;
                }
                let owners = self.edge_triangles(a, b);
                if owners.len() != 2 {
                    continue;
                }
                let t1 = self.tris[owners[0]];
                let t2 = self.tris[owners[1]];
                let (Some(c), Some(d)) = (opposite(t1, a, b), opposite(t2, a, b)) else {
                    continue;
                };
                if c == d {
                    continue;
                }
                // Strictly convex quad (all four successive turns positive).
                let pts = [a, c, b, d];
                let convex = (0..4).all(|i| {
                    orient2d(
                        self.points[pts[i]],
                        self.points[pts[(i + 1) % 4]],
                        self.points[pts[(i + 2) % 4]],
                    ) > 0.0
                });
                if !convex {
                    continue;
                }
                if in_circumcircle(
                    self.points[a],
                    self.points[b],
                    self.points[c],
                    self.points[d],
                ) {
                    // The new diagonal `cd` replaces `ab`: refuse any flip
                    // whose new diagonal would properly cross a constrained
                    // edge (the disappearing diagonal `ab` is already
                    // rejected above through the `constrained` check).
                    if self.diagonal_crosses_constraints(c, d) {
                        continue;
                    }
                    self.tris[owners[0]] = normalize([a, c, d], &self.points);
                    self.tris[owners[1]] = normalize([b, c, d], &self.points);
                    flipped = true;
                }
            }
            if !flipped {
                break;
            }
        }
    }

    /// Incremental Delaunay legalization seeded by suspect edges (the
    /// classic legalize queue). Every popped edge runs the exact convex
    /// quad, circumcircle and constrained-crossing test of the global
    /// sweep; a flip re-enqueues the quad's four outer edges so legality
    /// propagates outward ONLY through actually-illegal edges. Starting
    /// from a Delaunay mesh, legalizing the edges touched by one insertion
    /// restores the full Delaunay property (Guibas–Stolfi incremental
    /// construction) at O(affected region) cost.
    fn legalize_from_edges(
        &mut self,
        seeds: impl IntoIterator<Item = (usize, usize)>,
        max_flips: usize,
    ) {
        let mut queue: Vec<(usize, usize)> =
            seeds.into_iter().map(|(a, b)| edge_key(a, b)).collect();
        let mut flips = 0usize;
        while let Some((a, b)) = queue.pop() {
            if flips >= max_flips {
                break;
            }
            if self.constrained.contains(&(a, b)) {
                continue;
            }
            let owners = self.edge_triangles(a, b);
            if owners.len() != 2 {
                continue;
            }
            let t1 = self.tris[owners[0]];
            let t2 = self.tris[owners[1]];
            let (Some(c), Some(d)) = (opposite(t1, a, b), opposite(t2, a, b)) else {
                continue;
            };
            if c == d {
                continue;
            }
            // Strictly convex quad (all four successive turns positive).
            let pts = [a, c, b, d];
            let convex = (0..4).all(|i| {
                orient2d(
                    self.points[pts[i]],
                    self.points[pts[(i + 1) % 4]],
                    self.points[pts[(i + 2) % 4]],
                ) > 0.0
            });
            if !convex {
                continue;
            }
            if in_circumcircle(
                self.points[a],
                self.points[b],
                self.points[c],
                self.points[d],
            ) {
                if self.diagonal_crosses_constraints(c, d) {
                    continue;
                }
                self.tris[owners[0]] = normalize([a, c, d], &self.points);
                self.tris[owners[1]] = normalize([b, c, d], &self.points);
                flips += 1;
                for edge in [(a, c), (c, b), (b, d), (d, a)] {
                    queue.push(edge_key(edge.0, edge.1));
                }
            }
        }
    }

    /// Drops every triangle touching a super-vertex.
    pub fn remove_super_triangles(&mut self, super_start: usize) -> Result<(), MeshError> {
        let old = std::mem::take(&mut self.tris);
        self.tris = old
            .into_iter()
            .filter(|t| !t.iter().any(|v| *v >= super_start))
            .collect();
        if self.real_mesh_is_complete(super_start) {
            return Ok(());
        }
        // Super-hub degeneracy: the huge super-triangle circumcircles can
        // route the Delaunay connectivity THROUGH the super vertices, so
        // real points (worst case every real face of a nearly collinear
        // hull) vanish once the supers are dropped. Rebuild the real-only
        // mesh from the convex hull fan and reinsert the interior points.
        self.rebuild_real_mesh(super_start)
    }

    /// True when every real point is a mesh vertex and every convex hull
    /// edge of the real set is a mesh edge.
    fn real_mesh_is_complete(&self, super_start: usize) -> bool {
        if self.tris.is_empty() {
            return false;
        }
        let mut seen = vec![false; super_start];
        for t in &self.tris {
            for &v in t {
                if v < super_start {
                    seen[v] = true;
                }
            }
        }
        if seen.iter().any(|missing| !missing) {
            return false;
        }
        let hull = self.convex_hull(super_start);
        let n = hull.len();
        (0..n).all(|i| {
            let (a, b) = (hull[i], hull[(i + 1) % n]);
            self.has_edge(a, b)
        })
    }

    /// Andrew monotone chain over the real points, collinear points on the
    /// hull boundary dropped (they are reinserted as interior vertices).
    fn convex_hull(&self, super_start: usize) -> Vec<usize> {
        let mut order: Vec<usize> = (0..super_start).collect();
        order.sort_by(|&a, &b| {
            self.points[a][0]
                .total_cmp(&self.points[b][0])
                .then_with(|| self.points[a][1].total_cmp(&self.points[b][1]))
        });
        let cross =
            |a: usize, b: usize, c: usize| orient2d(self.points[a], self.points[b], self.points[c]);
        let mut lower: Vec<usize> = Vec::new();
        for &p in &order {
            while lower.len() >= 2
                && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0
            {
                lower.pop();
            }
            lower.push(p);
        }
        let mut upper: Vec<usize> = Vec::new();
        for &p in order.iter().rev() {
            while upper.len() >= 2
                && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0
            {
                upper.pop();
            }
            upper.push(p);
        }
        lower.pop();
        upper.pop();
        lower.extend(upper);
        lower
    }

    /// Rebuilds a real-only triangulation: convex-hull fan plus interior
    /// point insertion (Delaunay legality is restored by the caller's flip
    /// sweep).
    ///
    /// # Errors
    ///
    /// Returns [`MeshError::Degenerate`] when the real set is collinear or
    /// an interior point cannot be placed.
    fn rebuild_real_mesh(&mut self, super_start: usize) -> Result<(), MeshError> {
        let hull = self.convex_hull(super_start);
        if hull.len() < 3 {
            return Err(MeshError::Degenerate {
                message: "all points are collinear".to_owned(),
            });
        }
        self.tris.clear();
        for i in 1..hull.len() - 1 {
            self.tris
                .push(normalize([hull[0], hull[i], hull[i + 1]], &self.points));
        }
        // The raw fan is not Delaunay: restore legality BEFORE any interior
        // insertion, because a Bowyer–Watson cavity is only guaranteed
        // star-shaped in a Delaunay mesh (Guibas–Stolfi incremental
        // construction).
        self.delaunay_flip_sweep(40);
        let hull_set: BTreeSet<usize> = hull.iter().copied().collect();
        for p in 0..super_start {
            if hull_set.contains(&p) {
                continue;
            }
            self.insert_interior_point(p)?;
        }
        Ok(())
    }

    /// Places an interior point: Bowyer–Watson cavity when some circumcircle
    /// contains it, otherwise a direct triangle/edge split (the point sits
    /// strictly inside the rebuilt hull, so one of the two always applies).
    ///
    /// # Errors
    ///
    /// Returns [`MeshError::Degenerate`] when the point cannot be placed.
    fn insert_interior_point(&mut self, p: usize) -> Result<(), MeshError> {
        if self.bad_triangles(p).is_empty() {
            return self.reattach_cavity_vertex(p);
        }
        self.insert_via_cavity(p)
    }
}

/// Rewinds a triangle to counter-clockwise orientation.
fn normalize(t: Tri, points: &[[f64; 2]]) -> Tri {
    if orient2d(points[t[0]], points[t[1]], points[t[2]]) < 0.0 {
        [t[0], t[2], t[1]]
    } else {
        t
    }
}

fn opposite(t: Tri, a: usize, b: usize) -> Option<usize> {
    let key = edge_key(a, b);
    for k in 0..3 {
        let e = edge_key(t[k], t[(k + 1) % 3]);
        if e == key {
            return Some(t[(k + 2) % 3]);
        }
    }
    None
}

/// Even-odd point-in-polygon test for a simple closed cycle of vertices.
fn point_in_polygon(pt: [f64; 2], poly: &[[f64; 2]]) -> bool {
    let n = poly.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a[1] > pt[1]) != (b[1] > pt[1]) {
            let cross_t = (pt[1] - a[1]) / (b[1] - a[1]);
            if pt[0] < a[0] + cross_t * (b[0] - a[0]) {
                inside = !inside;
            }
        }
    }
    inside
}

/// Cavity boundary handed back by [`Triangulation::cavity_boundary`].
#[derive(Default)]
struct CavityBoundary {
    edges: Vec<(usize, usize)>,
    adjacency: BTreeMap<usize, Vec<usize>>,
    /// Boundary edge -> its single killed triangle (the walk tracker).
    owners: BTreeMap<(usize, usize), usize>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Edges of the live triangulation as a set of undirected keys.
    fn edge_set(tri: &Triangulation) -> BTreeSet<(usize, usize)> {
        tri.tris
            .iter()
            .flat_map(|t| {
                [
                    edge_key(t[0], t[1]),
                    edge_key(t[1], t[2]),
                    edge_key(t[2], t[0]),
                ]
            })
            .collect()
    }

    /// Euler check for a simply connected triangulated disk (super-triangle
    /// vertices excluded): V − E + F_mesh = 1.
    fn assert_euler_disk(tri: &Triangulation, vertex_count: usize) {
        for t in &tri.tris {
            let area2 = orient2d(tri.points[t[0]], tri.points[t[1]], tri.points[t[2]]);
            assert!(
                area2 > 1.0e-12,
                "degenerate triangle {t:?} (2*area = {area2})"
            );
        }
        let e = edge_set(tri).len();
        assert_eq!(
            vertex_count as i64 - e as i64 + tri.tris.len() as i64,
            1,
            "V-E+F must equal 1 for a triangulated disk"
        );
    }

    fn integer_grid(side: usize) -> (Vec<[f64; 2]>, Triangulation) {
        let mut points = Vec::new();
        for y in 0..side {
            for x in 0..side {
                points.push([x as f64, y as f64]);
            }
        }
        let n = points.len();
        let mut tri = Triangulation::new(points.clone()).expect("grid triangulates");
        for p in 0..n {
            tri.insert_point(p).expect("grid point inserts");
        }
        tri.remove_super_triangles(n).expect("super removal");
        (points, tri)
    }

    #[test]
    fn grid_cdt_has_valid_topology() {
        for side in [3usize, 4, 7, 10] {
            let (points, tri) = integer_grid(side);
            assert_euler_disk(&tri, points.len());
        }
    }

    #[test]
    fn collinear_row_constraints_survive_flip_sweep() {
        let side = 10usize;
        let (points, mut tri) = integer_grid(side);
        // Every consecutive pair of the second grid row becomes a
        // constraint: 9 collinear segments through exact integer lattice
        // points (worst case for cavity walks).
        let row: Vec<usize> = (0..side).map(|x| side + x).collect();
        for w in row.windows(2) {
            tri.recover_segment(w[0], w[1], 0)
                .expect("row segment recovers");
        }
        tri.delaunay_flip_sweep(40);
        for w in row.windows(2) {
            assert!(
                tri.has_edge(w[0], w[1]) && tri.constrained.contains(&edge_key(w[0], w[1])),
                "constraint {:?} lost",
                (w[0], w[1])
            );
        }
        assert_euler_disk(&tri, points.len());
    }

    #[test]
    fn long_constraint_through_many_vertices_recovers() {
        let side = 10usize;
        let (_, mut tri) = integer_grid(side);
        // One long segment spanning the whole second row: six-to-eight
        // interior lattice vertices force recursive splits (depth < budget)
        // and the segment must end up recovered as a collinear chain.
        let (left, right) = (side, 2 * side - 1);
        tri.recover_segment(left, right, 0)
            .expect("long row segment recovers");
        for i in 0..side - 1 {
            let (u, v) = (side + i, side + i + 1);
            assert!(
                tri.has_edge(u, v) && tri.constrained.contains(&edge_key(u, v)),
                "sub-segment {u}-{v} of the long constraint must be recovered"
            );
        }
        tri.delaunay_flip_sweep(40);
        for i in 0..side - 1 {
            assert!(tri.has_edge(side + i, side + i + 1));
        }
        assert_euler_disk(&tri, 10 * 10);
    }

    #[test]
    fn flip_sweep_never_removes_or_crosses_constraints() {
        // Unit square with the (0-2) diagonal forced against the naturally
        // preferred (1-3) diagonal: recovery must flip the free diagonal
        // away and keep (0-2) through every subsequent sweep.
        let points = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let mut tri = Triangulation::new(points).expect("square triangulates");
        for p in 0..4 {
            let _ = tri.insert_point(p);
        }
        tri.remove_super_triangles(4).expect("super removal");
        tri.recover_segment(0, 2, 0).expect("diagonal recovers");
        tri.delaunay_flip_sweep(40);
        assert!(tri.has_edge(0, 2), "constrained diagonal must survive");
        assert!(tri.constrained.contains(&edge_key(0, 2)));
        assert_euler_disk(&tri, 4);
    }
}
