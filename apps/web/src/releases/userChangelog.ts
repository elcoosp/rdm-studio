/**
 * M13.1 — User-facing `Nouveautés` changelog (single source of truth).
 *
 * Every string is a `@lingui/core/macro` `msg` descriptor: zero parallel
 * `{ fr, en }` dictionaries — all copy flows through `i18n:extract` &
 * `i18n:compile` across `fr, en, es, de, pt_BR` (AGENTS.md §6 step 6).
 * Release metadata (dates, shas, URLs, illustrations) comes from the
 * GENERATED `releaseMeta.generated.ts` (brand-studio sync), keyed by
 * version here.
 */
import { msg } from "@lingui/core/macro";
import type { MessageDescriptor } from "@lingui/core";
import { RELEASE_META } from "./releaseMeta.generated";
import webPkg from "../../package.json" with { type: "json" };

/** The five releases surfaced in the `Nouveautés` timeline (newest first). */
export type ReleaseVersion =
  | "v3.4.0"
  | "v3.3.0"
  | "v3.0.0"
  | "v2.8.0"
  | "v2.7.0"
  | "v2.6.0"
  | "v2.5.0"
  | "v2.4.0"
  | "v2.3.0"
  | "v2.2.0"
  | "v2.1.2"
  | "v2.1.1"
  | "v2.1.0"
  | "v2.0.1"
  | "v2.0.0"
  | "v1.9.0"
  | "v1.7.0"
  | "v1.6.0"
  | "v1.5.0"
  | "v1.4.0"
  | "v1.3.0"
  | "v1.1.0"
  | "v1.0.0";

/** One spotlight-tour target: a route to open + the DOM selector to wait for. */
export interface TourStop {
  route: string;
  search?: Record<string, string | number>;
  event?: string;
  clickSelector?: string;
  selector: string;
  selector2: string;
}

/** One 2×2 feature card of a release hero. */
export interface UserFeatureCard {
  /** Engineering icon key (rendered by `EngineeringIcon`). */
  icon: "frame" | "support" | "load" | "results" | "report" | "play";
  /** Step pill (`Étape 1` … `Étape 5`, or `Outil`). */
  step: MessageDescriptor;
  /** Eurocode / norm badge (raw technical text, locale-independent). */
  standard: string;
  title: MessageDescriptor;
  /** Two-line summary. */
  summary: MessageDescriptor;
  /** `Voir dans l'interface →` navigation + 2-step spotlight tour. */
  stop: TourStop;
  tour: [
    { title: MessageDescriptor; text: MessageDescriptor },
    { title: MessageDescriptor; text: MessageDescriptor },
  ];
}

export interface UserReleaseEntry {
  version: ReleaseVersion;
  title: MessageDescriptor;
  cards: UserFeatureCard[];
}

/** The header `⌘K` palette entry + spotlight fallback target. */
export const COMMAND_PALETTE_SELECTOR = "#rdm-cmdk";

export const USER_CHANGELOG: Record<ReleaseVersion, UserReleaseEntry> = {
  "v3.4.0": {
    version: "v3.4.0",
    title: msg`Durcissement M23 — porte anti-slop physique, mutation & fuzz`,
    cards: [
      {
        icon: "results",
        step: msg`Étape 1`,
        standard: "AGENTS.md §2B R1–R9",
        title: msg`Porte anti-slop physique durcie`,
        summary: msg`Le walker AST rdm-lint-physics applique désormais le périmètre R2 d'AGENTS.md (crates/*/src), détecte les panics en lib WASM-reachable (R5) et les constantes Eurocode dupliquées dans l'UI (R9). Budget 3034 → 2414.`,
        stop: {
          route: "/report",
          selector: '[data-testid="bet-note-studio"]',
          selector2: '[data-testid="note-chapter-list"]',
        },
        tour: [
          {
            title: msg`Triple contrôle mécanique`,
            text: msg`R2 (littéraux magiques), R5 (panics en lib) et R9 (constantes Eurocode dans l'UI) sont désormais des portes CI bloquantes.`,
          },
          {
            title: msg`Provenance oracle systématique`,
            text: msg`Chaque test physique porte un commentaire oracle citant sa source externe (Chopra, Bathe, Eurocode, NAFEMS).`,
          },
        ],
      },
    ],
  },
  "v3.3.0": {
    version: "v3.3.0",
    title: msg`Pack charpente métallique — atelier, hall complet & fabrication`,
    cards: [
      {
        icon: "frame",
        step: msg`Étape 1`,
        standard: "EN 1993-1-1 · EN 1090-2",
        title: msg`Atelier charpente & hall industriel complet`,
        summary: msg`Arbre des familles (poteaux, traverses, pannes, contreventements), hall industrial one-click, classes EXC/corrosivité et coût opt-in.`,
        stop: {
          route: "/geometry",
          clickSelector: '[data-testid="open-complete-hall"]',
          selector: '[data-testid="charpente-workbench"]',
          selector2: '[data-testid="complete-hall-modal"]',
        },
        tour: [
          {
            title: msg`Arbre des familles charpente`,
            text: msg`Poteaux, traverses, pannes et contreventements sont classés automatiquement depuis le modèle, avec sélection par lot.`,
          },
          {
            title: msg`Hall complet en un clic`,
            text: msg`Générez le squelette (portiques, sablières, contreventements, bases rotulées) prêt pour l'assistant climatique M14.`,
          },
        ],
      },
    ],
  },
  "v3.0.0": {
    version: "v3.0.0",
    title: msg`Graphe de calcul traçable, Note BET PDF/A & Application Desktop v3`,
    cards: [
      {
        icon: "results",
        step: msg`Étape 4`,
        standard: "rdm-trace · Why?",
        title: msg`Explorateur « Pourquoi ? » & graphe de calcul`,
        summary: msg`Cliquez sur n'importe quel résultat pour remonter la chaîne complète : entrées, formule MathML, clause et pack normatif.`,
        stop: {
          route: "/results",
          selector: '[data-testid="kpi-strip"]',
          selector2: '[data-testid="ec3-rail"]',
        },
        tour: [
          {
            title: msg`Chaîne de justification complète`,
            text: msg`Chaque vérification Eurocode relie la valeur affichée aux hypothèses, formules et clauses d'origine.`,
          },
          {
            title: msg`Audit de traçabilité G9`,
            text: msg`Aucune valeur non tracée ne peut être exportée dans la note de calcul.`,
          },
        ],
      },
      {
        icon: "report",
        step: msg`Étape 5`,
        standard: "PDF/A-2b · DOCX · Ed25519",
        title: msg`Note de calcul BET, indices de révision & visa`,
        summary: msg`Cartouche firme, chapitres métiers, diff automatique entre indices, export DOCX/PDF/A et signature Ed25519.`,
        stop: {
          route: "/report",
          selector: '[data-testid="bet-note-studio"]',
          selector2: '[data-testid="note-chapter-list"]',
        },
        tour: [
          {
            title: msg`Note structurée aux conventions BET`,
            text: msg`Sélectionnez un modèle métier, gelez les indices de révision et comparez automatiquement les évolutions.`,
          },
          {
            title: msg`Export DOCX/PDF/A & vérification d'intégrité`,
            text: msg`Signez le visa vérificateur par clé Ed25519 et contrôlez l'empreinte du modèle à tout moment.`,
          },
        ],
      },
      {
        icon: "play",
        step: msg`Desktop`,
        standard: "Tauri v2 · macOS · Win · Linux",
        title: msg`Application Desktop native & barre unifiée`,
        summary: msg`Enveloppe Tauri v2 avec barre de titre unifiée, ouverture native du dossier d'export et sauvegarde sans crash.`,
        stop: {
          route: "/geometry",
          selector: '[data-testid="cad-surface-tool"]',
          selector2: '[data-testid="orientation-triad-3d"]',
        },
        tour: [
          {
            title: msg`Exécution locale 100 % hors-ligne`,
            text: msg`Solveur Rust natif multi-cœurs et export direct vers votre système de fichiers sans cloud.`,
          },
          {
            title: msg`Ergonomie native macOS & Windows`,
            text: msg`Barre de titre intégrée et raccourcis clavier unifiés sur poste de travail.`,
          },
        ],
      },
      {
        icon: "frame",
        step: msg`Atelier`,
        standard: "@rdm-studio/ui · 3D",
        title: msg`Design System @rdm-studio/ui & scène 3D unifiée`,
        summary: msg`Modales flottantes portalisées, contrôles segmentés adaptatifs, cube d'orientation 3D recalibré et tokens sémantiques.`,
        stop: {
          route: "/geometry",
          selector: '[data-testid="orientation-triad-3d"]',
          selector2: '[data-testid="solve-button"]',
        },
        tour: [
          {
            title: msg`Primitives partagées Swiss Metrology`,
            text: msg`Chaque dialogue, champ numérique et barre d'onglets partage une architecture unique dans @rdm-studio/ui.`,
          },
          {
            title: msg`Navigation 3D fluide`,
            text: msg`Le cube d'orientation et le cadran XYZ restent ancrés dans la vue caméra à toutes les résolutions.`,
          },
        ],
      },
    ],
  },
  "v2.8.0": {
    version: "v2.8.0",
    title: msg`Coques 3D & Wood–Armer, Livre de Validation 49/49 & Coffre .rdmx`,
    cards: [
      {
        icon: "frame",
        step: msg`Étape 1`,
        standard: "MITC4 · Wood–Armer",
        title: msg`Coques 3D, dalles & moments Wood–Armer`,
        summary: msg`Dessin interactif de dalles et voiles en 3D, lissage Von Mises et chapitre dédié dans la note de calcul.`,
        stop: {
          route: "/geometry",
          clickSelector: '[data-testid="surface-tool"]',
          selector: '[data-testid="surface-tool"]',
          selector2: '[data-testid="surface-thickness-popover"]',
        },
        tour: [
          {
            title: msg`Modélisation de surfaces 3D`,
            text: msg`Tracez vos dalles et voiles directement sur la scène 3D avec couplage poutres-coques.`,
          },
          {
            title: msg`Contraintes Von Mises & Wood–Armer`,
            text: msg`Inspectez les isocontours de contraintes et exportez les moments d'armatures dans le rapport.`,
          },
        ],
      },
      {
        icon: "results",
        step: msg`Étape 4`,
        standard: "49/49 · EN 1990–1998",
        title: msg`Livre de validation 49/49 & diagnostics`,
        summary: msg`49 cas analytiques et normatifs vérifiés, harnais différentiel FEM et guides de diagnostic bilingues.`,
        stop: {
          route: "/results",
          selector: '[data-testid="kpi-strip"]',
          selector2: '[data-testid="ec3-rail"]',
        },
        tour: [
          {
            title: msg`Repères physiques 49/49`,
            text: msg`Chaque solveur est confronté aux solutions analytiques exactes et aux clauses Eurocode.`,
          },
          {
            title: msg`Diagnostic guidé des mécanismes`,
            text: msg`Identifiez immédiatement les nœuds instables et les corrections d'appuis recommandées.`,
          },
        ],
      },
      {
        icon: "report",
        step: msg`Étape 5`,
        standard: "BET · EN 1990",
        title: msg`Logo BET, synthèse page 1 & réactions ELS`,
        summary: msg`Personnalisez la page de garde avec le logo de votre bureau d'études et exportez les réactions ELS non pondérées.`,
        stop: {
          route: "/report",
          selector: '[data-testid="report-cover"]',
          selector2: '[data-testid="print-report"]',
        },
        tour: [
          {
            title: msg`Identité graphique du bureau d'études`,
            text: msg`Intégrez votre logo et vos signatures ingénieur/vérificateur sur la note de calcul.`,
          },
          {
            title: msg`Synthèse exécutive & descentes de charges`,
            text: msg`Consultez le résumé page 1 et le tableau des réactions aux appuis non pondérées.`,
          },
        ],
      },
      {
        icon: "support",
        step: msg`Outil`,
        standard: "Argon2id · XChaCha20",
        title: msg`Coffre chiffré .rdmx & noyau natif Tauri`,
        summary: msg`Chiffrement local Argon2id + XChaCha20-Poly1305 avec verrouillage automatique et architecture multi-thread.`,
        stop: {
          route: "/report",
          selector: '[data-testid="export-rdm"]',
          selector2: '[data-testid="model-fingerprint"]',
        },
        tour: [
          {
            title: msg`Coffre-fort local .rdmx`,
            text: msg`Protégez vos projets par phrase secrète avec effacement automatique de la clé en mémoire.`,
          },
          {
            title: msg`Exécution 100 % locale sans cloud`,
            text: msg`Aucune donnée ne quitte votre poste : calcul f64, chiffrement et exports restent locaux.`,
          },
        ],
      },
    ],
  },
  "v2.7.0": {
    version: "v2.7.0",
    title: msg`Dynamique temporelle Newmark-β, Semelles EC2/EC7, Coques 2D & Partage E2E`,
    cards: [
      {
        icon: "play",
        step: msg`Étape 4`,
        standard: "EN 1998-1 · Newmark-β",
        title: msg`Lentille dynamique & synthèse sismique`,
        summary: msg`Intégration temporelle Newmark-β sparse, accélérogrammes synthétiques EN 1998-1 et enveloppes modales CQC/SRSS.`,
        stop: {
          route: "/results",
          clickSelector: '[data-testid="dynamics-lens-open"]',
          selector: '[data-testid="dynamics-record-select"]',
          selector2: '[data-testid="dynamics-solve-start"]',
        },
        tour: [
          {
            title: msg`Accélérogrammes & spectres EN 1998-1`,
            text: msg`Générez un signal synthétique conforme au spectre cible ou importez un enregistrement.`,
          },
          {
            title: msg`Intégration temporelle & enveloppes`,
            text: msg`Lancez le solveur Newmark-β local et inspectez les pics nodaux.`,
          },
        ],
      },
      {
        icon: "support",
        step: msg`Étape 4`,
        standard: "EN 1992-1-1 · EN 1997-1",
        title: msg`Studio Semelles & Fondation par lots`,
        summary: msg`Dimensionnement géotechnique et béton armé avec plans SVG et chapitre rapport.`,
        stop: {
          route: "/results",
          clickSelector: '[data-testid="footing-studio-open"]',
          selector: '[data-testid="footing-support-select"]',
          selector2: '[data-testid="footing-clause-readout"]',
        },
        tour: [
          {
            title: msg`Portance EC7 & poinçonnement EC2`,
            text: msg`Contrôlez la capacité portante au sol et le cisaillement de poinçonnement.`,
          },
          {
            title: msg`Plans de ferraillage & export rapport`,
            text: msg`Visualisez le ferraillage et intégrez le tableau au rapport.`,
          },
        ],
      },
      {
        icon: "frame",
        step: msg`Étape 1`,
        standard: "FEM 2D · MITC4 / DKT",
        title: msg`Solveur Coques & Modèles mixtes poutres-coques`,
        summary: msg`Mailleur triangulaire CDT, éléments coques MITC4/DKT et couplage avec ossatures 3D.`,
        stop: {
          route: "/geometry",
          event: "rdm-open-fem2d-studio",
          selector: '[data-testid="fem2d-studio"]',
          selector2: '[data-testid="fem2d-viewport"]',
        },
        tour: [
          {
            title: msg`Coques 2D & efforts de Wood-Armer`,
            text: msg`Résolvez plaques et voiles en double précision f64 dans le worker WASM.`,
          },
          {
            title: msg`Cartographie des contraintes`,
            text: msg`Analysez les moments fléchissants et contraintes de Von Mises en local.`,
          },
        ],
      },
      {
        icon: "report",
        step: msg`Étape 5`,
        standard: "AES-256-GCM · Ed25519",
        title: msg`Partage chiffré #k= & Revue signée`,
        summary: msg`Liens chiffrés de bout en bout, conteneur .rdmshare et commentaires signés Ed25519.`,
        stop: {
          route: "/report",
          clickSelector: '[data-testid="share-encrypt-open"]',
          selector: '[data-testid="share-link-output"]',
          selector2: '[data-testid="share-file-download"]',
        },
        tour: [
          {
            title: msg`Chiffrement AES-256 côté client`,
            text: msg`La clé reste dans le fragment d'URL #k= sans transmission serveur.`,
          },
          {
            title: msg`Conteneur .rdmshare & piste d'audit`,
            text: msg`Exportez une archive autonome ou signez les commentaires par clé Ed25519.`,
          },
        ],
      },
    ],
  },
  "v2.6.0": {
    version: "v2.6.0",
    title: msg`FEM 2D (plaques DKT), Vent & Neige EN 1991, Auto-flambement & Pushover`,
    cards: [
      {
        icon: "frame",
        step: msg`Étape 1`,
        standard: "FEM 2D · CST / DKT",
        title: msg`Studio Éléments Finis 2D`,
        summary: msg`Mailleur triangulaire CDT, contrainte/déformation plane (Kirsch) et flexion de plaques minces DKT (< 2 % Navier).`,
        stop: {
          route: "/geometry",
          event: "rdm-open-fem2d-studio",
          selector: '[data-testid="fem2d-studio"]',
          selector2: '[data-testid="fem2d-viewport"]',
        },
        tour: [
          {
            title: msg`Maillage CDT & plaques 2D`,
            text: msg`Choisissez un cas analytique (plaque trouée de Kirsch, dalle appuyée ou encastrée) et visualisez le maillage triangulaire.`,
          },
          {
            title: msg`Cartographie Von Mises & flèches`,
            text: msg`Inspectez les contraintes de Von Mises, le facteur Kt et la flèche maximale calculés localement en Rust/WASM.`,
          },
        ],
      },
      {
        icon: "load",
        step: msg`Étape 3`,
        standard: "EN 1991-1-3 / 1-4",
        title: msg`Générateur Vent & Neige 3D`,
        summary: msg`Calcul automatique de qp(z), coefficients cpe,10 parois/toitures et charges de neige μ1/μ2 injectées en kN/m.`,
        stop: {
          route: "/loads",
          event: "rdm-open-climatic-loads",
          selector: '[data-testid="climatic-loads-modal"]',
          selector2: '[data-testid="climatic-inject"]',
        },
        tour: [
          {
            title: msg`Actions climatiques Eurocode 1`,
            text: msg`Paramétrez la région de vent/neige, la catégorie de terrain et la pente de toiture pour projeter les charges sur les barres.`,
          },
          {
            title: msg`Injection directe dans W et S`,
            text: msg`Les charges linéiques générées alimentent immédiatement vos combinaisons ELU et ELS.`,
          },
        ],
      },
      {
        icon: "results",
        step: msg`Étape 4`,
        standard: "EN 1993-1-1 §5.2.2",
        title: msg`Auto-flambement α_cr & Pushover plastique`,
        summary: msg`Classification de souplesse α_cr, longueurs efficaces (ky, kz), combinaison modale CQC et courbe de capacité Pushover.`,
        stop: {
          route: "/results",
          clickSelector: '[data-testid="rail-tab-advanced"]',
          selector: '[data-testid="auto-buckling-card"]',
          selector2: '[data-testid="pushover-panel"]',
        },
        tour: [
          {
            title: msg`Classification α_cr & longueurs de flambement`,
            text: msg`Calculez le facteur critique global α_cr et appliquez les longueurs efficaces ky/kz aux poteaux en un clic.`,
          },
          {
            title: msg`Analyse Pushover non-linéaire`,
            text: msg`Suivez la formation séquentielle des rotules plastiques jusqu'à la ruine par mécanisme.`,
          },
        ],
      },
      {
        icon: "play",
        step: msg`Outil`,
        standard: "Nouveautés · #p=",
        title: msg`Journal des nouveautés & partage #p=`,
        summary: msg`Découvrez chaque nouveauté avec ses visites guidées et partagez vos modèles via fragment d'URL #p= sans envoi serveur.`,
        stop: {
          route: "/report",
          selector: '[data-testid="share-qr"]',
          selector2: '[data-testid="whats-new-trigger"]',
        },
        tour: [
          {
            title: msg`Visites guidées interactives`,
            text: msg`Chaque carte de nouveauté ouvre directement l'outil correspondant avec mise en évidence pas à pas.`,
          },
          {
            title: msg`Zéro octet cloud (#p=)`,
            text: msg`Le lien de partage encode le modèle compressé dans l'ancre #p= : aucun serveur HTTP ne reçoit vos données.`,
          },
        ],
      },
    ],
  },
  "v2.5.0": {
    version: "v2.5.0",
    title: msg`Assemblages EC3-1-8, convois EN 1991-2 & BIM bidirectionnel`,
    cards: [
      {
        icon: "play",
        step: msg`Étape 4`,
        standard: "EN 1993-1-8",
        title: msg`Studio Assemblages`,
        summary: msg`Vérification complète des assemblages boulonnés : plaque bout de poutre, bridle en T, soudures à gorge et rigidité initiale.`,
        stop: {
          route: "/results",
          search: { modal: "connection" },
          selector: '[data-testid="connection-svg"]',
          selector2: '[data-testid="connection-trace"]',
        },
        tour: [
          {
            title: msg`Studio Assemblages EC3-1-8`,
            text: msg`Choisissez la topologie, la nuance d'acier et la disposition de boulons — le calcul est recalculé à chaque modification.`,
          },
          {
            title: msg`Traçabilité normative`,
            text: msg`La trace EN 1993-1-8 détaille chaque composante (bride en T, cisaillement, soudures) avec sa formule et son ratio.`,
          },
        ],
      },
      {
        icon: "load",
        step: msg`Étape 3`,
        standard: "EN 1991-2 LM1",
        title: msg`Convois & lignes d'influence`,
        summary: msg`Trains d'essieux roulants (pont-roulant, LM1), enveloppes min/max et lignes d'influence uz sur poutres continues.`,
        stop: {
          route: "/results",
          clickSelector: '[data-testid="rail-tab-advanced"]',
          selector: '[data-testid="moving-load-panel"]',
          selector2: '[data-testid="influence-line-plot"]',
        },
        tour: [
          {
            title: msg`Charges mobiles EN 1991-2`,
            text: msg`Sélectionnez un convoi préconfiguré ou saisissez vos essieux ; l'animation déplace le train le long de la travée.`,
          },
          {
            title: msg`Enveloppes critiques`,
            text: msg`Les enveloppes min/max agrègent toutes les positions du convoi dans les diagrammes N, V, T et M.`,
          },
        ],
      },
      {
        icon: "results",
        step: msg`Étape 4`,
        standard: "EC3 Optimiseur",
        title: msg`Groupes de membres`,
        summary: msg`Nommez un groupe (ex. Poteaux) : l'optimiseur EC3 choisit UN profilé uniforme pour tous les membres couverts.`,
        stop: {
          route: "/results",
          search: { modal: "optim" },
          selector: '[data-testid="optimizer-modal"]',
          selector2: '[data-testid="pareto-scatter"]',
        },
        tour: [
          {
            title: msg`Optimisation groupée`,
            text: msg`Chaque groupe nommé apparaît comme une ligne unique avec les badges des membres couverts.`,
          },
          {
            title: msg`Pareto masse / taux`,
            text: msg`La frontière Pareto affiche la masse par mètre contre le taux de travail pour arbitrer le choix final.`,
          },
        ],
      },
      {
        icon: "report",
        step: msg`Étape 5`,
        standard: "IFC4 · SAF",
        title: msg`BIM bidirectionnel`,
        summary: msg`Exportez la structure en IFC4, puis réimportez-la : nœuds, coordonnées, connectivité, profilés et matériaux voyagent.`,
        stop: {
          route: "/report",
          selector: '[data-testid="export-html-btn"]',
          selector2: '[data-testid="export-rdm"]',
        },
        tour: [
          {
            title: msg`Export IFC4 structurel`,
            text: msg`Le fichier .ifc embarque les points cartésiens, la connectivité et les sections de chaque membre.`,
          },
          {
            title: msg`Réimport sans perte`,
            text: msg`Déposez le .ifc dans l'import CAD de l'étape 1 : le modèle revient prêt à calculer.`,
          },
        ],
      },
    ],
  },
  "v2.4.0": {
    version: "v2.4.0",
    title: msg`Sections composées, diagramme σ(z) & notes .docx`,
    cards: [
      {
        icon: "frame",
        step: msg`Outil`,
        standard: "Huygens-Steiner",
        title: msg`Sections composées`,
        summary: msg`Assemblez des profilés en sections droites composées : inerties ramenées, centre de gravité et résistance combinée.`,
        stop: {
          route: "/geometry",
          event: "rdm-open-composite-studio",
          selector: '[data-testid="composite-section-svg"]',
          selector2: '[data-testid="composite-stress-my"]',
        },
        tour: [
          {
            title: msg`Studio Sections Composées`,
            text: msg`Composez plusieurs profilés (HEA + PLT…) : l'inertie équivalente est ramenée à l'axe neutre.`,
          },
          {
            title: msg`Contrainte normale σ(z)`,
            text: msg`Le diagramme interactif montre la contrainte normale sur la hauteur de la section composée.`,
          },
        ],
      },
      {
        icon: "report",
        step: msg`Étape 5`,
        standard: "PDF · DOCX",
        title: msg`Notes vectorielles`,
        summary: msg`Note de calcul A4 vectorielle (polices embarquées), export .docx Word et maquette 3D HTML autonome.`,
        stop: {
          route: "/report",
          selector: '[data-testid="report-cover"]',
          selector2: '[data-testid="print-report"]',
        },
        tour: [
          {
            title: msg`Rapport vectoriel A4`,
            text: msg`Le couvert, les diagrammes et le sceau SHA-256 s'impriment en vectoriel pur.`,
          },
          {
            title: msg`Export .docx`,
            text: msg`Le même contenu part vers Word avec tableaux natifs pour vos pièces contractuelles.`,
          },
        ],
      },
      {
        icon: "results",
        step: msg`Étape 4`,
        standard: "EN 1993-1-1",
        title: msg`Combinaisons & ratios`,
        summary: msg`Sélecteur de combinaison ELU/ELS, taux de travail par membre et vérifications détaillées à la section critique.`,
        stop: {
          route: "/results",
          selector: '[data-testid="combination-selector"]',
          selector2: '[data-testid="ec3-rail"]',
        },
        tour: [
          {
            title: msg`Sélecteur de combinaison`,
            text: msg`Basculez entre combinaisons ELU/ELS : tous les diagrammes se recalculent instantanément.`,
          },
          {
            title: msg`Vérifications EC3`,
            text: msg`Chaque membre liste ses ratios (flexion, stabilité, effort tranchant) à la station gouvernante.`,
          },
        ],
      },
      {
        icon: "support",
        step: msg`Étape 2`,
        standard: "RDM 7",
        title: msg`Bibliothèque RDM 7`,
        summary: msg`Appuis RDM 7 préconfigurés (encastrement, glissant-z…) éditables en un clic depuis la bibliothèque.`,
        stop: {
          route: "/supports",
          search: { node: 1 },
          selector: '[data-testid="rdm7-library"]',
          selector2: '[data-testid="node-summary-card"]',
        },
        tour: [
          {
            title: msg`Bibliothèque RDM 7`,
            text: msg`Dépliez la bibliothèque et appliquez un appui normé au nœud sélectionné.`,
          },
          {
            title: msg`6 DDL verrouillables`,
            text: msg`Chaque appui expose ses 6 degrés de liberté et ses raideurs de ressort optionnelles.`,
          },
        ],
      },
    ],
  },
  "v2.3.0": {
    version: "v2.3.0",
    title: msg`Outils CAD RDM 7, ressorts & enveloppes EN 1990`,
    cards: [
      {
        icon: "frame",
        step: msg`Étape 1`,
        standard: "RDM 7 CAD",
        title: msg`Outils CAD avancés`,
        summary: msg`Extrusion, miroir, rotation, répétition linéaire et fusion de doublons directement dans l'atelier 3D.`,
        stop: {
          route: "/geometry",
          selector: '[data-testid="tool-modes"]',
          selector2: '[data-testid="layer-toolbar"]',
        },
        tour: [
          {
            title: msg`Outils CAD RDM 7`,
            text: msg`Les outils de modélisation agissent sur la sélection courante avec annulation pas à pas.`,
          },
          {
            title: msg`Palette ⌘K`,
            text: msg`Retrouvez chaque outil CAD depuis la palette de commandes ⌘K.`,
          },
        ],
      },
      {
        icon: "support",
        step: msg`Étape 2`,
        standard: "Ressorts",
        title: msg`Ressorts & tassements`,
        summary: msg`Raideurs élastiques par DDL (kx…krz) et tassements imposés sur chaque appui, avec section dédiée.`,
        stop: {
          route: "/supports",
          search: { node: 1 },
          selector: '[data-testid="spring-section"]',
          selector2: '[data-testid="settlement-section"]',
        },
        tour: [
          {
            title: msg`Ressorts élastiques`,
            text: msg`Renseignez les raideurs kx…krz : les appuis deviennent des ressorts réels.`,
          },
          {
            title: msg`Tassements imposés`,
            text: msg`Les tassements créent des efforts internes pris en compte dans toutes les combinaisons.`,
          },
        ],
      },
      {
        icon: "results",
        step: msg`Étape 4`,
        standard: "EN 1990",
        title: msg`Enveloppes & comparateur`,
        summary: msg`Enveloppes ELU/ENS agrégées et comparateur de scénarios côte à côte pour arbitrer les variantes.`,
        stop: {
          route: "/results",
          search: { modal: "compare" },
          selector: '[data-testid="scenario-compare-modal"]',
          selector2: '[data-testid="combination-selector"]',
        },
        tour: [
          {
            title: msg`Enveloppes EN 1990`,
            text: msg`Les enveloppes agrègent toutes les combinaisons réglementaires en un seul diagramme.`,
          },
          {
            title: msg`Comparateur de scénarios`,
            text: msg`Ouvrez deux variantes de modèle côte à côte pour comparer masses et taux.`,
          },
        ],
      },
      {
        icon: "play",
        step: msg`Étape 4`,
        standard: "49 benchmarks",
        title: msg`Suite de validation`,
        summary: msg`49 benchmarks analytiques exécutés localement : chaque solver est vérifié contre la théorie à chaque version.`,
        stop: {
          route: "/geometry",
          event: "rdm-open-validation",
          selector: '[data-testid="validation-modal"]',
          selector2: '[data-testid="benchmark-search"]',
        },
        tour: [
          {
            title: msg`Validation locale`,
            text: msg`Lancez la suite depuis l'entête (badge ✓) : elle tourne dans le worker WASM, sans serveur.`,
          },
          {
            title: msg`Traçabilité`,
            text: msg`Chaque bench affiche sa formule de référence et son écart numérique.`,
          },
        ],
      },
    ],
  },
  "v2.2.0": {
    version: "v2.2.0",
    title: msg`Écosystème 3 applications & diagnostics pédagogiques`,
    cards: [
      {
        icon: "report",
        step: msg`Étape 5`,
        standard: "Diagnostics",
        title: msg`Erreurs explicites`,
        summary: msg`Chaque échec de calcul devient un diagnostic pédagogique : cause, membre en cause et remède 1-clic.`,
        stop: {
          route: "/results",
          selector: '[data-testid="kpi-strip"]',
          selector2: '[data-testid="ec3-rail"]',
        },
        tour: [
          {
            title: msg`Diagnostic pédagogique`,
            text: msg`Les instabilités et données manquantes sont expliquées plutôt que jetées en console.`,
          },
          {
            title: msg`Remèdes 1-clic`,
            text: msg`L'action proposée corrige le modèle (appui manquant, section indéfinie…) immédiatement.`,
          },
        ],
      },
      {
        icon: "results",
        step: msg`Étape 4`,
        standard: "3-App",
        title: msg`Écosystème documentaire`,
        summary: msg`Le site vitrine et la documentation Starlight s'ouvrent depuis l'atelier : guides, benchmarks et feuilles de route.`,
        stop: {
          route: "/geometry",
          selector: '[data-testid="whats-new-trigger"]',
          selector2: '[data-testid="project-title"]',
        },
        tour: [
          {
            title: msg`Trois applications`,
            text: msg`Studio, site et documentation partagent le même noyau WASM et le même design system.`,
          },
          {
            title: msg`Zéro lien mort`,
            text: msg`Un audit garantit que chaque lien de la documentation pointe vers une page existante.`,
          },
        ],
      },
      {
        icon: "load",
        step: msg`Étape 3`,
        standard: "Cas de charge",
        title: msg`Cas de charge & scénarios`,
        summary: msg`Poids propre, auto-élevage de scénarios et champs d'accélération 3 axes sur chaque cas.`,
        stop: {
          route: "/loads",
          selector: '[data-testid="accel-field"]',
          selector2: '[data-testid="scenario-selfweight"]',
        },
        tour: [
          {
            title: msg`Champs d'accélération`,
            text: msg`Les accélérations X, Y, Z se composent par cas pour l'analyse modale et sismique.`,
          },
          {
            title: msg`Poids propre`,
            text: msg`Le poids propre est un cas à part, activable et combinable sans saisie manuelle.`,
          },
        ],
      },
      {
        icon: "frame",
        step: msg`Étape 1`,
        standard: "Modèles",
        title: msg`Galerie de projets`,
        summary: msg`15 modèles prêts à calculer (portique, treillis, Polonceau…) et import/export .rdm de bout en bout.`,
        stop: {
          route: "/geometry",
          event: "rdm-open-gallery",
          selector: '[data-testid="project-gallery-modal"]',
          selector2: '[data-testid="param-template-select"]',
        },
        tour: [
          {
            title: msg`Galerie de projets`,
            text: msg`Ouvrez un modèle depuis l'entête (chevron) : la structure se charge avec ses charges.`,
          },
          {
            title: msg`Format .rdm`,
            text: msg`Le format local conserve tout : nœuds, sections, groupes et empreinte SHA-256.`,
          },
        ],
      },
    ],
  },
  "v2.1.0": {
    version: "v2.1.0",
    title: msg`Diagrammes 3D signés, URL-first & licence Offline Pro`,
    cards: [
      {
        icon: "results",
        step: msg`Étape 4`,
        standard: "N · V · T · M",
        title: msg`Diagrammes 3D signés`,
        summary: msg`Efforts internes N, V, T, M rendus en 3D avec signe réel (Z-up SI) et coloration par intensité.`,
        stop: {
          route: "/results",
          selector: '[data-testid="force-diagrams-panel"]',
          selector2: '[data-testid="diagram-component-select"]',
        },
        tour: [
          {
            title: msg`Efforts internes 3D`,
            text: msg`Orbitez autour du modèle : les diagrammes suivent la géométrie réelle, signes compris.`,
          },
          {
            title: msg`Échelle & lecture`,
            text: msg`Ajustez l'échelle ou passez en lecture chiffrée au survol d'un membre.`,
          },
        ],
      },
      {
        icon: "frame",
        step: msg`Étape 1`,
        standard: "Valibot",
        title: msg`URL-first studio`,
        summary: msg`Chaque état (étape, sélection, outil) vit dans l'URL : partagez un lien exact vers votre vue d'atelier.`,
        stop: {
          route: "/geometry",
          selector: '[data-testid="geometry-stage-slot"]',
          selector2: '[data-testid="stage-status-bar"]',
        },
        tour: [
          {
            title: msg`État dans l'URL`,
            text: msg`Le lien reflète l'étape, la sélection et la vue : collez-le à un collègue pour la même scène.`,
          },
          {
            title: msg`Contrats Valibot`,
            text: msg`Les paramètres sont validés par schéma : une URL invalide retombe proprement sur l'état par défaut.`,
          },
        ],
      },
      {
        icon: "report",
        step: msg`Licence`,
        standard: "Offline Pro",
        title: msg`Licence Offline Pro`,
        summary: msg`Clé de licence locale, empreinte machine et branding personnalisé de la note de calcul.`,
        stop: {
          route: "/geometry",
          event: "rdm-open-license",
          selector: '[data-testid="license-modal"]',
          selector2: '[data-testid="license-edition"]',
        },
        tour: [
          {
            title: msg`Édition & branding`,
            text: msg`La palette ⌘K ouvre l'édition de licence : clé, empreinte et logo de la note.`,
          },
          {
            title: msg`100 % local`,
            text: msg`Aucun serveur de licence : la clé est vérifiée hors ligne dans le navigateur.`,
          },
        ],
      },
      {
        icon: "support",
        step: msg`Étape 2`,
        standard: "Z-Up SI",
        title: msg`Repère Z-up strict SI`,
        summary: msg`Le repère Z-up et les unités strictes (m, N, Pa) unifient saisie, calcul et rapport sans conversions.`,
        stop: {
          route: "/supports",
          search: { node: 1 },
          selector: '[data-testid="node-summary-card"]',
          selector2: '[data-testid="node-coords"]',
        },
        tour: [
          {
            title: msg`Coordonnées Z-up`,
            text: msg`Les nœuds s'affichent en Z-up : l'altitude reste positive vers le haut, conforme aux habitudes génie civil.`,
          },
          {
            title: msg`Unités SI strictes`,
            text: msg`Le moteur calcule en SI ; les conversions d'affichage (mm, kN) restent cosmétiques.`,
          },
        ],
      },
    ],
  },
  "v2.1.2": {
    version: "v2.1.2",
    title: msg`Micro-interactions ressort & Swiss Metrology`,
    cards: [
      {
        icon: "results",
        step: msg`Étape 4`,
        standard: "Curseur x ∈ [0, L]",
        title: msg`Curseur de coupe magnétique`,
        summary: msg`Plan de coupe x ∈ [0, L] avec crans magnétiques et retour haptique.`,
        stop: {
          route: "/results",
          selector: '[data-testid="cursor-readouts"]',
          selector2: '[data-testid="uplot-cursor"]',
        },
        tour: [
          {
            title: msg`Plan de coupe magnétique`,
            text: msg`Glissez le plan de coupe le long de la barre.`,
          },
          {
            title: msg`Plan de coupe magnétique`,
            text: msg`Glissez le plan de coupe le long de la barre.`,
          },
        ],
      },
    ],
  },
  "v2.1.1": {
    version: "v2.1.1",
    title: msg`Précision bilingue EN/FR & PDF vectoriel Takumi`,
    cards: [
      {
        icon: "report",
        step: msg`Étape 5`,
        standard: "PDF Vectoriel A4",
        title: msg`Note de calcul vectorielle Takumi`,
        summary: msg`Export PDF A4 multi-pages à polices embarquées et sceau SHA-256.`,
        stop: {
          route: "/report",
          selector: '[data-testid="report-cover"]',
          selector2: '[data-testid="print-report"]',
        },
        tour: [
          {
            title: msg`Note vectorielle A4`,
            text: msg`Générez une note PDF prête pour bureau de contrôle.`,
          },
          {
            title: msg`Note vectorielle A4`,
            text: msg`Générez une note PDF prête pour bureau de contrôle.`,
          },
        ],
      },
    ],
  },
  "v2.0.1": {
    version: "v2.0.1",
    title: msg`Moteur WASM en cache & déversement EC3 courbe d`,
    cards: [
      {
        icon: "results",
        step: msg`Étape 4`,
        standard: "EN 1993-1-1 §6.3.2.3",
        title: msg`Flambement latéral-torsionnel courbe d`,
        summary: msg`Courbe générale d (αLT = 0,76) pour sections soudées et profilés élancés.`,
        stop: {
          route: "/results",
          selector: '[data-testid="kpi-strip"]',
          selector2: '[data-testid="ec3-rail"]',
        },
        tour: [
          {
            title: msg`Stabilité EC3 courbe d`,
            text: msg`Inspectez χy, χz et χLT dans le diagnostic.`,
          },
          {
            title: msg`Stabilité EC3 courbe d`,
            text: msg`Inspectez χy, χz et χLT dans le diagnostic.`,
          },
        ],
      },
    ],
  },
  "v2.0.0": {
    version: "v2.0.0",
    title: msg`Solveur tangent P-Δ réel & optimiseur Pareto EC3`,
    cards: [
      {
        icon: "results",
        step: msg`Étape 4`,
        standard: "P-Δ · Pareto",
        title: msg`Solveur P-Δ tangent & optimiseur Pareto`,
        summary: msg`Itérations Newton-Raphson Kg et frontière de Pareto masse / taux EC3.`,
        stop: {
          route: "/results",
          search: { modal: "optim" },
          selector: '[data-testid="optimizer-modal"]',
          selector2: '[data-testid="pareto-scatter"]',
        },
        tour: [
          {
            title: msg`Solveur P-Δ & Pareto`,
            text: msg`Capturez les effets du second ordre et optimisez vos profilés.`,
          },
          {
            title: msg`Solveur P-Δ & Pareto`,
            text: msg`Capturez les effets du second ordre et optimisez vos profilés.`,
          },
        ],
      },
    ],
  },
  "v1.9.0": {
    version: "v1.9.0",
    title: msg`Second ordre P-Δ & multi-matériaux (EC2, EC5, EC9)`,
    cards: [
      {
        icon: "results",
        step: msg`Étape 4`,
        standard: "EC2 · EC5 · EC9",
        title: msg`Béton EC2, Bois EC5 & Aluminium EC9`,
        summary: msg`Vérifications réglementaires béton, bois GL24h, aluminium 6082-T6 et feu R60.`,
        stop: {
          route: "/results",
          clickSelector: '[data-testid="rail-tab-advanced"]',
          selector: '[data-testid="material-check-select"]',
          selector2: '[data-testid="ec3-rail"]',
        },
        tour: [
          {
            title: msg`Multi-matériaux Eurocodes`,
            text: msg`Ouvrez Analyses avancées pour vérifier EC2, EC5, EC9 et Feu.`,
          },
          {
            title: msg`Multi-matériaux Eurocodes`,
            text: msg`Ouvrez Analyses avancées pour vérifier EC2, EC5, EC9 et Feu.`,
          },
        ],
      },
    ],
  },
  "v1.7.0": {
    version: "v1.7.0",
    title: msg`Cisaillement Timoshenko, thermique ΔT & tirants`,
    cards: [
      {
        icon: "load",
        step: msg`Étape 3`,
        standard: "ΔT · Tirants",
        title: msg`Dilatation thermique ΔT & tirants tendus`,
        summary: msg`Charges thermiques ΔT et barres actives uniquement en traction.`,
        stop: {
          route: "/loads",
          selector: '[data-testid="case-tabs"]',
          selector2: '[data-testid="resultant-summary"]',
        },
        tour: [
          {
            title: msg`Thermique & tirants`,
            text: msg`Définissez des charges ΔT ou des diagonales en traction seule.`,
          },
          {
            title: msg`Thermique & tirants`,
            text: msg`Définissez des charges ΔT ou des diagonales en traction seule.`,
          },
        ],
      },
    ],
  },
  "v1.6.0": {
    version: "v1.6.0",
    title: msg`Générateurs paramétriques Rust & cotation 3D`,
    cards: [
      {
        icon: "frame",
        step: msg`Étape 1`,
        standard: "Portiques · Treillis",
        title: msg`Générateurs paramétriques natifs Rust`,
        summary: msg`Création instantanée de portiques, fermes Polonceau, treillis et pylônes avec cotation 3D.`,
        stop: {
          route: "/geometry",
          clickSelector: '[data-testid="open-parametric-generator"]',
          selector: '[data-testid="parametric-generator-modal"]',
          selector2: '[data-testid="generator-preview"]',
        },
        tour: [
          {
            title: msg`Générateurs paramétriques`,
            text: msg`Choisissez un modèle type depuis le sélecteur d'en-tête.`,
          },
          {
            title: msg`Générateurs paramétriques`,
            text: msg`Choisissez un modèle type depuis le sélecteur d'en-tête.`,
          },
        ],
      },
    ],
  },
  "v1.5.0": {
    version: "v1.5.0",
    title: msg`Poste de travail Operate-Mode & tables métrologiques`,
    cards: [
      {
        icon: "frame",
        step: msg`Étape 1`,
        standard: "Split Metrology",
        title: msg`Atelier split-view & tables de données`,
        summary: msg`Grilles triables/filtrables synchronisées avec la sélection 3D et export TSV.`,
        stop: {
          route: "/geometry",
          clickSelector: '[data-testid="data-dock-toggle"]',
          selector: '[data-testid="data-dock"]',
          selector2: '[data-testid="beams-sheet"]',
        },
        tour: [
          {
            title: msg`Tables métrologiques`,
            text: msg`Sélectionnez une ligne pour isoler et cadrer la barre en 3D.`,
          },
          {
            title: msg`Tables métrologiques`,
            text: msg`Sélectionnez une ligne pour isoler et cadrer la barre en 3D.`,
          },
        ],
      },
    ],
  },
  "v1.4.0": {
    version: "v1.4.0",
    title: msg`Matrice d'appuis 6 DDL, charges trapézoïdales & SHA-256`,
    cards: [
      {
        icon: "support",
        step: msg`Étape 2`,
        standard: "6 DDL · RDM 7",
        title: msg`Matrice d'appuis 6 DDL & charges trapézoïdales`,
        summary: msg`Verrouillage Ux..Rz, charges linéiques trapézoïdales et sceau SHA-256.`,
        stop: {
          route: "/supports",
          search: { node: 1 },
          selector: '[data-testid="rdm7-library"]',
          selector2: '[data-testid="node-summary-card"]',
        },
        tour: [
          {
            title: msg`Appuis 6 DDL RDM 7`,
            text: msg`Configurez les degrés de liberté bloqués ou élastiques sur chaque nœud.`,
          },
          {
            title: msg`Appuis 6 DDL RDM 7`,
            text: msg`Configurez les degrés de liberté bloqués ou élastiques sur chaque nœud.`,
          },
        ],
      },
    ],
  },
  "v1.3.0": {
    version: "v1.3.0",
    title: msg`Import CAD STEP / IGES, accélérations 3 axes & Von Mises`,
    cards: [
      {
        icon: "frame",
        step: msg`Étape 1`,
        standard: "STEP · IGES · σvM",
        title: msg`Import filaire STEP / IGES & contrainte σvM`,
        summary: msg`Extraction native des arêtes CAO STEP/IGES et contrainte équivalente de Von Mises.`,
        stop: {
          route: "/geometry",
          clickSelector: '[data-testid="open-cad-import"]',
          selector: '[data-testid="cad-import-dialog"]',
          selector2: '[data-testid="cad-choose"]',
        },
        tour: [
          {
            title: msg`Import CAD STEP / IGES`,
            text: msg`Importez vos filaires CAO directement dans le navigateur.`,
          },
          {
            title: msg`Import CAD STEP / IGES`,
            text: msg`Importez vos filaires CAO directement dans le navigateur.`,
          },
        ],
      },
    ],
  },
  "v1.1.0": {
    version: "v1.1.0",
    title: msg`Analyse modale f1..f6 & caméra métrologique 3D`,
    cards: [
      {
        icon: "results",
        step: msg`Étape 4`,
        standard: "Modes f1..f6",
        title: msg`Extraction des modes propres & cube 3D`,
        summary: msg`Fréquences propres f1..f6, déformées modales animées et vues Iso / XY / XZ / YZ.`,
        stop: {
          route: "/results",
          selector: '[data-testid="orientation-triad-3d"]',
          selector2: '[data-testid="modal-play"]',
        },
        tour: [
          {
            title: msg`Modes propres f1..f6`,
            text: msg`Consultez le 1er mode propre et les déformées modales.`,
          },
          {
            title: msg`Modes propres f1..f6`,
            text: msg`Consultez le 1er mode propre et les déformées modales.`,
          },
        ],
      },
    ],
  },
  "v1.0.0": {
    version: "v1.0.0",
    title: msg`Solveur 3D Timoshenko Rust/WASM & Eurocode 3`,
    cards: [
      {
        icon: "frame",
        step: msg`Étape 1`,
        standard: "Timoshenko 3D · EC3",
        title: msg`Atelier local-first 5 étapes & solveur WASM`,
        summary: msg`Solveur éléments finis 3D Timoshenko en WebAssembly rapide avec vérification EN 1993-1-1.`,
        stop: {
          route: "/geometry",
          selector: '[data-testid="node-placement"]',
          selector2: '[data-testid="connect-beam"]',
        },
        tour: [
          {
            title: msg`Atelier 5 étapes`,
            text: msg`Géométrie, Liaisons, Charges, Résultats et Note de calcul 100 % local.`,
          },
          {
            title: msg`Atelier 5 étapes`,
            text: msg`Géométrie, Liaisons, Charges, Résultats et Note de calcul 100 % local.`,
          },
        ],
      },
    ],
  },
};

/** Release metadata (dates, shas, URLs, illustrations) from the generated
 * catalog, restricted to the versions surfaced in the `Nouveautés` modal. */
export function releaseMetaFor(version: ReleaseVersion) {
  return RELEASE_META.find((m) => m.version === version) ?? null;
}

/** Ordered newest-first version list driving the sidebar timeline. */
export const RELEASE_ORDER: readonly ReleaseVersion[] = [
  "v3.4.0",
  "v3.3.0",
  "v3.0.0",
  "v2.8.0",
  "v2.7.0",
  "v2.6.0",
  "v2.5.0",
  "v2.4.0",
  "v2.3.0",
  "v2.2.0",
  "v2.1.2",
  "v2.1.1",
  "v2.1.0",
  "v2.0.1",
  "v2.0.0",
  "v1.9.0",
  "v1.7.0",
  "v1.6.0",
  "v1.5.0",
  "v1.4.0",
  "v1.3.0",
  "v1.1.0",
  "v1.0.0",
];

/** Workspace version (from the newest catalog entry), used for the
 * `localStorage["rdm-whats-new-seen"]` pulse contract. */
export const APP_VERSION: string = webPkg.version;
