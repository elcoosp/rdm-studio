//! Surface entities: slabs, shear walls and diaphragms (M15.17–M15.18).
//!
//! A [`Surface`] is a planar polygon (optionally with interior holes)
//! carrying a thickness, a material reference and meshing hints. Strict SI
//! units (`m`, `Pa`, `rad`) per ARCHITECTURE.md §19.4. Legacy `.rdm`
//! projects deserialize seamlessly: `surfaces`, `surface_loads` and
//! `line_supports` on [`crate::Structure`] are all `#[serde(default)]`.

use serde::{Deserialize, Serialize};

/// A planar structural surface (slab, wall or diaphragm) (M15.17).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Surface {
    /// Unique surface id.
    pub id: u32,
    /// Outer boundary polygon in global coordinates (m, ordered,
    /// self-intersection-free).
    pub polygon: Vec<[f64; 3]>,
    /// Interior hole polygons (m, each ordered, strictly inside `polygon`).
    #[serde(default)]
    pub holes: Vec<Vec<[f64; 3]>>,
    /// Plate thickness (m).
    pub thickness: f64,
    /// Key into [`crate::Structure::materials`].
    pub material_id: String,
    /// User reference direction for the local e1 axis (m/`None`); `None`
    /// lets the mesher pick the polygon's first edge.
    #[serde(default)]
    pub local_axis: Option<[f64; 3]>,
    /// Target mesh size (m); `None` = automatic from the polygon size.
    #[serde(default)]
    pub mesh_size: Option<f64>,
    /// Rigid in-plane diaphragm constraint (M15.24) applied to the surface
    /// nodes at one level.
    #[serde(default)]
    pub diaphragm: bool,
}

impl Surface {
    /// Creates a simple rectangular surface between two opposite corners.
    ///
    /// The polygon is ordered CCW when viewed from `+Z` for a horizontal
    /// slab (`z0 == z1`).
    pub fn rectangle(
        id: u32,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        z: f64,
        thickness: f64,
        material_id: &str,
    ) -> Self {
        Self {
            id,
            polygon: vec![[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]],
            holes: Vec::new(),
            thickness,
            material_id: material_id.to_owned(),
            local_axis: None,
            mesh_size: None,
            diaphragm: false,
        }
    }
}

/// Load applied over a surface or along one of its edges (M15.26).
///
/// `kind` selects the physical model; every variant is strict SI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurfaceLoad {
    /// Unique load id.
    pub id: u32,
    /// Target surface id.
    pub surface_id: u32,
    /// Elementary load case this load belongs to (index into
    /// [`crate::Structure::load_cases`]).
    #[serde(default)]
    pub load_case: String,
    /// Load kind and its parameters.
    pub kind: SurfaceLoadKind,
    /// Optional edge segment (`polygon` vertex indices of the surface) the
    /// load acts on; `None` = the whole surface area.
    #[serde(default)]
    pub edge: Option<[usize; 2]>,
}

/// Physical models of surface loading (M15.26).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum SurfaceLoadKind {
    /// Uniform pressure `p` (Pa) along the surface normal.
    UniformPressure {
        /// Pressure magnitude (Pa).
        p: f64,
    },
    /// Uniform load in the global `-Z` direction `q` (Pa), e.g. finishes.
    UniformGlobalZ {
        /// Load magnitude (Pa, positive downward).
        q: f64,
    },
    /// Self-weight of the surface: `rho * thickness * g` (Pa, downward).
    SelfWeight,
    /// Hydrostatic pressure `rho_w * g * (z_ref - z)` along the normal.
    Hydrostatic {
        /// Fluid density (`kg/m³`).
        rho: f64,
        /// Free-surface elevation `z_ref` (m).
        z_ref: f64,
    },
    /// Uniform temperature change `delta_t` (K) over the thickness.
    UniformTemperature {
        /// Temperature change (K, positive = heating).
        delta_t: f64,
    },
    /// Through-thickness thermal gradient `delta_t_grad` (K/m) — hot face at
    /// `+z_local`.
    ThermalGradient {
        /// Gradient (K/m).
        delta_t_grad: f64,
    },
    /// Line load along one edge of the surface (requires `load.edge`):
    /// `q` (N/m) per GLOBAL component `[qx, qy, qz]`, consistently
    /// integrated to the mesh nodes of the edge polyline (M15.29).
    EdgeLineLoad {
        /// Line-load intensity per unit edge length (N/m).
        q: [f64; 3],
    },
}

/// Per-DOF translational/rotational stiffness along a surface edge (M15.23).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LineSupport {
    /// Unique support id.
    pub id: u32,
    /// Target surface id.
    pub surface_id: u32,
    /// Edge segment: the two `polygon` vertex indices of the surface.
    pub edge: [usize; 2],
    /// Stiffness per metre of edge along the GLOBAL axes:
    /// `[kx, ky, kz, krx, kry, krz]` (N/m and N·m/rad per m).
    pub stiffness_per_m: [f64; 6],
}

/// Validation of one surface; returns pedagogical diagnostics.
///
/// Tolerances: planarity `1e-6 m` out-of-plane of the best-fit plane
/// relative to the polygon size, minimum area `1e-8 m²`, strictly positive
/// thickness, polygon winding length `>= 4` vertices.
///
/// # Errors
///
/// Returns the first violation as a [`SurfaceIssue`]; the all-issues variant
/// is [`validate_surface_all`].
pub fn validate_surface(surface: &Surface) -> Result<(), SurfaceIssue> {
    validate_surface_all(surface)
        .into_iter()
        .next()
        .map_or(Ok(()), Err)
}

/// Collects **all** violations of one surface (M15.18).
#[must_use]
pub fn validate_surface_all(surface: &Surface) -> Vec<SurfaceIssue> {
    let mut issues = Vec::new();
    if surface.polygon.len() < 3 {
        issues.push(SurfaceIssue::TooFewVertices {
            id: surface.id,
            vertices: surface.polygon.len(),
        });
        return issues;
    }
    // Best-fit plane through the vertex centroid (normal from Newell).
    let mut normal = [0.0_f64; 3];
    let n = surface.polygon.len();
    for i in 0..n {
        let a = surface.polygon[i];
        let b = surface.polygon[(i + 1) % n];
        normal[0] += (a[1] - b[1]) * (a[2] + b[2]);
        normal[1] += (a[2] - b[2]) * (a[0] + b[0]);
        normal[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let norm_len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    // Self-intersection is checked first: bow-tie polygons cancel their
    // signed area (Newell normal zero) yet are still invalid.
    if segment_self_intersection(surface) {
        issues.push(SurfaceIssue::SelfIntersection { id: surface.id });
    }
    if norm_len <= f64::EPSILON {
        issues.push(SurfaceIssue::DegeneratePolygon { id: surface.id });
        return issues;
    }
    // Planarity: the Newell normal is the exact plane normal only for planar
    // polygons; measure the out-of-plane scatter of the vertex normals.
    let mut centroid = [0.0_f64; 3];
    for p in &surface.polygon {
        centroid[0] += p[0];
        centroid[1] += p[1];
        centroid[2] += p[2];
    }
    for c in &mut centroid {
        *c /= n as f64;
    }
    let mut max_offset = 0.0_f64;
    let mut span = 0.0_f64;
    for p in &surface.polygon {
        let rel = [p[0] - centroid[0], p[1] - centroid[1], p[2] - centroid[2]];
        span = span
            .max(rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2])
            .sqrt();
        // Signed distance to the best-fit plane through the centroid.
        max_offset = max_offset
            .max((rel[0] * normal[0] + rel[1] * normal[1] + rel[2] * normal[2]) / norm_len);
    }
    // The Newell normal already averages the facet orientations; a vertex is
    // non-planar when its triangle w.r.t. two fixed vertices deviates. Use
    // the triangle-fan signed-area deviation instead (exact for polygons).
    let v0 = surface.polygon[0];
    let v1 = surface.polygon[1];
    let mut max_dev = 0.0_f64;
    for p in surface.polygon.iter().skip(2) {
        // Deviation of p from the plane through v0, v1 and the centroid.
        let e1 = [v1[0] - v0[0], v1[1] - v0[1], v1[2] - v0[2]];
        let e2 = [
            centroid[0] - v0[0],
            centroid[1] - v0[1],
            centroid[2] - v0[2],
        ];
        let e3 = [p[0] - v0[0], p[1] - v0[1], p[2] - v0[2]];
        let mut c12 = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let c_len = (c12[0] * c12[0] + c12[1] * c12[1] + c12[2] * c12[2]).sqrt();
        if c_len <= f64::EPSILON {
            continue;
        }
        for v in &mut c12 {
            *v /= c_len;
        }
        let dev = (e3[0] * c12[0] + e3[1] * c12[1] + e3[2] * c12[2]).abs();
        max_dev = max_dev.max(dev);
    }
    let planarity_tol = 1.0e-6 * span.max(1.0e-9);
    if max_dev > planarity_tol {
        issues.push(SurfaceIssue::NonPlanar {
            id: surface.id,
            deviation: max_dev,
            tolerance: planarity_tol,
        });
    }
    // Signed area of the outer polygon (Newell magnitude / 2).
    let area = norm_len / 2.0;
    if area <= 1.0e-8 {
        issues.push(SurfaceIssue::AreaTooSmall {
            id: surface.id,
            area,
        });
    }
    if !surface.thickness.is_finite() || surface.thickness <= 0.0 {
        issues.push(SurfaceIssue::NonPositiveThickness {
            id: surface.id,
            thickness: surface.thickness,
        });
    }
    // Holes: at least 3 vertices, strictly inside the outer polygon, and
    // inside each other (no overlap) — checked via point-in-polygon of the
    // hole centroids.
    for (k, hole) in surface.holes.iter().enumerate() {
        if hole.len() < 3 {
            issues.push(SurfaceIssue::HoleTooFewVertices {
                id: surface.id,
                hole: k,
                vertices: hole.len(),
            });
            continue;
        }
        let mut c = [0.0_f64; 3];
        for p in hole {
            c[0] += p[0];
            c[1] += p[1];
            c[2] += p[2];
        }
        for v in &mut c {
            *v /= hole.len() as f64;
        }
        if !point_in_polygon(c, &surface.polygon, normal) {
            issues.push(SurfaceIssue::HoleOutsideBoundary {
                id: surface.id,
                hole: k,
            });
        }
        for (m, other) in surface.holes.iter().enumerate() {
            if m != k && point_in_polygon(c, other, normal) {
                issues.push(SurfaceIssue::HoleOverlapsHole {
                    id: surface.id,
                    hole: k,
                    other: m,
                });
            }
        }
    }
    issues
}

/// One validation diagnostic (M15.18); `Debug`/`Display` for the UI.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SurfaceIssue {
    /// Fewer than 3 outer vertices.
    #[error("surface {id}: polygon has only {vertices} vertices")]
    TooFewVertices {
        /// Surface id.
        id: u32,
        /// Vertex count.
        vertices: usize,
    },
    /// Collinear / zero-area polygon.
    #[error("surface {id}: polygon is degenerate (zero area)")]
    DegeneratePolygon {
        /// Surface id.
        id: u32,
    },
    /// Vertices deviate from the best-fit plane beyond the tolerance.
    #[error(
        "surface {id}: polygon is not planar (deviation {deviation:.2e} m > tolerance {tolerance:.2e} m)"
    )]
    NonPlanar {
        /// Surface id.
        id: u32,
        /// Maximum out-of-plane deviation (m).
        deviation: f64,
        /// Applied tolerance (m).
        tolerance: f64,
    },
    /// Polygon area below the minimum.
    #[error("surface {id}: area {area:.2e} m² is below the minimum 1e-8 m²")]
    AreaTooSmall {
        /// Surface id.
        id: u32,
        /// Polygon area (m²).
        area: f64,
    },
    /// Non-positive or non-finite thickness.
    #[error("surface {id}: thickness {thickness} m must be positive and finite")]
    NonPositiveThickness {
        /// Surface id.
        id: u32,
        /// Offending thickness (m).
        thickness: f64,
    },
    /// Outer polygon intersects itself.
    #[error("surface {id}: polygon edges intersect (self-intersection)")]
    SelfIntersection {
        /// Surface id.
        id: u32,
    },
    /// A hole has fewer than 3 vertices.
    #[error("surface {id}: hole {hole} has only {vertices} vertices")]
    HoleTooFewVertices {
        /// Surface id.
        id: u32,
        /// Hole index.
        hole: usize,
        /// Vertex count.
        vertices: usize,
    },
    /// A hole lies (partly) outside the outer boundary.
    #[error("surface {id}: hole {hole} is not strictly inside the boundary polygon")]
    HoleOutsideBoundary {
        /// Surface id.
        id: u32,
        /// Hole index.
        hole: usize,
    },
    /// Two holes overlap.
    #[error("surface {id}: hole {hole} overlaps hole {other}")]
    HoleOverlapsHole {
        /// Surface id.
        id: u32,
        /// First hole index.
        hole: usize,
        /// Second hole index.
        other: usize,
    },
}

/// Point-in-polygon test projected onto the plane with the given normal.
#[allow(clippy::many_single_char_names)] // 2D-reduction axes (u, v) and the pixel walk (px, py, ax, ay)
fn point_in_polygon(point: [f64; 3], polygon: &[[f64; 3]], normal: [f64; 3]) -> bool {
    // Project onto the plane spanned by the two axes with the smallest
    // normal components (robust 2D reduction).
    let mut axes = [0usize, 1, 2];
    axes.sort_by(|&a, &b| normal[a].abs().total_cmp(&normal[b].abs()));
    let (u, v) = (axes[0], axes[1]);
    let n = polygon.len();
    let mut inside = false;
    let (px, py) = (point[u], point[v]);
    for i in 0..n {
        let a = polygon[i];
        let b = polygon[(i + 1) % n];
        let (ax, ay, bx, by) = (a[u], a[v], b[u], b[v]);
        let crosses = ((ay > py) != (by > py))
            && (px < (bx - ax) * (py - ay) / (by - ay + f64::EPSILON) + ax);
        if crosses {
            inside = !inside;
        }
    }
    inside
}

/// True when any two non-adjacent edges of the closed polygon intersect.
fn segment_self_intersection(surface: &Surface) -> bool {
    let polygon = &surface.polygon;
    let mut normal = [0.0_f64; 3];
    let n = polygon.len();
    for i in 0..n {
        let a = polygon[i];
        let b = polygon[(i + 1) % n];
        normal[0] += (a[1] - b[1]) * (a[2] + b[2]);
        normal[1] += (a[2] - b[2]) * (a[0] + b[0]);
        normal[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let mut axes = [0usize, 1, 2];
    axes.sort_by(|&a, &b| normal[a].abs().total_cmp(&normal[b].abs()));
    let (u, v) = (axes[0], axes[1]);
    for i in 0..n {
        let a1 = [polygon[i][u], polygon[i][v]];
        let b1 = [polygon[(i + 1) % n][u], polygon[(i + 1) % n][v]];
        for j in (i + 1)..n {
            if j == i || (j + 1) % n == i || (i + 1) % n == j {
                continue; // adjacent edges share a vertex
            }
            let a2 = [polygon[j][u], polygon[j][v]];
            let b2 = [polygon[(j + 1) % n][u], polygon[(j + 1) % n][v]];
            if segments_intersect_2d(a1, b1, a2, b2) {
                return true;
            }
        }
    }
    false
}

/// 2D segment intersection (inclusive of endpoints but not shared ones).
fn segments_intersect_2d(p1: [f64; 2], p2: [f64; 2], p3: [f64; 2], p4: [f64; 2]) -> bool {
    fn cross(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    }
    let d1 = cross(p3, p4, p1);
    let d2 = cross(p3, p4, p2);
    let d3 = cross(p1, p2, p3);
    let d4 = cross(p1, p2, p4);
    ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::assert_is_empty)] // the empty-diagnostics assertion IS the test

    use super::*;

    /// M15.18: 10 invalid surface fixtures, each producing exactly the
    /// documented diagnostic.
    #[test]
    fn ten_invalid_surface_fixtures() {
        let valid = Surface::rectangle(1, 0.0, 0.0, 4.0, 3.0, 0.0, 0.2, "C25/30");
        assert!(
            validate_surface_all(&valid).is_empty(),
            "the reference slab must be clean"
        );

        // 1. too few vertices
        let mut s = valid.clone();
        s.id = 10;
        s.polygon = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
        assert!(matches!(
            validate_surface(&s),
            Err(SurfaceIssue::TooFewVertices { vertices: 2, .. })
        ));

        // 2. degenerate (collinear) polygon
        let mut s = valid.clone();
        s.id = 11;
        s.polygon = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]];
        assert!(matches!(
            validate_surface(&s),
            Err(SurfaceIssue::DegeneratePolygon { .. })
        ));

        // 3. non-planar: one vertex lifted out of the slab plane
        let mut s = valid.clone();
        s.id = 12;
        s.polygon[3][2] = 0.5;
        assert!(matches!(
            validate_surface(&s),
            Err(SurfaceIssue::NonPlanar { deviation, .. }) if deviation > 0.2
        ));

        // 4. area below the minimum (hair-thin sliver)
        let mut s = valid.clone();
        s.id = 13;
        s.polygon = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0e-12, 0.0]];
        assert!(matches!(
            validate_surface(&s),
            Err(SurfaceIssue::AreaTooSmall { .. })
        ));

        // 5. zero thickness
        let mut s = valid.clone();
        s.id = 14;
        s.thickness = 0.0;
        assert!(matches!(
            validate_surface(&s),
            Err(SurfaceIssue::NonPositiveThickness { thickness: 0.0, .. })
        ));

        // 6. negative thickness
        let mut s = valid.clone();
        s.id = 15;
        s.thickness = -0.2;
        assert!(matches!(
            validate_surface(&s),
            Err(SurfaceIssue::NonPositiveThickness { .. })
        ));

        // 7. bow-tie self-intersection
        let mut s = valid.clone();
        s.id = 16;
        s.polygon = vec![
            [0.0, 0.0, 0.0],
            [2.0, 2.0, 0.0],
            [2.0, 0.0, 0.0],
            [0.0, 2.0, 0.0],
        ];
        assert!(matches!(
            validate_surface(&s),
            Err(SurfaceIssue::SelfIntersection { .. })
        ));

        // 8. hole outside the boundary
        let mut s = valid.clone();
        s.id = 17;
        s.holes = vec![vec![[5.0, 5.0, 0.0], [6.0, 5.0, 0.0], [6.0, 6.0, 0.0]]];
        assert!(matches!(
            validate_surface(&s),
            Err(SurfaceIssue::HoleOutsideBoundary { hole: 0, .. })
        ));

        // 9. hole with too few vertices
        let mut s = valid.clone();
        s.id = 18;
        s.holes = vec![vec![[1.0, 1.0, 0.0], [2.0, 1.0, 0.0]]];
        assert!(matches!(
            validate_surface(&s),
            Err(SurfaceIssue::HoleTooFewVertices { vertices: 2, .. })
        ));

        // 10. overlapping holes
        let mut s = valid.clone();
        s.id = 19;
        s.holes = vec![
            vec![[1.0, 1.0, 0.0], [2.0, 1.0, 0.0], [2.0, 2.0, 0.0]],
            vec![
                [1.5, 1.0, 0.0],
                [2.5, 1.0, 0.0],
                [2.5, 2.0, 0.0],
                [1.5, 2.0, 0.0],
            ],
        ];
        assert!(matches!(
            validate_surface(&s),
            Err(SurfaceIssue::HoleOverlapsHole {
                hole: 0,
                other: 1,
                ..
            })
        ));

        // Bonus: a genuinely valid slab with an interior hole is clean.
        let mut s = valid.clone();
        s.id = 20;
        s.holes = vec![vec![[1.0, 1.0, 0.0], [2.0, 1.0, 0.0], [2.0, 2.0, 0.0]]];
        assert!(validate_surface_all(&s).is_empty());
    }

    /// Legacy `.rdm` projects without surfaces deserialize seamlessly.
    #[test]
    fn legacy_project_defaults_surfaces() {
        let legacy = r#"
        {"nodes": [], "beams": [], "supports": [], "loads": [],
         "sections": {}, "materials": {}, "self_weight_enabled": true}
        "#;
        let structure: crate::Structure = serde_json::from_str(legacy).expect("legacy parses");
        assert!(structure.surfaces.is_empty());
        assert!(structure.surface_loads.is_empty());
        assert!(structure.line_supports.is_empty());
    }

    #[test]
    fn surface_roundtrips_through_json() {
        let mut s = Surface::rectangle(3, 0.0, 0.0, 6.0, 4.0, 3.5, 0.25, "C25/30");
        s.diaphragm = true;
        s.mesh_size = Some(0.5);
        let json = serde_json::to_string(&s).expect("serializes");
        let back: Surface = serde_json::from_str(&json).expect("deserializes");
        assert_eq!(back, s);
    }
}
