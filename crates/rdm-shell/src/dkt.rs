//! DKT discrete Kirchhoff triangle plate-bending kernel (M15.01).
//!
//! Extracted from the M13 `rdm-solver::fem2d` implementation (Batoz–Bathe–Ho
//! 1980, 9 DOF `(w, θx, θy)` per triangle): exact bending integration over
//! the quadratic curvature fields, no shear stiffness. Local axes: `x, y`
//! in the element plane; the rotation conventions match the shell library
//! (`κx = ∂θy/∂x`, `κy = −∂θx/∂y`, `κxy = ∂θy/∂y − ∂θx/∂x`).

use crate::kernel::{ElasticMaterial, ElementKernel, PlateStress};
use crate::plane::{KernelError, mat3_vec3};

/// Cubic area-coordinate monomial exponent triples
/// `[L1³, L2³, L3³, L1²L2, L1²L3, L2²L1, L2²L3, L3²L1, L3²L2, L1L2L3]`.
const DKT_MONO: [[u32; 3]; 10] = [
    [3, 0, 0],
    [0, 3, 0],
    [0, 0, 3],
    [2, 1, 0],
    [2, 0, 1],
    [1, 2, 0],
    [0, 2, 1],
    [1, 0, 2],
    [0, 1, 2],
    [1, 1, 1],
];

/// DKT rotation basis over the 10 cubic monomials: the homogenized
/// quadratic-complete terms plus the three edge bubbles `Li·Lj·(Li − Lj)`
/// (each vanishes at the nodes and at the edge midsides).
const DKT_BASIS: [[f64; 10]; 9] = [
    [1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0],
    [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0],
    [0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
];

/// Quadratic area monomials `[L1², L2², L3², L1L2, L2L3, L3L1]` spanning the
/// DKT curvature fields (exact triangle integrals, degree 4 products).
const DKT_QUAD: [[u32; 3]; 6] = [
    [2, 0, 0],
    [0, 2, 0],
    [0, 0, 2],
    [1, 1, 0],
    [0, 1, 1],
    [1, 0, 1],
];

/// Factorials `0!..7!` for the exact monomial triangle integrals.
const DKT_FACT: [f64; 8] = [1.0, 1.0, 2.0, 6.0, 24.0, 120.0, 720.0, 5040.0];

/// Triangle Jacobian determinant (`= 2·A` for counter-clockwise triangles).
#[must_use]
pub fn dkt_jacobian(coords: &[[f64; 2]; 3]) -> f64 {
    (coords[1][0] - coords[0][0]) * (coords[2][1] - coords[0][1])
        - (coords[2][0] - coords[0][0]) * (coords[1][1] - coords[0][1])
}

/// Area coordinates `(L1, L2, L3)` of point `p` in the triangle.
#[must_use]
pub fn dkt_area_coords(coords: &[[f64; 2]; 3], p: [f64; 2]) -> [f64; 3] {
    let det = dkt_jacobian(coords);
    let l1 = ((coords[1][0] - p[0]) * (coords[2][1] - p[1])
        - (coords[2][0] - p[0]) * (coords[1][1] - p[1]))
        / det;
    let l2 = ((coords[2][0] - p[0]) * (coords[0][1] - p[1])
        - (coords[0][0] - p[0]) * (coords[2][1] - p[1]))
        / det;
    [l1, l2, 1.0 - l1 - l2]
}

/// Evaluates the 9 rotation basis functions at area coordinates `l`.
#[must_use]
fn dkt_basis_values(l: [f64; 3]) -> [f64; 9] {
    let mut mono = [0.0_f64; 10];
    for (m, e) in mono.iter_mut().zip(DKT_MONO.iter()) {
        *m = l[0].powi(e[0] as i32) * l[1].powi(e[1] as i32) * l[2].powi(e[2] as i32);
    }
    let mut out = [0.0_f64; 9];
    for (o, row) in out.iter_mut().zip(DKT_BASIS.iter()) {
        *o = row.iter().zip(mono.iter()).map(|(a, b)| a * b).sum();
    }
    out
}

/// Coefficients of `∂(cubic monomial)/∂axis` over the 6 quadratic monomials
/// (rows indexed by [`DKT_MONO`], columns by [`DKT_QUAD`]).
fn dkt_monomial_grad_coeffs(coords: &[[f64; 2]; 3], axis: usize) -> [[f64; 6]; 10] {
    let det = dkt_jacobian(coords);
    let dl = [
        [
            (coords[1][1] - coords[2][1]) / det,
            (coords[2][1] - coords[0][1]) / det,
            (coords[0][1] - coords[1][1]) / det,
        ],
        [
            (coords[2][0] - coords[1][0]) / det,
            (coords[0][0] - coords[2][0]) / det,
            (coords[1][0] - coords[0][0]) / det,
        ],
    ];
    let mut out = [[0.0_f64; 6]; 10];
    for (i, e) in DKT_MONO.iter().enumerate() {
        for k in 0..3 {
            if e[k] == 0 {
                continue;
            }
            let mut exps = *e;
            exps[k] -= 1;
            let Some(slot) = DKT_QUAD.iter().position(|q| *q == exps) else {
                continue;
            };
            out[i][slot] += f64::from(e[k]) * dl[axis][k];
        }
    }
    out
}

/// DKT rotation map `G` (18×9): global DOFs `(w, θx, θy)` per node → the 18
/// rotation-basis coefficients (9 for `θx`, 9 for `θy`). The constraint
/// system enforces: nodal interpolation, linear normal-slope rotation `φ =
/// θ·ŝ` along each edge, quadratic twist `ψ = θ·n̂` along each edge, and the
/// discrete Kirchhoff zero-shear condition `γs = 0` at the edge midsides.
fn dkt_rotation_map(coords: &[[f64; 2]; 3]) -> Result<[[f64; 9]; 18], KernelError> {
    let degenerate = || KernelError::Degenerate {
        message: "degenerate plate triangle".to_owned(),
    };
    let mut a_mat = nalgebra::SMatrix::<f64, 18, 18>::zeros();
    let mut rhs = nalgebra::SMatrix::<f64, 18, 9>::zeros();
    let mut row = 0_usize;

    // 1. nodal interpolation of both rotation components
    for k in 0..3 {
        let mut l = [0.0_f64; 3];
        l[k] = 1.0;
        let mv = dkt_basis_values(l);
        for (p, v) in mv.iter().enumerate() {
            a_mat[(row, p)] = *v;
            a_mat[(row + 1, 9 + p)] = *v;
        }
        rhs[(row, 3 * k + 1)] = 1.0;
        rhs[(row + 1, 3 * k + 2)] = 1.0;
        row += 2;
    }

    // edge table: (i, j, length, unit tangent)
    let edges: Vec<(usize, usize, f64, [f64; 2])> = (0..3)
        .map(|i| {
            let j = (i + 1) % 3;
            let d = [coords[j][0] - coords[i][0], coords[j][1] - coords[i][1]];
            let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
            (i, j, len, [d[0] / len, d[1] / len])
        })
        .collect();

    // 2. φ = θ·ŝ linear along each edge (collocation at u = 1/3, 2/3)
    for &(i, j, _, s) in &edges {
        for &u in &[1.0 / 3.0, 2.0 / 3.0] {
            let mut l = [0.0_f64; 3];
            l[i] = 1.0 - u;
            l[j] = u;
            let mv = dkt_basis_values(l);
            for (p, v) in mv.iter().enumerate() {
                a_mat[(row, p)] = s[0] * v;
                a_mat[(row, 9 + p)] = s[1] * v;
            }
            rhs[(row, 3 * i + 1)] = (1.0 - u) * s[0];
            rhs[(row, 3 * i + 2)] = (1.0 - u) * s[1];
            rhs[(row, 3 * j + 1)] = u * s[0];
            rhs[(row, 3 * j + 2)] = u * s[1];
            row += 1;
        }
    }

    // 3. ψ = θ·n̂ quadratic along each edge (third difference = 0)
    for &(i, j, _, s) in &edges {
        let n = [-s[1], s[0]];
        for &(u, coef) in &[(1.0, 1.0), (2.0 / 3.0, -3.0), (1.0 / 3.0, 3.0), (0.0, -1.0)] {
            let mut l = [0.0_f64; 3];
            l[i] = 1.0 - u;
            l[j] = u;
            let mv = dkt_basis_values(l);
            for (p, v) in mv.iter().enumerate() {
                a_mat[(row, p)] += coef * n[0] * v;
                a_mat[(row, 9 + p)] += coef * n[1] * v;
            }
        }
        row += 1;
    }

    // 4. Kirchhoff zero shear at the edge midsides:
    //    θy(mid)·sx − θx(mid)·sy − 0.25·(g_i + g_j) = −1.5·(w_j − w_i)/L
    //    with g_k = −θy(node_k)·sx + θx(node_k)·sy evaluated on the
    //    interpolated field.
    for &(i, j, len, s) in &edges {
        let mut l = [0.0_f64; 3];
        l[i] = 0.5;
        l[j] = 0.5;
        let mid = dkt_basis_values(l);
        let mut nl = [0.0_f64; 3];
        nl[i] = 1.0;
        let mv_i = dkt_basis_values(nl);
        let mut nl2 = [0.0_f64; 3];
        nl2[j] = 1.0;
        let mv_j = dkt_basis_values(nl2);
        for p in 0..9 {
            let end = mv_i[p] + mv_j[p];
            a_mat[(row, p)] = -s[1] * mid[p] - 0.25 * s[1] * end;
            a_mat[(row, 9 + p)] = s[0] * mid[p] + 0.25 * s[0] * end;
        }
        rhs[(row, 3 * i)] = -1.5 / len;
        rhs[(row, 3 * j)] = 1.5 / len;
        row += 1;
    }
    debug_assert_eq!(row, 18);

    let inv = a_mat.try_inverse().ok_or_else(degenerate)?;
    let g = inv * rhs;
    let mut out = [[0.0_f64; 9]; 18];
    for (r, o) in out.iter_mut().enumerate() {
        for (c, v) in o.iter_mut().enumerate() {
            *v = g[(r, c)];
        }
    }
    Ok(out)
}

/// Curvature-monomial coefficients per DOF (rows: `κx`, `κy`, `κxy` × the 6
/// quadratic monomials; columns: the 9 nodal DOFs).
fn dkt_curvature_coeffs(coords: &[[f64; 2]; 3], g: &[[f64; 9]; 18]) -> [[f64; 9]; 18] {
    let gx_mono = dkt_monomial_grad_coeffs(coords, 0);
    let gy_mono = dkt_monomial_grad_coeffs(coords, 1);
    // combine the monomial gradients into per-basis-function gradients
    let mut gbx = [[0.0_f64; 6]; 9];
    let mut gby = [[0.0_f64; 6]; 9];
    for (p, row) in DKT_BASIS.iter().enumerate() {
        for m in 0..6 {
            gbx[p][m] = row
                .iter()
                .zip(gx_mono.iter())
                .map(|(c, gm)| c * gm[m])
                .sum();
            gby[p][m] = row
                .iter()
                .zip(gy_mono.iter())
                .map(|(c, gm)| c * gm[m])
                .sum();
        }
    }
    let mut out = [[0.0_f64; 9]; 18];
    for j in 0..9 {
        for m in 0..6 {
            let mut kx = 0.0_f64;
            let mut ky = 0.0_f64;
            let mut kxy = 0.0_f64;
            for p in 0..9 {
                kx += g[9 + p][j] * gbx[p][m];
                ky -= g[p][j] * gby[p][m];
                kxy += g[9 + p][j] * gby[p][m] - g[p][j] * gbx[p][m];
            }
            out[m][j] = kx;
            out[6 + m][j] = ky;
            out[12 + m][j] = kxy;
        }
    }
    out
}

/// Exact-integrated DKT stiffness `∫Bᵀ·D_b·B dA` over the quadratic
/// curvature fields (closed-form monomial triangle integrals).
fn dkt_stiffness(
    coords: &[[f64; 2]; 3],
    ck: &[[f64; 9]; 18],
    d_b: &[[f64; 3]; 3],
) -> [[f64; 9]; 9] {
    let area = dkt_jacobian(coords).abs() / 2.0;
    let mut mass = [[0.0_f64; 6]; 6];
    for (m, em) in DKT_QUAD.iter().enumerate() {
        for (n, en) in DKT_QUAD.iter().enumerate() {
            let ex = (em[0] + en[0], em[1] + en[1], em[2] + en[2]);
            mass[m][n] = 2.0
                * area
                * DKT_FACT[ex.0 as usize]
                * DKT_FACT[ex.1 as usize]
                * DKT_FACT[ex.2 as usize]
                / DKT_FACT[(ex.0 + ex.1 + ex.2 + 2) as usize];
        }
    }
    let mut ke = [[0.0_f64; 9]; 9];
    for i in 0..3 {
        for j in 0..3 {
            if d_b[i][j] == 0.0 {
                continue;
            }
            // (Ck_iᵀ · M6 · Ck_j) with Ck_i = rows 6i..6i+6
            for col_a in 0..9 {
                for col_b in 0..9 {
                    let mut acc = 0.0_f64;
                    for m in 0..6 {
                        for n in 0..6 {
                            acc += ck[6 * i + m][col_a] * mass[m][n] * ck[6 * j + n][col_b];
                        }
                    }
                    ke[col_a][col_b] += d_b[i][j] * acc;
                }
            }
        }
    }
    ke
}

/// Curvature matrix `B` (3×9) at point `p` from the monomial coefficients.
fn dkt_b_at(ck: &[[f64; 9]; 18], coords: &[[f64; 2]; 3], p: [f64; 2]) -> [[f64; 9]; 3] {
    let l = dkt_area_coords(coords, p);
    let mut qv = [0.0_f64; 6];
    for (m, e) in qv.iter_mut().zip(DKT_QUAD.iter()) {
        *m = l[0].powi(e[0] as i32) * l[1].powi(e[1] as i32) * l[2].powi(e[2] as i32);
    }
    let mut out = [[0.0_f64; 9]; 3];
    for (i, o) in out.iter_mut().enumerate() {
        for (j, v) in o.iter_mut().enumerate() {
            let mut acc = 0.0_f64;
            for m in 0..6 {
                acc += ck[6 * i + m][j] * qv[m];
            }
            *v = acc;
        }
    }
    out
}

/// Transverse shear resultants `(vx, vy)` (N/m) at the element centroid
/// from the bending-moment equilibrium `vx = ∂mx/∂x + ∂mxy/∂y`,
/// `vy = ∂mxy/∂x + ∂my/∂y` (both linear over the element).
fn dkt_centroid_shear(
    ck: &[[f64; 9]; 18],
    u_e: &[f64; 9],
    d_b: &[[f64; 3]; 3],
    coords: &[[f64; 2]; 3],
) -> (f64, f64) {
    let centroid = [
        (coords[0][0] + coords[1][0] + coords[2][0]) / 3.0,
        (coords[0][1] + coords[1][1] + coords[2][1]) / 3.0,
    ];
    let l = dkt_area_coords(coords, centroid);
    let det = dkt_jacobian(coords);
    let dl = [
        [
            (coords[1][1] - coords[2][1]) / det,
            (coords[2][1] - coords[0][1]) / det,
            (coords[0][1] - coords[1][1]) / det,
        ],
        [
            (coords[2][0] - coords[1][0]) / det,
            (coords[0][0] - coords[2][0]) / det,
            (coords[1][0] - coords[0][0]) / det,
        ],
    ];
    let mut dqx = [0.0_f64; 6];
    let mut dqy = [0.0_f64; 6];
    for (m, e) in DKT_QUAD.iter().enumerate() {
        for k in 0..3 {
            if e[k] == 0 {
                continue;
            }
            let mut exps = *e;
            exps[k] -= 1;
            let base =
                l[0].powi(exps[0] as i32) * l[1].powi(exps[1] as i32) * l[2].powi(exps[2] as i32);
            dqx[m] += f64::from(e[k]) * base * dl[0][k];
            dqy[m] += f64::from(e[k]) * base * dl[1][k];
        }
    }
    // κ monomial coefficients from the element DOFs, then m = D_b·κ
    let mut kc = [[0.0_f64; 6]; 3];
    for j in 0..3 {
        for m in 0..6 {
            let mut acc = 0.0_f64;
            for (col, &u) in u_e.iter().enumerate() {
                acc += ck[6 * j + m][col] * u;
            }
            kc[j][m] = acc;
        }
    }
    let mut mc = [[0.0_f64; 6]; 3];
    for i in 0..3 {
        for m in 0..6 {
            mc[i][m] = d_b[i][0] * kc[0][m] + d_b[i][1] * kc[1][m] + d_b[i][2] * kc[2][m];
        }
    }
    let mut vx = 0.0_f64;
    let mut vy = 0.0_f64;
    for m in 0..6 {
        vx += mc[0][m] * dqx[m] + mc[2][m] * dqy[m];
        vy += mc[2][m] * dqx[m] + mc[1][m] * dqy[m];
    }
    (vx, vy)
}

/// DKT plate-bending element kernel (9 DOF: `(w, θx, θy)` per node).
#[derive(Debug, Clone, PartialEq)]
pub struct DktKernel {
    coords: [[f64; 2]; 3],
    d_b: [[f64; 3]; 3],
    thickness: f64,
    area: f64,
    rho: f64,
    /// Curvature-monomial coefficients (precomputed once per element).
    ck: [[f64; 9]; 18],
}

impl DktKernel {
    /// Builds the kernel from the 3 corner coordinates (m) and material.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::Degenerate`] when the triangle is degenerate
    /// or the DKT constraint system is singular.
    pub fn new(
        coords: [[f64; 2]; 3],
        material: ElasticMaterial,
        thickness: f64,
    ) -> Result<Self, KernelError> {
        let area = dkt_jacobian(&coords).abs() / 2.0;
        if !(area > f64::EPSILON && area.is_finite()) {
            return Err(KernelError::Degenerate {
                message: "DKT triangle has zero area".to_owned(),
            });
        }
        let d_b = material.bending_matrix(thickness);
        let g = dkt_rotation_map(&coords)?;
        let ck = dkt_curvature_coeffs(&coords, &g);
        Ok(Self {
            coords,
            d_b,
            thickness,
            area,
            rho: material.rho,
            ck,
        })
    }

    /// Exact consistent nodal moment loads of a constant bending-moment
    /// field `m0 = (mx, my, mxy)` (N·m/m, element LOCAL frame):
    /// `f = ∫ B_bᵀ·m0 dA` with the closed-form barycentric monomial
    /// integrals — the exact counterpart of the exact stiffness
    /// integration. Drives the M15.28 thermal-gradient assembly.
    #[must_use]
    pub(crate) fn thermal_moment_load(&self, m0: [f64; 3]) -> [f64; 9] {
        let doubled = self.area * 2.0;
        let mut integral = [0.0_f64; 6];
        for (m, e) in integral.iter_mut().zip(DKT_QUAD.iter()) {
            *m = doubled
                * DKT_FACT[e[0] as usize]
                * DKT_FACT[e[1] as usize]
                * DKT_FACT[e[2] as usize]
                / DKT_FACT[(e[0] + e[1] + e[2] + 2) as usize];
        }
        let mut f = [0.0_f64; 9];
        for i in 0..3 {
            for m in 0..6 {
                for j in 0..9 {
                    f[j] += m0[i] * self.ck[6 * i + m][j] * integral[m];
                }
            }
        }
        f
    }
}

impl ElementKernel<9> for DktKernel {
    type Stress = PlateStress;

    fn stiffness(&self, k_e: &mut [[f64; 9]; 9]) {
        *k_e = dkt_stiffness(&self.coords, &self.ck, &self.d_b);
    }

    fn mass(&self, m_e: &mut [[f64; 9]; 9]) {
        *m_e = [[0.0_f64; 9]; 9];
        // Consistent translational mass on w (linear triangle basis) and
        // lumped rotational inertia ρ·t³/12·A/3 per rotation component.
        for i in 0..3 {
            for j in 0..3 {
                let integral = if i == j {
                    self.area / 6.0
                } else {
                    self.area / 12.0
                };
                m_e[3 * i][3 * j] = self.rho * self.thickness * integral;
            }
            m_e[3 * i + 1][3 * i + 1] = self.rho * self.thickness.powi(3) / 12.0 * self.area / 3.0;
            m_e[3 * i + 2][3 * i + 2] = self.rho * self.thickness.powi(3) / 12.0 * self.area / 3.0;
        }
    }

    fn consistent_load(&self, load: [f64; 3], f_e: &mut [f64; 9]) {
        *f_e = [0.0_f64; 9];
        let share = self.area / 3.0;
        for i in 0..3 {
            f_e[3 * i] = load[2] * share;
        }
    }

    fn recover_stress(&self, u_e: &[f64; 9]) -> PlateStress {
        let centroid = [
            (self.coords[0][0] + self.coords[1][0] + self.coords[2][0]) / 3.0,
            (self.coords[0][1] + self.coords[1][1] + self.coords[2][1]) / 3.0,
        ];
        let b_c = dkt_b_at(&self.ck, &self.coords, centroid);
        let mut kappa = [0.0_f64; 3];
        for (row, o) in kappa.iter_mut().enumerate() {
            for col in 0..9 {
                *o += b_c[row][col] * u_e[col];
            }
        }
        let (vx, vy) = dkt_centroid_shear(&self.ck, u_e, &self.d_b, &self.coords);
        PlateStress {
            m: mat3_vec3(&self.d_b, &kappa),
            v: [vx, vy],
        }
    }
}
