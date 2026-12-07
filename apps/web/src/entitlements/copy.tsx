import { t } from "@lingui/core/macro";
import type { FeatureId, PlanTierId } from "./feature";
import type { FeatureMetricKey } from "./catalog";
export function featureDeliverable(id: FeatureId): string {
  switch (id) {
    case "note_signable_export":
      return t`Note de calcul vectorielle PDF/A4 + Word .docx avec sceau SHA-256 et sans filigrane`;
    case "custom_firm_branding":
      return t`Logo du cabinet, cartouche personnalisé et visa ingénieur sur chaque note de calcul`;
    case "bim_interop_pro":
      return t`Export structurel IFC4 + SAF prêt pour la coordination BIM`;
    case "connections_ec3":
      return t`Vérification complète EN 1993-1-8 : platines d'about, attaches, pieds de poteaux et goussets`;
    case "second_order_p_delta":
      return t`Analyse non-linéaire géométrique P-Δ et courbe de capacité Pushover`;
    case "dynamics_seismic_ec8":
      return t`Spectre de réponse modal (CQC/SRSS) et intégration temporelle Newmark-β (EN 1998)`;
    case "fire_design_ec3":
      return t`Vérification de résistance au feu R30–R120 selon l'EN 1993-1-2`;
    case "geotech_foundations_ec7":
      return t`Dimensionnement des semelles (portance, glissement, tassement et poinçonnement EN 1997-1 / EC2)`;
    case "section_optimizer":
      return t`Optimisation automatique multi-critères des profilés (frontière de Pareto masse / taux)`;
    case "shared_firm_libraries":
      return t`Bibliothèques d'entreprise verrouillées (matériaux, profilés et ancrages approuvés)`;
  }
}
export function featureRoi(id: FeatureId): string {
  switch (id) {
    case "note_signable_export":
      return t`Gagnez ~3 h par note de calcul — générez des livrables prêts pour bureau de contrôle en 1 clic.`;
    case "custom_firm_branding":
      return t`Livrez des dossiers clients à l'identité exacte de votre bureau d'études, sans retouche manuelle.`;
    case "bim_interop_pro":
      return t`Transmettez vos barres, profilés et efforts au coordinateur BIM sans ressaisie.`;
    case "connections_ec3":
      return t`Dimensionnez et justifiez chaque assemblage directement dans le modèle 3D, sans logiciel externe.`;
    case "second_order_p_delta":
      return t`Capturez l'amplification des efforts du second ordre que le calcul linéaire ignore.`;
    case "dynamics_seismic_ec8":
      return t`Conduisez vos études sismiques et transitoires dans le même atelier, sans suite séparée.`;
    case "fire_design_ec3":
      return t`Justifiez la tenue au feu de vos profilés métalliques sans outil dédié supplémentaire.`;
    case "geotech_foundations_ec7":
      return t`Calculez vos fondations et le ferraillage directement depuis la descente de charges du solveur.`;
    case "section_optimizer":
      return t`Laissez l'optimiseur proposer les profilés les plus légers conformes à l'Eurocode 3.`;
    case "shared_firm_libraries":
      return t`Garantissez que chaque ingénieur utilise les catalogues et hypothèses validés par le cabinet.`;
  }
}
export function metricLabel(key: FeatureMetricKey, value: number): string {
  switch (key) {
    case "pdf_pages":
      return value > 0 ? t`Note A4 de ${value} pages prête` : t`Note de calcul A4 prête`;
    case "members":
      return value > 0 ? t`${value} barre(s) dans le modèle actif` : t`Modèle 3D actif prêt`;
    case "joints":
      return value > 0 ? t`${value} assemblage(s) dans le modèle actif` : t`Modèle 3D actif prêt`;
    case "footings":
      return value > 0 ? t`${value} semelle(s) dans le modèle actif` : t`Modèle 3D actif prêt`;
    case "modes":
      return value > 0 ? t`${value} mode(s) propre(s) extrait(s)` : t`Analyse modale prête`;
    case "sections":
      return value > 0 ? t`${value} section(s) candidate(s) à l'optimisation` : t`Catalogue prêt`;
    case "none":
      return t`Modèle actif prêt`;
  }
}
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

export function featureClause(id: FeatureId): string {
  switch (id) {
    case "note_signable_export":
      return t`PDF A4 vectoriel + Word .docx + sceau SHA-256`;
    case "custom_firm_branding":
      return t`Logo cabinet + cartouche + visa ingénieur`;
    case "bim_interop_pro":
      return t`Export structurel IFC4 + SAF`;
    case "connections_ec3":
      return t`EN 1993-1-8 (platines, attaches, pieds de poteaux, goussets)`;
    case "second_order_p_delta":
      return t`EN 1993-1-1 non-linéaire P-Δ + Pushover`;
    case "dynamics_seismic_ec8":
      return t`EN 1998 (modal CQC/SRSS + temporel Newmark)`;
    case "fire_design_ec3":
      return t`EN 1993-1-2 (résistance au feu R30–R120)`;
    case "geotech_foundations_ec7":
      return t`EN 1997-1 / EC2 (portance, glissement, tassement)`;
    case "section_optimizer":
      return t`Optimisation multi-critères des profilés`;
    case "shared_firm_libraries":
      return t`Packs matériaux/profilés/ancrages verrouillés + visa`;
  }
}
