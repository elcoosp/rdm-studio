//! Shell & 2D continuum finite-element kernel library for the studio
//! (M15, `docs/adr/0002-shell-kernels.md`).
//!
//! Pure Rust, strict SI units (`m`, `N`, `Pa`, `rad`), no web dependencies,
//! zero panics. Every element implements the allocation-free
//! [`kernel::ElementKernel`] trait over fixed-size arrays. The library
//! provides:
//!
//! - **Plane continuum** (extracted from the M13 `rdm-solver::fem2d`):
//!   [`plane::CstPlaneKernel`] / [`plane::LstPlaneKernel`] (plane stress or
//!   strain via the caller-provided constitutive matrix).
//! - **Kirchhoff plate bending** (extracted M13): [`dkt::DktKernel`]
//!   (Batoz–Bathe–Ho discrete Kirchhoff triangle, 9 DOF).
//! - **Reissner–Mindlin shells**: [`mitc4::Mitc4Kernel`] (MITC4 quad with
//!   assumed shear strain at the Dvorkin–Bathe tying points),
//!   [`membrane::MembraneQ4Kernel`] (Allman interpolation + Hughes–Brezzi
//!   drilling stabilisation), combined into the 24×24 flat shell
//!   [`shell24::ShellQuad24`]; the triangular counterpart
//!   [`tri18::ShellTri18`] (DKT + drilling CST).
//! - **Frames & transforms**: [`frames::ShellFrame`] local axes
//!   `(e1, e2, n)` from the element normal plus a user reference direction,
//!   with the 6-DOF-per-node global-to-local transforms.
//! - **Model assembly**: [`solver::ShellModel`] assembles arbitrary
//!   quad/triangle shell meshes and solves the sparse `LLᵀ` system.

// M22-audit R1: panic-hygiene carve-out — `unwrap`/`expect`/`panic` are denied
// in this crate's lib code; the test module may still use them.
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod dkt;
pub mod frames;
pub mod kernel;
pub mod membrane;
pub mod mitc4;
pub mod mixed;
pub mod plane;
pub mod shell24;
pub mod solver;
pub mod surface_model;
pub mod tri18;

pub use dkt::{DktKernel, dkt_jacobian};
pub use frames::{
    FrameError, ShellFrame, normalized, rotate_shell_dofs_to_global, rotate_shell_dofs_to_local,
    rotate_to_global, rotate_to_local, transform_shell_to_global, transform_to_global,
};
pub use kernel::{ElasticMaterial, ElementKernel, MembraneStress, PlateStress, ShellStress};
pub use membrane::{DRILL_STABILISATION, MembraneQ4Kernel};
pub use mitc4::Mitc4Kernel;
pub use mixed::{
    Beam12, Diaphragm, EccentricBeam, Envelope, MixedModel, plate_von_mises,
    recover_surface_fields, wood_armer,
};
pub use plane::{CstPlaneKernel, KernelError, LstPlaneKernel, triangle_area};
pub use shell24::ShellQuad24;
pub use solver::{ShellElementRef, ShellModel, ShellSolution, ShellSolveError};
pub use surface_model::{
    MeshedSurface, SlabSpan, assemble_edge_line_loads, assemble_surface_loads, distribute_to_beams,
    mesh_nodes_on_edge, mesh_surface, peak_uz, preview_surface_dof_count, shell_model_from_mesh,
    surface_area,
};
pub use tri18::ShellTri18;
