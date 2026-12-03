/**
 * Shared landing copy (v2.7.0) — the FAQ literals, kept in one module so
 * the FAQPage JSON-LD (`index/page.server.ts`) and the FaqAccordion island
 * render the exact same strings. Localized at render time via `i18n._`.
 */
import { i18n } from "@lingui/core";
import type { FaqItem } from "../islands/faq-accordion";
import { BRAND } from "@rdm-studio/ui/brand";

export function buildFaq(): FaqItem[] {
  return [
    {
      q: i18n._({
        id: "site.faq.solver.q",
        message: "Quels moteurs de calcul intègre {brandName} (poutres 3D & FEM 2D) ?",
        values: { brandName: BRAND.name },
      }),
      topic: i18n._({ id: "site.faq.solver.topic", message: "Solveur & FEM" }),
      a: i18n._({
        id: "site.faq.solver.a",
        message:
          "Un solver 3D Timoshenko de 6 GDL por nudo (estático lineal, segundo orden P-Δ, pandeo de Euler, análisis modal f₁..f₆, espectral CQC/SRSS y pushover no lineal con rótulas plásticas) junto con un motor de elementos finitos 2D: mallador Delaunay restringido (CDT), membrana CST y flexión de placa delgada DKT de 9 GDL (< 2 % de error analítico de Navier), compilado en Rust/WASM y verificado con 41 benchmarks analíticos.",
      }),
    },
    {
      q: i18n._({
        id: "site.faq.standards.q",
        message: "Quelles normes Eurocodes et vérifications détaillées sont couvertes ?",
      }),
      topic: i18n._({ id: "site.faq.standards.topic", message: "Eurocodes" }),
      a: i18n._({
        id: "site.faq.standards.a",
        message:
          "EN 1990 (combinaisons ELU/ELS), EN 1991 (charges permanentes, exploitation, convois d’essieux LM1 avec lignes d’influence uz, vent EN 1991-1-4 et neige EN 1991-1-3), EN 1993-1-1 (acier classes 1 à 4, interaction 6.61/6.62 + C1, classification automatique sway §5.2.2 αcr), EN 1993-1-8 (studio d’assemblages boulonnés Mj,Rd, Vj,Rd, Sj,ini), EN 1993-1-2 (feu R30–R120), ainsi qu’EN 1992 (béton), EN 1995 (bois), EN 1998-1 (séisme) et EN 1999 (aluminium).",
      }),
    },
    {
      q: i18n._({
        id: "site.faq.trace.q",
        message: "Les formules et coefficients intermédiaires sont-ils traçables ?",
      }),
      topic: i18n._({ id: "site.faq.trace.topic", message: "Traçabilité" }),
      a: i18n._({
        id: "site.faq.trace.a",
        message:
          "Oui — contrairement aux boîtes noires, chaque vérification affiche l’article Eurocode exact, les valeurs numériques intermédiaires (élancement réduit λ̄, facteurs de réduction χ et χLT, facteurs d’interaction kyy/kyz, rapport critique αcr, rigidité rotationnelle Sj,ini) et les 41 benchmarks de validation sont exécutables directement dans l’atelier.",
      }),
    },
    {
      q: i18n._({
        id: "site.faq.import.q",
        message: "Puis-je importer mes plans CAO et exporter vers mes outils BIM ?",
      }),
      topic: i18n._({ id: "site.faq.import.topic", message: "CAO & BIM" }),
      a: i18n._({
        id: "site.faq.import.a",
        message:
          "Oui — glissez-déposez un fichier .dxf, .step ou .igs : la géométrie filaire devient nœuds et barres prêts à profiler. Vous pouvez aussi créer des sections composées sur mesure (Huygens-Steiner, axe neutre plastique ANP, diagramme σ(z)) et exporter vos modèles en IFC4, SAF, OpenSees, glTF, maquette 3D HTML autonome, note de calcul PDF A4 vectorielle ou rapport .docx.",
      }),
    },
    {
      q: i18n._({
        id: "site.faq.offline.q",
        message: "{brandName} fonctionne-t-il vraiment hors-ligne ?",
        values: { brandName: BRAND.name },
      }),
      topic: i18n._({ id: "site.faq.offline.topic", message: "Hors-ligne" }),
      a: i18n._({
        id: "site.faq.offline.a",
        message:
          "Oui. L'application est une PWA : le solveur Rust compilé en WASM, les catalogues de profilés et les polices d'impression sont mis en cache par le service worker. Une fois chargée, elle démarre et calcule sans aucune connexion — en bureau, en atelier comme sur site.",
      }),
    },
    {
      q: i18n._({
        id: "site.faq.storage.q",
        message: "Où sont stockés mes projets et mes notes de calcul ?",
      }),
      topic: i18n._({ id: "site.faq.storage.topic", message: "Stockage" }),
      a: i18n._({
        id: "site.faq.storage.a",
        message:
          "Dans IndexedDB, sur votre poste uniquement. Aucune base de données distante, aucun compte obligatoire. Le partage se fait par une URL contenant le modèle compressé (lz-string) revalidé par Valibot à la relecture, ou par fichier .rdm canonique.",
      }),
    },
    {
      q: i18n._({
        id: "site.faq.free.q",
        message: "{brandName} est-il vraiment gratuit, sans limite de barres ?",
        values: { brandName: BRAND.name },
      }),
      topic: i18n._({ id: "site.faq.free.topic", message: "Gratuit" }),
      a: i18n._({
        id: "site.faq.free.a",
        message:
          "Oui. L'édition Open Source est complète et gratuite à vie : solveur 3D & FEM 2D, Eurocodes, 15 modèles métiers et exports — aucun compte, aucun bridage sur le nombre de nœuds ou de barres, aucune donnée envoyée sur un serveur. Seule l'option Branding Bureau d'Études (29 €/mois) personnalise vos résultats, notes PDF A4 et rapports .docx à l'identité de votre cabinet.",
      }),
    },
  ];
}
