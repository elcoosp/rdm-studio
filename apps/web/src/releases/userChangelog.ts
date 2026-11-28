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

/** The five releases surfaced in the `Nouveautés` timeline (newest first). */
export type ReleaseVersion =
  | "v2.7.0"
  | "v2.6.0"
  | "v2.5.0"
  | "v2.4.0"
  | "v2.3.0"
  | "v2.2.0"
  | "v2.1.0";

/** One spotlight-tour target: a route to open + the DOM selector to wait for. */
export interface TourStop {
  /** Studio route to navigate to before spotlighting. */
  route: string;
  /** Route search params (e.g. `{"modal": "connection"}`). */
  search?: Record<string, string>;
  /** CSS selector awaited before the `driver.js` popover opens. */
  selector: string;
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
  "v2.6.0": {
    version: "v2.6.0",
    title: msg`Spectre EN 1998-1 exact, CQC/SRSS & partage #p= zéro octet`,
    cards: [
      {
        icon: "results",
        step: msg`Étape 4`,
        standard: "EN 1998-1 §3.2.2.2",
        title: msg`Branche ascendante exacte + CQC`,
        summary: msg`Se(T) = ag·S·[1 + (T/TB)(η·2,5 − 1)] sur 0..TB et combinaison CQC de Der Kiureghian pour les modes proches.`,
        stop: { route: "/results", selector: '[data-testid="seismic-combine-controls"]' },
        tour: [
          {
            title: msg`SRSS | CQC`,
            text: msg`Basculez la combinaison modale et comparez la réponse combinée des modes proches.`,
          },
          {
            title: msg`Spectre exact`,
            text: msg`La branche 0..TB part de ag·S et rejoint le plateau 2,5·η.`,
          },
        ],
      },
    ],
  },
  "v2.7.0": {
    version: "v2.7.0",
    title: msg`Vent & Neige EN 1991, auto-flambement EC3 §5.2.2 & pushover plastique`,
    cards: [
      {
        icon: "load",
        step: msg`Étape 3`,
        standard: "EN 1991-1-3 / 1-4",
        title: msg`Générateur Vent & Neige (EN 1991)`,
        summary: msg`Pression de pointe qp(z) par catégorie de terrain et charges de neige μ1/μ2 (zones A1..E) projetées en charges réparties sur portique — injection en 1 clic.`,
        stop: { route: "/loads", selector: '[data-testid="open-climatic-loads"]' },
        tour: [
          {
            title: msg`Générateur climatique`,
            text: msg`Réglez Vb, terrain, zone de neige puis prévisualisez qp(z) et s en direct.`,
          },
          {
            title: msg`Injection 1 clic`,
            text: msg`Les charges W/S générées remplacent les précédentes et recalculent le modèle.`,
          },
        ],
      },
      {
        icon: "results",
        step: msg`Étape 4`,
        standard: "EN 1993-1-1 §5.2.2",
        title: msg`Auto-flambement EC3 (α_cr)`,
        summary: msg`Classification sway / non-sway (αcr ≥ 10) et facteurs (ky, kz) des poteaux par distribution de rigidité Wood — application en 1 clic.`,
        stop: { route: "/results", selector: '[data-testid="auto-buckling-btn"]' },
        tour: [
          {
            title: msg`αcr & badge sway`,
            text: msg`Le facteur critique global αcr classe le portique (seuil 10).`,
          },
          {
            title: msg`(ky, kz) recommandés`,
            text: msg`Les facteurs Wood η1/η2 pilotent ky et kz — appliquez-les en 1 clic.`,
          },
        ],
      },
      {
        icon: "results",
        step: msg`Étape 4`,
        standard: "EN 1998-1",
        title: msg`Pushover plastique`,
        summary: msg`Analyse incrémentale λ avec rotules élasto-plastiques (My/Mpl,y + Mz/Mpl,z + (N/Npl)² ≥ 1) — courbe de capacité δ/Vb et séquence de rotules.`,
        stop: { route: "/results", selector: '[data-testid="pushover-panel"]' },
        tour: [
          {
            title: msg`Courbe de capacité`,
            text: msg`uPlot trace δ (cm) contre Vb (kN) jusqu'au mécanisme.`,
          },
          {
            title: msg`Séquence de rotules`,
            text: msg`Chaque rotule est horodatée par λ avec ses taux My, Mz et N.`,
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
          selector: '[data-testid="connection-trace"]',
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
        stop: { route: "/loads", selector: '[data-testid="scenario-transport"]' },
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
        stop: { route: "/report", selector: '[data-testid="export-bim-ifc4"]' },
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
        stop: { route: "/results", selector: '[data-testid="composite-stress-my"]' },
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
        stop: { route: "/report", selector: '[data-testid="report-cover"]' },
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
        stop: { route: "/results", selector: '[data-testid="combination-selector"]' },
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
        stop: { route: "/supports", selector: '[data-testid="rdm7-library"]' },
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
        stop: { route: "/geometry", selector: '[data-testid="open-cad-import"]' },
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
        stop: { route: "/supports", selector: '[data-testid="spring-section"]' },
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
        stop: { route: "/results", selector: '[data-testid="combination-selector"]' },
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
        stop: { route: "/results", selector: '[data-testid="combination-selector"]' },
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
        stop: { route: "/results", selector: '[data-testid="solve-fault"]' },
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
        stop: { route: "/results", selector: '[data-testid="combination-selector"]' },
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
        stop: { route: "/loads", selector: '[data-testid="accel-field"]' },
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
        stop: { route: "/geometry", selector: '[data-testid="open-cad-import"]' },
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
        stop: { route: "/results", selector: '[data-testid="combination-selector"]' },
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
        stop: { route: "/geometry", selector: '[data-testid="open-cad-import"]' },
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
        stop: { route: "/geometry", selector: COMMAND_PALETTE_SELECTOR },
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
        stop: { route: "/supports", selector: '[data-testid="node-summary-card"]' },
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
};

/** Release metadata (dates, shas, URLs, illustrations) from the generated
 * catalog, restricted to the versions surfaced in the `Nouveautés` modal. */
export function releaseMetaFor(version: ReleaseVersion) {
  return RELEASE_META.find((m) => m.version === version) ?? null;
}

/** Ordered newest-first version list driving the sidebar timeline. */
export const RELEASE_ORDER: readonly ReleaseVersion[] = [
  "v2.7.0",
  "v2.5.0",
  "v2.4.0",
  "v2.3.0",
  "v2.2.0",
  "v2.1.0",
];

/** Workspace version (from the newest catalog entry), used for the
 * `localStorage["rdm-whats-new-seen"]` pulse contract. */
export const APP_VERSION: string = RELEASE_META.at(-1)?.version.slice(1) ?? "2.5.0";
