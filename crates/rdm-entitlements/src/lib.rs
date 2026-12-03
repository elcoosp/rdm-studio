//! Capability-based entitlements — the canonical single source of truth for
//! what an application install may do (Open-Core Entitlements milestone).
//!
//! This crate is **deliberately pure data + logic**: it knows the
//! [`PlanTier`] → [`Feature`] matrix, the offline [`LicenseClaims`] carried by
//! a signed key, the [`Entitlements`] resolution (with the 7-day offline grace
//! window), and the structured [`LicenseRequiredError`] a gated endpoint
//! returns. It contains **zero** signature cryptography and **zero** physics —
//! `rdm-desktop-core::license` verifies the Ed25519 signature and constructs
//! [`LicenseClaims`]; `rdm-api` guards Pro endpoints via
//! [`Entitlements::require`]. Keeping the model here lets both consumers share
//! one definition without a dependency cycle (`rdm-desktop-core` depends on
//! `rdm-api`, so the entitlements model cannot live there).
//!
//! ## Open-Core boundary
//!
//! [`PlanTier::Community`] grants **full RDM 7 open-core parity** — the entire
//! solver, Eurocode 3 checks, CAD I/O and the standalone viewer — with **zero
//! artificial crippleware**. Paid tiers unlock high-value *deliverables* and
//! advanced *design modules* listed in [`Feature`], never the core engine.

// M22-audit R1 carve-out: `unwrap`/`expect`/`panic` are denied in lib code;
// the test module may still use them (mirrors every WASM-reachable crate).
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
// The entitlements model serializes for the desktop IPC bridge; pedantic
// `missing_errors_doc` is satisfied by the structured error returns below.
#![allow(clippy::missing_errors_doc)]

use serde::{Deserialize, Serialize};

/// Seconds in a day — a calendrical constant (not a physics coefficient),
/// named so the grace-window arithmetic reads as days.
pub const SECONDS_PER_DAY: i64 = 86_400;

/// Offline grace window (A3-H6 + Open-Core Entitlements): a subscription that
/// just lapsed keeps its paid entitlements for this many days so an air-gapped
/// machine on a delayed renewal never loses a deliverable mid-project.
pub const GRACE_PERIOD_DAYS: i64 = 7;

/// A high-value deliverable or advanced design module a plan may unlock.
///
/// The snake_case wire ids are stable across the Rust engine, the TypeScript
/// mirror (`apps/web/src/entitlements/feature.ts`) and the v2 licence key
/// payload — never rename a variant, only add one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    /// Takumi vector PDF A4 + Word `.docx` + SHA-256 verification stamp,
    /// watermark removed (Pro).
    NoteSignableExport,
    /// Firm logo, title block and engineer stamp on every note (Pro).
    CustomFirmBranding,
    /// IFC4 & SAF structural export (Pro).
    BimInteropPro,
    /// Bolted joints, end-plates, base-plates, gussets/splices EN 1993-1-8 (Pro).
    ConnectionsEc3,
    /// Geometric nonlinear P-Δ & pushover (Pro).
    SecondOrderPDelta,
    /// Modal response spectrum CQC/SRSS & Newmark time-history EN 1998 (Pro).
    DynamicsSeismicEc8,
    /// R30–R120 fire design EN 1993-1-2 (Pro).
    FireDesignEc3,
    /// Footings & bearing/sliding/settlement EN 1997-1 / EC2 (Pro).
    GeotechFoundationsEc7,
    /// Multi-criteria automated section optimization (Pro).
    SectionOptimizer,
    /// Locked company material/section/anchor packs with engineer sign-off
    /// metadata (Team).
    SharedFirmLibraries,
}

impl Feature {
    /// Every feature, in catalog order (drives the TS mirror + tests).
    #[must_use]
    pub fn all() -> &'static [Feature] {
        &[
            Feature::NoteSignableExport,
            Feature::CustomFirmBranding,
            Feature::BimInteropPro,
            Feature::ConnectionsEc3,
            Feature::SecondOrderPDelta,
            Feature::DynamicsSeismicEc8,
            Feature::FireDesignEc3,
            Feature::GeotechFoundationsEc7,
            Feature::SectionOptimizer,
            Feature::SharedFirmLibraries,
        ]
    }

    /// Stable snake_case wire id (the value that travels in the v2 key payload
    /// and the IPC bridge).
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Feature::NoteSignableExport => "note_signable_export",
            Feature::CustomFirmBranding => "custom_firm_branding",
            Feature::BimInteropPro => "bim_interop_pro",
            Feature::ConnectionsEc3 => "connections_ec3",
            Feature::SecondOrderPDelta => "second_order_p_delta",
            Feature::DynamicsSeismicEc8 => "dynamics_seismic_ec8",
            Feature::FireDesignEc3 => "fire_design_ec3",
            Feature::GeotechFoundationsEc7 => "geotech_foundations_ec7",
            Feature::SectionOptimizer => "section_optimizer",
            Feature::SharedFirmLibraries => "shared_firm_libraries",
        }
    }

    /// Parses a wire id back to the variant (`None` for an unknown id so the
    /// verifier maps it to a typed `BadPayload` instead of panicking).
    #[must_use]
    pub fn from_id(id: &str) -> Option<Feature> {
        Feature::all()
            .iter()
            .copied()
            .find(|feature| feature.as_str() == id)
    }

    /// The lowest plan that grants this feature — the `required_plan` a gated
    /// endpoint surfaces when the feature is missing.
    #[must_use]
    pub fn min_required_plan(self) -> PlanTier {
        match self {
            // SharedFirmLibraries is the single Team-only feature.
            Feature::SharedFirmLibraries => PlanTier::Team,
            // Every other feature ships with Pro.
            Feature::NoteSignableExport
            | Feature::CustomFirmBranding
            | Feature::BimInteropPro
            | Feature::ConnectionsEc3
            | Feature::SecondOrderPDelta
            | Feature::DynamicsSeismicEc8
            | Feature::FireDesignEc3
            | Feature::GeotechFoundationsEc7
            | Feature::SectionOptimizer => PlanTier::Pro,
        }
    }
}

impl std::fmt::Display for Feature {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A subscription tier. [`PlanTier::Community`] is the open-core floor (€0,
/// full RDM 7 engine parity); the paid tiers unlock the [`Feature`] matrix
/// above. `PartialOrd`/`Ord` follow the marketing ordering
/// (`Community < Pro < Team < EnterpriseApi`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanTier {
    /// €0 — full open-core engine parity, zero crippleware.
    Community,
    /// €79/mo or €790/yr — independent engineer / freelance BET.
    Pro,
    /// €249/mo (3 seats) + €59/seat — design office / BET.
    Team,
    /// Custom (€990–€2 500/mo) — fabricators & configurators; self-hosted
    /// headless `rdm-api` licence.
    EnterpriseApi,
}

impl PlanTier {
    /// Stable snake_case wire id.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            PlanTier::Community => "community",
            PlanTier::Pro => "pro",
            PlanTier::Team => "team",
            PlanTier::EnterpriseApi => "enterprise_api",
        }
    }

    /// Parses a wire id (`None` for an unknown id).
    #[must_use]
    pub fn from_id(id: &str) -> Option<PlanTier> {
        match id {
            "community" => Some(PlanTier::Community),
            "pro" => Some(PlanTier::Pro),
            "team" => Some(PlanTier::Team),
            "enterprise_api" => Some(PlanTier::EnterpriseApi),
            _ => None,
        }
    }

    /// The features granted to this plan (the capability matrix). `extra`
    /// features on a licence are additive on top of this set.
    #[must_use]
    pub fn features(self) -> &'static [Feature] {
        match self {
            // Open-core floor: the engine is free; no paid deliverable unlocks.
            PlanTier::Community => &[],
            PlanTier::Pro => &[
                Feature::NoteSignableExport,
                Feature::CustomFirmBranding,
                Feature::BimInteropPro,
                Feature::ConnectionsEc3,
                Feature::SecondOrderPDelta,
                Feature::DynamicsSeismicEc8,
                Feature::FireDesignEc3,
                Feature::GeotechFoundationsEc7,
                Feature::SectionOptimizer,
            ],
            // Team is Pro + the shared firm libraries; Enterprise includes
            // every Team feature plus the headless API licence (the plan
            // itself, not a feature variant).
            PlanTier::Team | PlanTier::EnterpriseApi => &[
                Feature::NoteSignableExport,
                Feature::CustomFirmBranding,
                Feature::BimInteropPro,
                Feature::ConnectionsEc3,
                Feature::SecondOrderPDelta,
                Feature::DynamicsSeismicEc8,
                Feature::FireDesignEc3,
                Feature::GeotechFoundationsEc7,
                Feature::SectionOptimizer,
                Feature::SharedFirmLibraries,
            ],
        }
    }

    /// Whether this plan grants `feature` from its own matrix.
    #[must_use]
    pub fn includes(self, feature: Feature) -> bool {
        self.features().contains(&feature)
    }

    /// Monthly price in whole euros (`None` for "custom" Enterprise pricing).
    /// Canonical pricing source mirrored by the TS catalog + Stripe checkout.
    #[must_use]
    pub fn monthly_price_eur(self) -> Option<u32> {
        match self {
            PlanTier::Community => Some(0),
            PlanTier::Pro => Some(79),
            PlanTier::Team => Some(249),
            PlanTier::EnterpriseApi => None,
        }
    }

    /// Annual price in whole euros (`None` for "custom" Enterprise pricing).
    /// Pro annual is 10× monthly (2 months free).
    #[must_use]
    pub fn annual_price_eur(self) -> Option<u32> {
        match self {
            PlanTier::Community => Some(0),
            PlanTier::Pro => Some(790),
            PlanTier::Team | PlanTier::EnterpriseApi => None,
        }
    }
}

impl std::fmt::Display for PlanTier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Claims carried by a signed v2 licence key (the multi-tier successor to the
/// legacy `RDM-PRO` pipe key). The verifier (`rdm-desktop-core::license`) fills
/// this from the verified payload; the UI reads it through [`Entitlements`].
///
/// `grace_period` is fixed at [`GRACE_PERIOD_DAYS`] (7 days) — it is carried on
/// the claims so a future offline policy change is a single constant, not a
/// scattered literal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicenseClaims {
    /// Granted plan tier.
    pub plan: PlanTier,
    /// Additive features on top of `plan` (demo grants, a la-carte top-ups).
    #[serde(default)]
    pub extra_features: Vec<Feature>,
    /// Issuance time (UNIX epoch seconds).
    pub issued_at: i64,
    /// Expiry time (UNIX epoch seconds) — paid entitlements lapse after
    /// `expires_at + GRACE_PERIOD_DAYS`.
    pub expires_at: i64,
    /// Seat count (informational in the local-first model).
    #[serde(default = "default_seats")]
    pub seats: u32,
    /// Firm display name (pre-fills the note title block when set).
    #[serde(default)]
    pub firm_name: Option<String>,
    /// Offline grace window in days (fixed at [`GRACE_PERIOD_DAYS`]).
    #[serde(default = "default_grace_period")]
    pub grace_period_days: i64,
}

fn default_seats() -> u32 {
    1
}

fn default_grace_period() -> i64 {
    GRACE_PERIOD_DAYS
}

impl LicenseClaims {
    /// The grace-window end, in epoch seconds (`expires_at + grace * day`).
    #[must_use]
    pub fn grace_ends_at(&self) -> i64 {
        self.expires_at
            .saturating_add(self.grace_period_days.saturating_mul(SECONDS_PER_DAY))
    }
}

/// The resolved entitlements of an install — the read model the UI and the API
/// gate consult. Built from [`LicenseClaims`] (or [`Entitlements::community`]
/// for an unlicensed install) at a caller-supplied `now` so tests stay
/// deterministic and the app never depends on a wall-clock provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entitlements {
    plan: PlanTier,
    extra_features: Vec<Feature>,
    seats: u32,
    firm_name: Option<String>,
    /// Epoch second at which paid entitlements fully lapse (grace end).
    grace_ends_at: i64,
    /// `true` while `now` is past `expires_at` but inside the grace window.
    is_grace_period: bool,
    /// Whole days until paid entitlements lapse (0 once fully lapsed).
    days_remaining: i64,
    /// `false` once the grace window has elapsed (paid entitlements gone).
    active: bool,
}

impl Entitlements {
    /// The open-core floor: full engine parity, zero paid features, never
    /// expires, never in grace.
    #[must_use]
    pub fn community() -> Self {
        Self {
            plan: PlanTier::Community,
            extra_features: Vec::new(),
            seats: 1,
            firm_name: None,
            grace_ends_at: i64::MAX,
            is_grace_period: false,
            days_remaining: i64::MAX,
            active: true,
        }
    }

    /// Resolves entitlements from verified claims at `now_epoch`.
    ///
    /// Paid entitlements hold while `now <= grace_ends_at`; inside the grace
    /// window (`expires_at < now <= grace_ends_at`) they still hold but
    /// [`Self::is_grace_period`] is `true`; past the window the install
    /// collapses to the open-core floor.
    #[must_use]
    pub fn from_claims(claims: &LicenseClaims, now_epoch: i64) -> Self {
        let grace_ends_at = claims.grace_ends_at();
        let (is_grace_period, days_remaining, active) = if now_epoch <= claims.expires_at {
            (false, days_until(claims.expires_at, now_epoch), true)
        } else if now_epoch <= grace_ends_at {
            (true, days_until(grace_ends_at, now_epoch), true)
        } else {
            // Grace elapsed: paid entitlements are gone (Community floor).
            (false, 0, false)
        };
        if active {
            Self {
                plan: claims.plan,
                extra_features: claims.extra_features.clone(),
                seats: claims.seats,
                firm_name: claims.firm_name.clone(),
                grace_ends_at,
                is_grace_period,
                days_remaining,
                active,
            }
        } else {
            // Lapsed installs collapse to Community (seats/firm forgotten).
            Self {
                plan: PlanTier::Community,
                extra_features: Vec::new(),
                seats: 1,
                firm_name: None,
                grace_ends_at,
                is_grace_period,
                days_remaining,
                active: false,
            }
        }
    }

    /// The active plan tier (`Community` once a paid licence has lapsed past
    /// grace).
    #[must_use]
    pub fn plan(&self) -> PlanTier {
        self.plan
    }

    /// Whether paid entitlements currently hold (always `true` for Community).
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// `true` while inside the 7-day offline grace window.
    #[must_use]
    pub fn is_grace_period(&self) -> bool {
        self.is_grace_period
    }

    /// Whole days until paid entitlements lapse (0 once lapsed; `i64::MAX` for
    /// the never-expiring Community floor).
    #[must_use]
    pub fn days_remaining(&self) -> i64 {
        self.days_remaining
    }

    /// Seat count carried by the licence (1 for Community / lapsed).
    #[must_use]
    pub fn seats(&self) -> u32 {
        self.seats
    }

    /// Firm display name (pre-fills the note title block; `None` for
    /// Community / lapsed).
    #[must_use]
    pub fn firm_name(&self) -> Option<&str> {
        self.firm_name.as_deref()
    }

    /// Whether `feature` is granted by the active plan matrix or an additive
    /// `extra_features` grant. Returns `false` for paid features once the
    /// licence has lapsed past grace.
    #[must_use]
    pub fn allows(&self, feature: Feature) -> bool {
        self.active && (self.plan.includes(feature) || self.extra_features.contains(&feature))
    }

    /// Declarative gate: returns `Ok(())` when `feature` is granted, otherwise
    /// the structured [`LicenseRequiredError`] a Pro endpoint surfaces (and
    /// `rdm-api` maps to `ApiFaultKind::LicenseRequired`).
    ///
    /// # Errors
    ///
    /// Returns [`LicenseRequiredError`] when the feature is not granted by the
    /// active plan or an additive grant.
    pub fn require(&self, feature: Feature) -> Result<(), LicenseRequiredError> {
        if self.allows(feature) {
            Ok(())
        } else {
            Err(LicenseRequiredError {
                feature,
                required_plan: feature.min_required_plan(),
            })
        }
    }
}

/// Whole days from `now` until `target` (rounded up so a 1-second remainder
/// reads as 1 day, matching the UI countdown). Returns 0 when `target <= now`.
fn days_until(target: i64, now: i64) -> i64 {
    let remaining = target - now;
    if remaining <= 0 {
        0
    } else {
        // Stable ceiling division (i64::div_ceil is still unstable behind
        // `int_roundings`); `remaining` is positive here so no overflow.
        (remaining + SECONDS_PER_DAY - 1) / SECONDS_PER_DAY
    }
}

/// Structured entitlement failure carried by `Entitlements::require` and mapped
/// to `ApiFaultKind::LicenseRequired` at the API boundary.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[error("feature {feature} requires plan {required_plan}")]
pub struct LicenseRequiredError {
    /// The feature the caller tried to use.
    pub feature: Feature,
    /// The lowest plan that grants it (the upgrade target the UI surfaces).
    pub required_plan: PlanTier,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pro_claims(now: i64, ttl_days: i64) -> LicenseClaims {
        LicenseClaims {
            plan: PlanTier::Pro,
            extra_features: Vec::new(),
            issued_at: now,
            expires_at: now + ttl_days * SECONDS_PER_DAY,
            seats: 1,
            firm_name: Some("BET Structure SA".to_owned()),
            grace_period_days: GRACE_PERIOD_DAYS,
        }
    }

    #[test]
    fn community_grants_no_paid_feature_and_never_expires() {
        let ent = Entitlements::community();
        assert_eq!(ent.plan(), PlanTier::Community);
        assert!(ent.is_active());
        assert!(!ent.is_grace_period());
        assert_eq!(ent.days_remaining(), i64::MAX);
        for feature in Feature::all() {
            assert!(!ent.allows(*feature), "{feature:?} should be gated");
            assert!(ent.require(*feature).is_err());
        }
    }

    #[test]
    fn pro_claims_unlock_pro_matrix_not_team_feature() {
        let now = 1_700_000_000;
        let ent = Entitlements::from_claims(&pro_claims(now, 35), now);
        assert_eq!(ent.plan(), PlanTier::Pro);
        assert!(ent.is_active());
        assert!(!ent.is_grace_period());
        // Every Pro feature is granted...
        assert!(ent.allows(Feature::NoteSignableExport));
        assert!(ent.allows(Feature::ConnectionsEc3));
        assert!(ent.allows(Feature::GeotechFoundationsEc7));
        // ...but the Team-only feature is gated.
        assert!(!ent.allows(Feature::SharedFirmLibraries));
        assert_eq!(
            ent.require(Feature::SharedFirmLibraries),
            Err(LicenseRequiredError {
                feature: Feature::SharedFirmLibraries,
                required_plan: PlanTier::Team,
            })
        );
    }

    #[test]
    fn extra_features_are_additive_on_top_of_plan() {
        let now = 1_700_000_000;
        // A Community licence with an a-la-carte Pro feature grant.
        let claims = LicenseClaims {
            plan: PlanTier::Community,
            extra_features: vec![Feature::NoteSignableExport],
            issued_at: now,
            expires_at: now + 35 * SECONDS_PER_DAY,
            seats: 1,
            firm_name: None,
            grace_period_days: GRACE_PERIOD_DAYS,
        };
        let ent = Entitlements::from_claims(&claims, now);
        assert!(ent.allows(Feature::NoteSignableExport));
        // Other Pro features stay gated.
        assert!(!ent.allows(Feature::ConnectionsEc3));
    }

    #[test]
    fn grace_window_holds_entitlements_then_collapses_to_community() {
        let now = 1_700_000_000;
        let claims = pro_claims(now, 35);
        let expiry = claims.expires_at;
        // Before expiry: active, not in grace, ~35 days remaining.
        let active = Entitlements::from_claims(&claims, expiry - 1);
        assert!(active.is_active());
        assert!(!active.is_grace_period());
        assert_eq!(active.days_remaining(), 1);
        assert!(active.allows(Feature::NoteSignableExport));
        // Inside the 7-day grace window: still active, in grace, ≤7 days.
        let in_grace = Entitlements::from_claims(&claims, expiry + SECONDS_PER_DAY);
        assert!(in_grace.is_active());
        assert!(in_grace.is_grace_period());
        assert!(in_grace.allows(Feature::NoteSignableExport));
        assert!(in_grace.days_remaining() > 0 && in_grace.days_remaining() <= GRACE_PERIOD_DAYS);
        // Past the grace window: collapses to Community.
        let lapsed = Entitlements::from_claims(&claims, claims.grace_ends_at() + 1);
        assert!(!lapsed.is_active());
        assert_eq!(lapsed.plan(), PlanTier::Community);
        assert!(!lapsed.allows(Feature::NoteSignableExport));
        assert_eq!(lapsed.days_remaining(), 0);
    }

    #[test]
    fn feature_wire_ids_round_trip_and_are_stable() {
        for feature in Feature::all() {
            let id = feature.as_str();
            assert_eq!(Feature::from_id(id), Some(*feature), "{id} round-trip");
            assert!(feature.min_required_plan().features().contains(feature));
        }
        assert!(Feature::from_id("no_such_feature").is_none());
    }

    #[test]
    fn plan_wire_ids_round_trip_and_matrix_is_monotonic() {
        for plan in [
            PlanTier::Community,
            PlanTier::Pro,
            PlanTier::Team,
            PlanTier::EnterpriseApi,
        ] {
            assert_eq!(PlanTier::from_id(plan.as_str()), Some(plan));
        }
        assert!(PlanTier::from_id("no_such_plan").is_none());
        // Team and Enterprise are supersets of Pro.
        for feature in PlanTier::Pro.features() {
            assert!(PlanTier::Team.includes(*feature));
            assert!(PlanTier::EnterpriseApi.includes(*feature));
            assert!(!PlanTier::Community.includes(*feature));
        }
        // SharedFirmLibraries is Team/Enterprise only.
        assert!(!PlanTier::Pro.includes(Feature::SharedFirmLibraries));
        assert!(PlanTier::Team.includes(Feature::SharedFirmLibraries));
        assert!(PlanTier::EnterpriseApi.includes(Feature::SharedFirmLibraries));
    }

    #[test]
    fn canonical_pricing_is_single_source() {
        assert_eq!(PlanTier::Community.monthly_price_eur(), Some(0));
        assert_eq!(PlanTier::Pro.monthly_price_eur(), Some(79));
        assert_eq!(PlanTier::Pro.annual_price_eur(), Some(790));
        assert_eq!(PlanTier::Team.monthly_price_eur(), Some(249));
        assert_eq!(PlanTier::EnterpriseApi.monthly_price_eur(), None);
        // Pro annual = 10× monthly (2 months free).
        assert_eq!(
            PlanTier::Pro.annual_price_eur(),
            PlanTier::Pro.monthly_price_eur().map(|m| m * 10)
        );
    }

    #[test]
    fn claims_serialize_and_grace_ends_at_is_expires_plus_seven_days() {
        let now = 1_700_000_000;
        let claims = pro_claims(now, 35);
        let json = serde_json::to_string(&claims).expect("serialize claims");
        let back: LicenseClaims = serde_json::from_str(&json).expect("deserialize claims");
        assert_eq!(back, claims);
        assert_eq!(
            claims.grace_ends_at(),
            claims.expires_at + GRACE_PERIOD_DAYS * SECONDS_PER_DAY
        );
    }

    #[test]
    fn days_until_rounds_up_one_second_to_one_day() {
        assert_eq!(days_until(100, 0), 1);
        assert_eq!(days_until(SECONDS_PER_DAY, 0), 1);
        assert_eq!(days_until(SECONDS_PER_DAY + 1, 0), 2);
        assert_eq!(days_until(0, 100), 0);
    }
}
