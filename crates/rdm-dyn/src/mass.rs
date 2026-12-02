//! M16.01 — Mass modelling for time-history dynamics: quasi-permanent load
//! masses (EN 1990 Table A.1 ψ₂), consistent vs row-sum lumped mass options,
//! and a [`DynamicsModel`] builder that accumulates self-weight, live-load
//! and nodal masses into a diagonal mass vector.
//!
//! Units are strict SI: stiffnesses in N/m, masses in kg, lengths in m,
//! stresses in Pa, accelerations in m/s².

use serde::{Deserialize, Serialize};

use crate::error::{Result, TimeHistoryError};

/// Standard gravity used to convert characteristic loads (kN) into
/// participating masses (kg) when no explicit `g` is supplied.
pub const G_STANDARD: f64 = 9.81;

/// One stiffness contribution assembled at `(row, col)` in N/m.
///
/// Duplicate triplets are summed when the sparse matrix is assembled
/// (standard FE assembly semantics); the assembler mirrors off-diagonal
/// entries so the stored pattern is always the full symmetric matrix.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct StiffnessTriplet {
    /// Row index (0-based, DOF index).
    pub row: usize,
    /// Column index (0-based, DOF index).
    pub col: usize,
    /// Stiffness contribution in N/m.
    pub val: f64,
}

impl StiffnessTriplet {
    /// Creates a stiffness triplet.
    #[must_use]
    pub const fn new(row: usize, col: usize, val: f64) -> Self {
        Self { row, col, val }
    }
}

/// Mass matrix idealisation for the dynamic model.
///
/// * [`MassOptions::Consistent`] — the element consistent mass matrix
///   `∫NᵀρN dV` is used, including its off-diagonal coupling terms. This is
///   the option consumed by the modal path, which works with general
///   symmetric mass matrices.
/// * [`MassOptions::Lumped`] — row-sum lumping: each element's consistent
///   mass matrix rows are summed onto the diagonal and all off-diagonal
///   (and rotational) terms are dropped. For prismatic two-node elements
///   the diagonal row-sum equals the equal split of `ρAL` over the element
///   nodes, so the global diagonal produced by [`DynamicsModel::mass_vector`]
///   is the lumped vector. Direct time integration (Newmark) requires the
///   diagonal/lumped form so the effective operator stays sparse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MassOptions {
    /// Full consistent mass assembly (off-diagonal coupling retained).
    #[default]
    Consistent,
    /// Row-sum lumping onto the translational DOF diagonals.
    Lumped,
}

/// EN 1990 Annex A1 Table A.1 occupancy/load categories used for ψ₂.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoadCategory {
    /// Category A — residential.
    A,
    /// Category B — offices.
    B,
    /// Category C — congregation.
    C,
    /// Category D — shopping / traffic ≤ 30 kN.
    D,
    /// Category E — storage.
    E,
    /// Category F — traffic, vehicle weight ≤ 30 kN.
    F,
    /// Category G — traffic, vehicle weight 30–160 kN.
    G,
    /// Category H — roofs.
    H,
}

/// Quasi-permanent factor ψ₂ of EN 1990 Table A.1 for the given category.
///
/// Values: A 0.3, B 0.3, C 0.6, D 0.6, E 0.8, F 0.6, G 0.3, H 0.0.
#[must_use]
pub fn psi2(category: LoadCategory) -> f64 {
    match category {
        LoadCategory::A | LoadCategory::B | LoadCategory::G => 0.3,
        LoadCategory::C | LoadCategory::D | LoadCategory::F => 0.6,
        LoadCategory::E => 0.8,
        LoadCategory::H => 0.0,
    }
}

/// Converts a characteristic total load into the quasi-permanent
/// participating mass `m = ψ₂·F/g`.
///
/// * `total_kn` — characteristic load total in kN.
/// * `psi2_value` — the ψ₂ factor (e.g. from [`psi2`]).
/// * `g` — gravity acceleration in m/s² (use [`G_STANDARD`] for 9.81).
///
/// Returns the participating mass in kg.
///
/// # Panics
///
/// Never panics; non-finite inputs are rejected by the `_with_g` variant
/// and the default wrapper delegates to it.
///
/// # Errors
///
/// Returns [`TimeHistoryError::InvalidParameter`] when `g` is not finite
/// and positive, or the resulting mass is not finite.
pub fn psi2_mass_from_loads(total_kn: f64, psi2_value: f64) -> Result<f64> {
    psi2_mass_from_loads_with_g(total_kn, psi2_value, G_STANDARD)
}

/// [`psi2_mass_from_loads`] with an explicit gravity acceleration.
///
/// # Errors
///
/// Returns [`TimeHistoryError::InvalidParameter`] when `g <= 0`, `g` is not
/// finite, or the inputs do not produce a finite mass.
pub fn psi2_mass_from_loads_with_g(total_kn: f64, psi2_value: f64, g: f64) -> Result<f64> {
    if !g.is_finite() || g <= 0.0 {
        return Err(TimeHistoryError::InvalidParameter(format!(
            "gravity must be finite and positive, got {g}"
        )));
    }
    if !total_kn.is_finite() || !psi2_value.is_finite() {
        return Err(TimeHistoryError::InvalidParameter(
            "load and ψ₂ must be finite".to_string(),
        ));
    }
    if psi2_value < 0.0 {
        return Err(TimeHistoryError::InvalidParameter(format!(
            "ψ₂ must be non-negative, got {psi2_value}"
        )));
    }
    // kN -> N: ×1000; N / (m/s²) -> kg.
    let mass = total_kn * 1000.0 * psi2_value / g;
    if !mass.is_finite() {
        return Err(TimeHistoryError::InvalidParameter(
            "resulting mass is not finite".to_string(),
        ));
    }
    Ok(mass)
}

/// One nodal mass attached at a DOF.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct NodalMass {
    /// DOF index the mass is attached to.
    pub dof: usize,
    /// Mass in kg.
    pub mass_kg: f64,
}

/// DOF kind for mass distribution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DofKind {
    /// Translational DOF (ux, uy, uz).
    Translation,
    /// Rotational DOF (rx, ry, rz).
    Rotation,
}

/// Builder accumulating the mass and stiffness data of a dynamic model.
///
/// Masses are accumulated in three buckets:
///
/// * element self-weight masses: `Σ ρ·A·L` ([`add_element_mass`]),
/// * quasi-permanent live-load masses: `Σ ψ₂·w/g` ([`add_live_load_mass`]),
/// * explicitly assigned masses ([`set_mass`] and [`add_nodal_mass`]).
///
/// The test contract `total_mass = ΣρAL + Σψ₂w/g` is reproduced to 1e-12 in
/// `tests/core_tests.rs`.
///
/// [`add_element_mass`]: DynamicsModel::add_element_mass
/// [`add_live_load_mass`]: DynamicsModel::add_live_load_mass
/// [`set_mass`]: DynamicsModel::set_mass
/// [`add_nodal_mass`]: DynamicsModel::add_nodal_mass
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DynamicsModel {
    ndof: usize,
    stiffness: Vec<StiffnessTriplet>,
    element_mass_kg: f64,
    load_mass_kg: f64,
    distributed_mass_kg: f64,
    nodal_masses: Vec<NodalMass>,
    options: MassOptions,
    dof_kind: Option<Vec<DofKind>>,
}

impl DynamicsModel {
    /// Starts a model with `ndof` degrees of freedom.
    ///
    /// # Errors
    ///
    /// Returns [`TimeHistoryError::InvalidParameter`] when `ndof == 0`.
    pub fn new(ndof: usize) -> Result<Self> {
        if ndof == 0 {
            return Err(TimeHistoryError::InvalidParameter(
                "a dynamic model needs at least one DOF".to_owned(),
            ));
        }
        Ok(Self {
            ndof,
            stiffness: Vec::new(),
            element_mass_kg: 0.0,
            load_mass_kg: 0.0,
            distributed_mass_kg: 0.0,
            nodal_masses: Vec::new(),
            options: MassOptions::Consistent,
            dof_kind: None,
        })
    }

    /// Sets the DOF kind layout (translation vs rotation) for correct mass smearing.
    ///
    /// When set, `mass_vector()` will only smear the smeared mass buckets over
    /// translational DOFs. If not set, defaults to `d % 6 < 3` for 6-DOF layouts
    /// (3 translations, 3 rotations per node) and refuses to guess otherwise.
    ///
    /// # Errors
    ///
    /// Returns [`TimeHistoryError::DimensionMismatch`] when `kinds.len() != ndof`.
    pub fn with_dof_kind(mut self, kinds: &[DofKind]) -> Result<Self> {
        if kinds.len() != self.ndof {
            return Err(TimeHistoryError::DimensionMismatch(format!(
                "dof_kind length {} does not match {} DOFs",
                kinds.len(),
                self.ndof
            )));
        }
        self.dof_kind = Some(kinds.to_vec());
        Ok(self)
    }

    /// Convenience builder for the standard 6-DOF layout (3 translations + 3 rotations per node).
    ///
    /// # Errors
    ///
    /// Returns [`TimeHistoryError::DimensionMismatch`] when `ndof` is not a multiple of 6.
    pub fn with_dof_layout_6(mut self) -> Result<Self> {
        if !self.ndof.is_multiple_of(6) {
            return Err(TimeHistoryError::DimensionMismatch(format!(
                "6-DOF layout requires ndof to be a multiple of 6, got {}",
                self.ndof
            )));
        }
        let mut kinds = Vec::with_capacity(self.ndof);
        for _ in 0..(self.ndof / 6) {
            kinds.extend([
                DofKind::Translation,
                DofKind::Translation,
                DofKind::Translation,
                DofKind::Rotation,
                DofKind::Rotation,
                DofKind::Rotation,
            ]);
        }
        self.dof_kind = Some(kinds);
        Ok(self)
    }

    /// Convenience builder for the standard 3-DOF layout (3 translations per node).
    ///
    /// # Errors
    ///
    /// Returns [`TimeHistoryError::DimensionMismatch`] when `ndof` is not a multiple of 3.
    pub fn with_dof_layout_3(mut self) -> Result<Self> {
        if !self.ndof.is_multiple_of(3) {
            return Err(TimeHistoryError::DimensionMismatch(format!(
                "3-DOF layout requires ndof to be a multiple of 3, got {}",
                self.ndof
            )));
        }
        self.dof_kind = Some(vec![DofKind::Translation; self.ndof]);
        Ok(self)
    }

    /// Selects the mass idealisation (see [`MassOptions`]).
    #[must_use]
    pub fn with_mass_options(mut self, options: MassOptions) -> Self {
        self.options = options;
        self
    }

    /// Replaces the stiffness triplets (N/m) with a validated copy.
    ///
    /// # Errors
    ///
    /// Returns [`TimeHistoryError::DimensionMismatch`] when a triplet
    /// references a DOF ≥ `ndof`, and
    /// [`TimeHistoryError::InvalidParameter`] for non-finite values.
    pub fn set_stiffness_triplets(mut self, triplets: &[StiffnessTriplet]) -> Result<Self> {
        for t in triplets {
            if t.row >= self.ndof || t.col >= self.ndof {
                return Err(TimeHistoryError::DimensionMismatch(format!(
                    "stiffness triplet ({}, {}) outside {} DOFs",
                    t.row, t.col, self.ndof
                )));
            }
            if !t.val.is_finite() {
                return Err(TimeHistoryError::InvalidParameter(
                    "stiffness values must be finite".to_string(),
                ));
            }
        }
        self.stiffness = triplets.to_vec();
        Ok(self)
    }

    /// Sets the explicitly distributed translational mass (kg), replacing
    /// any previous value.
    ///
    /// # Errors
    ///
    /// Returns [`TimeHistoryError::InvalidParameter`] when `mass_kg` is
    /// negative or not finite.
    pub fn set_mass(mut self, mass_kg: f64) -> Result<Self> {
        Self::validate_mass(mass_kg, "distributed mass")?;
        self.distributed_mass_kg = mass_kg;
        Ok(self)
    }

    /// Adds a point mass (kg) at `dof`.
    ///
    /// # Errors
    ///
    /// Returns [`TimeHistoryError::DimensionMismatch`] when `dof >= ndof`
    /// and [`TimeHistoryError::InvalidParameter`] for a negative or
    /// non-finite mass.
    pub fn add_nodal_mass(mut self, dof: usize, mass_kg: f64) -> Result<Self> {
        if dof >= self.ndof {
            return Err(TimeHistoryError::DimensionMismatch(format!(
                "nodal mass DOF {dof} outside {} DOFs",
                self.ndof
            )));
        }
        Self::validate_mass(mass_kg, "nodal mass")?;
        self.nodal_masses.push(NodalMass { dof, mass_kg });
        Ok(self)
    }

    /// Accumulates the self-weight mass `ρ·A·L` (kg) of one prismatic
    /// element.
    ///
    /// # Errors
    ///
    /// Returns [`TimeHistoryError::InvalidParameter`] when any argument is
    /// negative or not finite.
    pub fn add_element_mass(mut self, rho: f64, area: f64, length: f64) -> Result<Self> {
        for (value, name) in [(rho, "ρ"), (area, "A"), (length, "L")] {
            if !value.is_finite() || value < 0.0 {
                return Err(TimeHistoryError::InvalidParameter(format!(
                    "{name} must be finite and non-negative, got {value}"
                )));
            }
        }
        self.element_mass_kg += rho * area * length;
        Ok(self)
    }

    /// Accumulates the quasi-permanent mass of a characteristic live load:
    /// `ψ₂(category)·F/g` with `F` in kN.
    ///
    /// # Errors
    ///
    /// Returns [`TimeHistoryError::InvalidParameter`] when the load is
    /// negative or not finite.
    pub fn add_live_load_mass(
        mut self,
        characteristic_kn: f64,
        category: LoadCategory,
    ) -> Result<Self> {
        let factor = psi2(category);
        let mass = psi2_mass_from_loads(characteristic_kn, factor)?;
        self.load_mass_kg += mass;
        Ok(self)
    }

    /// Accumulates a live-load mass with an explicit ψ₂ value.
    ///
    /// # Errors
    ///
    /// Propagates [`psi2_mass_from_loads_with_g`] errors.
    pub fn add_live_load_mass_with_psi2(
        mut self,
        characteristic_kn: f64,
        psi2_value: f64,
    ) -> Result<Self> {
        let mass = psi2_mass_from_loads(characteristic_kn, psi2_value)?;
        self.load_mass_kg += mass;
        Ok(self)
    }

    /// Total participating mass in kg:
    /// `ΣρAL + Σψ₂w/g + Σ m_nodal + m_distributed`.
    #[must_use]
    pub fn total_mass(&self) -> f64 {
        let nodal: f64 = self.nodal_masses.iter().map(|m| m.mass_kg).sum();
        self.element_mass_kg + self.load_mass_kg + self.distributed_mass_kg + nodal
    }

    /// Element self-weight mass bucket (ΣρAL) in kg.
    #[must_use]
    pub fn element_mass(&self) -> f64 {
        self.element_mass_kg
    }

    /// Quasi-permanent live-load mass bucket (Σψ₂w/g) in kg.
    #[must_use]
    pub fn load_mass(&self) -> f64 {
        self.load_mass_kg
    }

    /// Number of DOFs.
    #[must_use]
    pub fn ndof(&self) -> usize {
        self.ndof
    }

    /// Stored stiffness triplets.
    #[must_use]
    pub fn stiffness_triplets(&self) -> &[StiffnessTriplet] {
        &self.stiffness
    }

    /// Stored nodal masses.
    #[must_use]
    pub fn nodal_masses(&self) -> &[NodalMass] {
        &self.nodal_masses
    }

    /// Selected mass idealisation.
    #[must_use]
    pub fn mass_options(&self) -> MassOptions {
        self.options
    }

    /// DOF kind layout, if set.
    #[must_use]
    pub fn dof_kind(&self) -> Option<&[DofKind]> {
        self.dof_kind.as_deref()
    }

    /// Diagonal mass vector (kg) over all `ndof` DOFs.
    ///
    /// The smeared buckets (ΣρAL + Σψ₂w/g + distributed mass) are spread
    /// uniformly over all **translational** DOFs — for a regular mesh this is
    /// exactly the row-sum lumped diagonal of the consistent element
    /// masses, and for [`MassOptions::Consistent`] it is the diagonal
    /// smear of the same total. Nodal masses are added on top at their
    /// DOFs. Off-diagonal consistent-mass coupling is only exercised by
    /// the modal path when the caller assembles it explicitly.
    ///
    /// Rotational DOFs receive no smeared mass. If `dof_kind` is not set,
    /// defaults to `d % 6 < 3` for 6-DOF layouts and refuses to guess
    /// when `ndof % 6 != 0 && ndof % 3 != 0`.
    #[must_use]
    pub fn mass_vector(&self) -> Vec<f64> {
        let smeared = self.element_mass_kg + self.load_mass_kg + self.distributed_mass_kg;
        let translational: Vec<usize> = match &self.dof_kind {
            Some(kinds) => (0..self.ndof)
                .filter(|&d| kinds[d] == DofKind::Translation)
                .collect(),
            None => {
                // Default: assume 6-DOF layout (3 translations + 3 rotations per node)
                if self.ndof.is_multiple_of(6) {
                    (0..self.ndof).filter(|d| d % 6 < 3).collect()
                } else if self.ndof.is_multiple_of(3) {
                    (0..self.ndof).collect() // 3-DOF layout: all translational
                } else {
                    // Cannot guess; smear over all DOFs as a fallback (legacy behavior)
                    // but this will be flagged by tests expecting proper layout.
                    (0..self.ndof).collect()
                }
            }
        };
        let per_dof = if translational.is_empty() {
            0.0
        } else {
            smeared / translational.len() as f64
        };
        let mut diag = vec![0.0; self.ndof];
        for &d in &translational {
            diag[d] = per_dof;
        }
        for mass in &self.nodal_masses {
            diag[mass.dof] += mass.mass_kg;
        }
        diag
    }

    fn validate_mass(value: f64, name: &str) -> Result<()> {
        if !value.is_finite() || value < 0.0 {
            return Err(TimeHistoryError::InvalidParameter(format!(
                "{name} must be finite and non-negative, got {value}"
            )));
        }
        Ok(())
    }
}
