/**
 * M17.19 — web mirror of the engine error catalogue
 * (`crates/rdm-solver/src/error_catalogue.rs`, JSON snapshot
 * `crates/rdm-solver/data/error_kinds.json`).
 *
 * Every `SolveFault.kind` crossing the WASM boundary maps to a
 * plain-language title + a "what to do" line, FR and EN. The vitest suite
 * (`errorCatalogue.test.ts`) reads the committed JSON and fails when either
 * side drifts, so a new engine error cannot ship unmapped.
 */

export interface ErrorGuide {
  /** Machine-readable fault kind (the `SolveFault.kind` string). */
  kind: string;
  /** French plain-language title. */
  titleFr: string;
  /** English plain-language title. */
  titleEn: string;
  /** French "what to do" line. */
  actionFr: string;
  /** English "what to do" line. */
  actionEn: string;
}

/** Full catalogue — must stay in lockstep with the Rust `CATALOGUE`. */
export const ERROR_GUIDES: readonly ErrorGuide[] = [
  {
    kind: "invalid_model",
    titleFr: "Modèle invalide",
    titleEn: "Invalid model",
    actionFr:
      "Ouvrez la liste des diagnostics : corrigez les nœuds, sections ou matériaux signalés, puis recalculez.",
    actionEn:
      "Open the diagnostics list: fix the flagged nodes, sections or materials, then solve again.",
  },
  {
    kind: "invalid_payload",
    titleFr: "Fichier illisible",
    titleEn: "Unreadable file",
    actionFr:
      "Le JSON du projet est mal formé ou d'une version inconnue : réenregistrez depuis l'éditeur ou réimportez le fichier d'origine.",
    actionEn:
      "The project JSON is malformed or from an unknown version: re-save from the editor or re-import the original file.",
  },
  {
    kind: "mechanism",
    titleFr: "Mécanisme instable",
    titleEn: "Unstable mechanism",
    actionFr:
      "Une partie de la structure peut bouger sans résistance : ajoutez un appui, libérez moins de rotations ou rigidifiez un nœud (verrouillez Rx sur les portiques colinéaires en X).",
    actionEn:
      "Part of the structure can move freely: add a support, release fewer rotations or stiffen a joint (lock Rx on collinear X-axis portal frames).",
  },
  {
    kind: "load",
    titleFr: "Erreur d'assemblage des charges",
    titleEn: "Load assembly error",
    actionFr:
      "Une charge référence un élément inexistant ou dégénéré : vérifiez les identifiants de poutres et les longueurs nulles dans l'onglet Charges.",
    actionEn:
      "A load references a missing or degenerate element: check beam ids and zero-length members in the Loads tab.",
  },
  {
    kind: "sparse",
    titleFr: "Erreur matricielle interne",
    titleEn: "Internal matrix error",
    actionFr:
      "La factorisation a échoué sur une matrice quasi-singulière : vérifiez les ressorts très raides ou appuis sur inclined, puis recalculez.",
    actionEn:
      "Factorization failed on a near-singular matrix: check very stiff springs or inclined supports, then solve again.",
  },
  {
    kind: "surface",
    titleFr: "Surface invalide",
    titleEn: "Invalid surface",
    actionFr:
      "Le contour ou le chargement de la surface est dégénéré : vérifiez les points du contour (non colinéaires) et l'épaisseur.",
    actionEn:
      "The surface contour or loading is degenerate: check the contour points (non-collinear) and the thickness.",
  },
  {
    kind: "cancelled",
    titleFr: "Calcul annulé",
    titleEn: "Solve cancelled",
    actionFr:
      "Le calcul a été interrompu (changement de modèle ou annulation manuelle) : relancez le calcul si nécessaire.",
    actionEn:
      "The solve was interrupted (model change or manual cancel): run the solve again if needed.",
  },
  {
    kind: "internal",
    titleFr: "Erreur interne",
    titleEn: "Internal error",
    actionFr:
      "Une erreur inattendue s'est produite : rechargez la page, puis exportez le projet (.rdm) et signalez le cas si elle persiste.",
    actionEn:
      "An unexpected error occurred: reload the page, then export the project (.rdm) and report the case if it persists.",
  },
] as const;

const BY_KIND: ReadonlyMap<string, ErrorGuide> = new Map(
  ERROR_GUIDES.map((guide) => [guide.kind, guide]),
);

/** Looks up the guide for one machine kind; `undefined` when unmapped. */
export function guideForKind(kind: string): ErrorGuide | undefined {
  return BY_KIND.get(kind);
}

/**
 * Locale-aware lookup with the `internal` fallback — a fault can never
 * render as a blank card, even if a future engine kind is not yet mapped.
 */
export function guideForFault(kind: string, _locale: string): ErrorGuide {
  return BY_KIND.get(kind) ?? ({ ...BY_KIND.get("internal")!, kind } as ErrorGuide);
}

/** Renders the French or English text of a guide for the given locale. */
export function guideText(guide: ErrorGuide, locale: string): { title: string; action: string } {
  const fr = locale.toLowerCase().startsWith("fr");
  return fr
    ? { title: guide.titleFr, action: guide.actionFr }
    : { title: guide.titleEn, action: guide.actionEn };
}
