//! Small CAD geometry helpers shared by the M21 editing modules:
//! axis-aligned boxes, plan/elevation projections, segment math and
//! rigid transforms (Rodrigues rotation, mirror).

/// Axis-aligned 3D bounding box (m).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    /// Minimum corner.
    pub min: [f64; 3],
    /// Maximum corner.
    pub max: [f64; 3],
}

impl Aabb {
    /// Empty box (inverted extremes).
    #[must_use]
    pub fn empty() -> Self {
        Self {
            min: [f64::INFINITY; 3],
            max: [f64::NEG_INFINITY; 3],
        }
    }

    /// Grows the box to include `p`.
    pub fn include(&mut self, p: [f64; 3]) {
        for i in 0..3 {
            self.min[i] = self.min[i].min(p[i]);
            self.max[i] = self.max[i].max(p[i]);
        }
    }

    /// Box of a point set.
    #[must_use]
    pub fn of_points(points: &[[f64; 3]]) -> Self {
        let mut box_ = Self::empty();
        for p in points {
            box_.include(*p);
        }
        box_
    }

    /// True when the box is degenerate (no points yet).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.min[0] > self.max[0]
    }

    /// True when `p` lies inside (inclusive, tolerance `tol`).
    #[must_use]
    pub fn contains(&self, p: [f64; 3], tol: f64) -> bool {
        (0..3).all(|i| p[i] >= self.min[i] - tol && p[i] <= self.max[i] + tol)
    }

    /// True when the box intersects `other` (inclusive, tolerance `tol`).
    #[must_use]
    pub fn intersects(&self, other: &Aabb, tol: f64) -> bool {
        (0..3).all(|i| self.min[i] <= other.max[i] + tol && self.max[i] >= other.min[i] - tol)
    }

    /// Centroid of the box.
    #[must_use]
    pub fn center(&self) -> [f64; 3] {
        [
            self.min[0].midpoint(self.max[0]),
            self.min[1].midpoint(self.max[1]),
            self.min[2].midpoint(self.max[2]),
        ]
    }
}

/// Orthographic view planes for 2D views and window selection (M21.10 /
/// M21.12): plan looks down `-Z`, elevation `X` looks along `-X`
/// (projecting onto the YZ plane), elevation `Y` along `-Y` (XZ plane).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewPlane {
    /// Plan view onto the XY plane.
    PlanXY,
    /// Elevation onto the YZ plane (looking along X).
    ElevYZ,
    /// Elevation onto the XZ plane (looking along Y).
    ElevXZ,
}

impl ViewPlane {
    /// Projects a 3D point onto the 2D view coordinates.
    #[must_use]
    pub fn project(self, p: [f64; 3]) -> [f64; 2] {
        match self {
            Self::PlanXY => [p[0], p[1]],
            Self::ElevYZ => [p[1], p[2]],
            Self::ElevXZ => [p[0], p[2]],
        }
    }

    /// Index of the coordinate the view looks along (depth axis).
    #[must_use]
    pub fn depth_axis(self) -> usize {
        match self {
            Self::PlanXY => 2,
            Self::ElevYZ => 0,
            Self::ElevXZ => 1,
        }
    }
}

/// Squared 3D distance.
#[must_use]
pub fn dist2(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
}

/// Unit direction `a → b` (`None` for coincident points).
#[must_use]
pub fn unit_dir(a: [f64; 3], b: [f64; 3]) -> Option<[f64; 3]> {
    let len = dist2(a, b).sqrt();
    if len < 1e-12 {
        return None;
    }
    Some([
        (b[0] - a[0]) / len,
        (b[1] - a[1]) / len,
        (b[2] - a[2]) / len,
    ])
}

/// Parameter `t` of the projection of `p` on segment `a-b`, clamped to
/// `[0, 1]`, plus the squared distance to the foot.
#[must_use]
pub fn project_on_segment(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> (f64, f64) {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let len2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
    if len2 < 1e-18 {
        return (0.0, dist2(p, a));
    }
    let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let t_raw = (ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / len2;
    let t = t_raw.clamp(0.0, 1.0);
    let foot = [a[0] + t * ab[0], a[1] + t * ab[1], a[2] + t * ab[2]];
    (t, dist2(p, foot))
}

/// Line-line closest parameters: returns `(t1, t2)` for
/// `p = a1 + t1·d1`, `q = a2 + t2·d2` (`None` for near-parallel lines).
#[must_use]
pub fn line_line_params(
    a1: [f64; 3],
    d1: [f64; 3],
    a2: [f64; 3],
    d2: [f64; 3],
) -> Option<(f64, f64)> {
    let w0 = [a1[0] - a2[0], a1[1] - a2[1], a1[2] - a2[2]];
    let d1_dot_d1 = dot(d1, d1);
    let d1_dot_d2 = dot(d1, d2);
    let d2_dot_d2 = dot(d2, d2);
    let d1_dot_w0 = dot(d1, w0);
    let d2_dot_w0 = dot(d2, w0);
    let denom = d1_dot_d1 * d2_dot_d2 - d1_dot_d2 * d1_dot_d2;
    if denom.abs() < 1e-14 * d1_dot_d1.max(d2_dot_d2).max(1e-30) {
        return None;
    }
    let t1 = (d1_dot_d2 * d2_dot_w0 - d2_dot_d2 * d1_dot_w0) / denom;
    let t2 = (d1_dot_d1 * d2_dot_w0 - d1_dot_d2 * d1_dot_w0) / denom;
    Some((t1, t2))
}

/// Dot product.
#[must_use]
pub fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Cross product.
#[must_use]
pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Rodrigues rotation of `p` about the axis through `origin` with direction
/// `axis` (normalized internally) by `angle` radians (MATH-119).
#[must_use]
pub fn rotate_about_axis(p: [f64; 3], origin: [f64; 3], axis: [f64; 3], angle: f64) -> [f64; 3] {
    let axis = {
        let l = dot(axis, axis).sqrt();
        if l < 1e-12 {
            return p;
        }
        [axis[0] / l, axis[1] / l, axis[2] / l]
    };
    let rel = [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
    let cos_a = angle.cos();
    let sin_a = angle.sin();
    let kxv = cross(axis, rel);
    let kkv = {
        let k = dot(axis, rel);
        [axis[0] * k, axis[1] * k, axis[2] * k]
    };
    [
        origin[0] + rel[0] * cos_a + kxv[0] * sin_a + kkv[0] * (1.0 - cos_a),
        origin[1] + rel[1] * cos_a + kxv[1] * sin_a + kkv[1] * (1.0 - cos_a),
        origin[2] + rel[2] * cos_a + kxv[2] * sin_a + kkv[2] * (1.0 - cos_a),
    ]
}

/// Mirrors `p` across the plane through `point` with normal `n` (normalized
/// internally, MATH-119).
#[must_use]
pub fn mirror_point(p: [f64; 3], point: [f64; 3], n: [f64; 3]) -> [f64; 3] {
    let n = {
        let l = dot(n, n).sqrt();
        if l < 1e-12 {
            return p;
        }
        [n[0] / l, n[1] / l, n[2] / l]
    };
    let rel = [p[0] - point[0], p[1] - point[1], p[2] - point[2]];
    let d = dot(rel, n);
    [
        p[0] - 2.0 * d * n[0],
        p[1] - 2.0 * d * n[1],
        p[2] - 2.0 * d * n[2],
    ]
}

/// In-plan perpendicular (90° CCW in XY) of a direction, normalized.
#[must_use]
pub fn plan_perpendicular(d: [f64; 3]) -> [f64; 3] {
    let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
    if len < 1e-12 {
        return [0.0, 0.0, 0.0];
    }
    [-d[1] / len, d[0] / len, 0.0]
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    #[test]
    fn aabb_basics() {
        let mut box_ = Aabb::empty();
        assert!(box_.min[0] > box_.max[0], "empty box invariant");
        box_.include([1.0, 2.0, 3.0]);
        box_.include([-1.0, 5.0, 0.0]);
        assert_abs_diff_eq!(box_.min[0], -1.0);
        assert_abs_diff_eq!(box_.max[1], 5.0);
        assert!(box_.contains([0.0, 3.0, 1.0], 1e-9));
        assert!(!box_.contains([2.0, 3.0, 1.0], 1e-9));
        let c = box_.center();
        assert_abs_diff_eq!(c[0], 0.0);
    }

    #[test]
    fn projections_follow_the_view() {
        let p = [1.0, 2.0, 3.0];
        assert_eq!(ViewPlane::PlanXY.project(p), [1.0, 2.0]);
        assert_eq!(ViewPlane::ElevYZ.project(p), [2.0, 3.0]);
        assert_eq!(ViewPlane::ElevXZ.project(p), [1.0, 3.0]);
        assert_eq!(ViewPlane::PlanXY.depth_axis(), 2);
    }

    #[test]
    fn rotation_about_z_rotates_in_plan() {
        let rotated = rotate_about_axis(
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            90f64.to_radians(),
        );
        assert_abs_diff_eq!(rotated[0], 0.0, epsilon = 1e-12);
        assert_abs_diff_eq!(rotated[1], 1.0, epsilon = 1e-12);
        assert_abs_diff_eq!(rotated[2], 0.0);
    }

    #[test]
    fn mirror_across_yz_plane() {
        let mirrored = mirror_point([3.0, 1.0, 2.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        assert_abs_diff_eq!(mirrored[0], -3.0);
        assert_abs_diff_eq!(mirrored[1], 1.0);
    }

    #[test]
    fn segment_projection_clamps() {
        let (t, d2) = project_on_segment([5.0, 0.0, 0.0], [0.0, 0.0, 0.0], [4.0, 0.0, 0.0]);
        assert_abs_diff_eq!(t, 1.0);
        assert_abs_diff_eq!(d2, 1.0);
        let (t, d2) = project_on_segment([2.0, 3.0, 0.0], [0.0, 0.0, 0.0], [4.0, 0.0, 0.0]);
        assert_abs_diff_eq!(t, 0.5);
        assert_abs_diff_eq!(d2, 9.0);
    }

    #[test]
    fn intersecting_lines_find_each_other() {
        let (t1, t2) = line_line_params(
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [2.0, -3.0, 0.0],
            [0.0, 1.0, 0.0],
        )
        .expect("intersect");
        assert_abs_diff_eq!(t1, 2.0);
        assert_abs_diff_eq!(t2, 3.0);
        // Parallel lines have no unique parameters.
        assert!(line_line_params(
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 0.0, 0.0]
        )
        .is_none());
    }

    // MATH-119: a non-unit axis/normal is normalized internally.
    #[test]
    fn non_unit_axis_and_normal_are_normalized() {
        let rotated = rotate_about_axis(
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 2.0],
            90f64.to_radians(),
        );
        assert_abs_diff_eq!(rotated[0], 0.0, epsilon = 1e-12);
        assert_abs_diff_eq!(rotated[1], 1.0, epsilon = 1e-12);
        assert_abs_diff_eq!(rotated[2], 0.0, epsilon = 1e-12);
        let mirrored = mirror_point([3.0, 1.0, 2.0], [0.0, 0.0, 0.0], [5.0, 0.0, 0.0]);
        assert_abs_diff_eq!(mirrored[0], -3.0, epsilon = 1e-12);
        assert_abs_diff_eq!(mirrored[1], 1.0, epsilon = 1e-12);
    }
}
