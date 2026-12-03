/**
 * Translatable entitlements copy — the deliverable summary + ROI framing for
 * each feature, as Lingui `t` literals so the extractor harvests every msgid.
 *
 * The structured registry (plan / clause / metric key) lives in `catalog.ts`;
 * this module is the human-facing render layer that stays in sync with it.
 * Component callers must invoke `useLingui()` so the strings re-render on a
 * locale switch (AGENTS.md §2.4).
 */

import { t } from "@lingui/core/macro";
import type { FeatureId, PlanTierId } from "./feature";
import type { FeatureMetricKey } from "./catalog";

/** The concrete engineering deliverable unlocked for this feature. */
export function featureDeliverable(id: FeatureId): string {
  switch (id) {
    case "note_signable_export":
      return t`Audit-ready A4 vector PDF + Word .docx with a SHA-256 verification stamp and no watermark`;
    case "custom_firm_branding":
      return t`Firm logo, title block and engineer stamp pre-filled on every calculation note`;
    case "bim_interop_pro":
      return t`IFC4 + SAF structural export for BIM coordination`;
    case "connections_ec3":
      return t`EN 1993-1-8 bolted joints, end-plates, base-plates and gussets/splices`;
    case "second_order_p_delta":
      return t`Geometric nonlinear P-Δ and pushover analysis`;
    case "dynamics_seismic_ec8":
      return t`Modal response spectrum (CQC/SRSS) and Newmark time-history per EN 1998`;
    case "fire_design_ec3":
      return t`R30–R120 fire design per EN 1993-1-2`;
    case "geotech_foundations_ec7":
      return t`Footings with bearing, sliding and settlement per EN 1997-1 / EC2`;
    case "section_optimizer":
      return t`Multi-criteria automated section optimization`;
    case "shared_firm_libraries":
      return t`Locked company material, section and anchor packs with engineer sign-off`;
  }
}

/** The ROI framing the upgrade drawer surfaces for this feature. */
export function featureRoi(id: FeatureId): string {
  switch (id) {
    case "note_signable_export":
      return t`Save about 3 hours per calculation note — generate audit-ready deliverables in one click`;
    case "custom_firm_branding":
      return t`Ship client-ready notes with your firm's identity, no manual cartouche`;
    case "bim_interop_pro":
      return t`Hand structural results to the BIM coordinator without a rebuild`;
    case "connections_ec3":
      return t`Detail and verify every joint without a standalone connection tool`;
    case "second_order_p_delta":
      return t`Capture second-order effects the linear solver misses`;
    case "dynamics_seismic_ec8":
      return t`Run seismic design inside the same model, no separate dynamics suite`;
    case "fire_design_ec3":
      return t`Prove fire resistance without a dedicated fire tool`;
    case "geotech_foundations_ec7":
      return t`Size footings and check stability in the same workflow`;
    case "section_optimizer":
      return t`Let the optimizer propose lighter, code-compliant sections`;
    case "shared_firm_libraries":
      return t`Keep every engineer on the firm's approved materials and anchors`;
  }
}

/** The live-model metric label rendered in the contextual drawer. */
export function metricLabel(key: FeatureMetricKey, value: number): string {
  switch (key) {
    case "pdf_pages":
      return t`${value}-page A4 calculation note ready`;
    case "members":
      return t`${value} members in the active model`;
    case "joints":
      return t`${value} bolted joints in the active model`;
    case "footings":
      return t`${value} footings in the active model`;
    case "modes":
      return t`${value} modes extracted`;
    case "sections":
      return t`${value} sections candidate for optimization`;
    case "none":
      return t`Active model ready`;
  }
}

/** Sentence-case plan label (DESIGN.md §1 — no ALL-CAPS eyebrow kickers). */
export function planLabel(plan: PlanTierId): string {
  switch (plan) {
    case "community":
      return t`Community`;
    case "pro":
      return t`Pro`;
    case "team":
      return t`Team`;
    case "enterprise_api":
      return t`Enterprise API`;
  }
}
