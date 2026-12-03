/**
 * Shared Eurocode calculation-guide content (v3.1.0) — the single source of
 * truth for the 4 programmatic SEO guides (IPE, portal, naval cradle, timber)
 * across all 4 locales (`fr`, `en`, `de`, `es`).
 *
 * The FAQ arrays used to live as local functions inside each `page.tsx` AND
 * were duplicated verbatim (in French only) inside each `page.server.ts` for
 * the `FAQPage` JSON-LD — that copy-paste drift broke locale fidelity on the
 * `de` / `es` guide routes (their `page.server.ts` emitted no JSON-LD at all).
 * They are now centralized here so the visible `<FaqList>` and the
 * `FAQPage` / `TechArticle` / `HowTo` structured data render the exact same
 * localized strings.
 *
 * Every string is a Lingui runtime call (`i18n._`) with an explicit id; the
 * `message` is the French source. All msgids are reused verbatim from the
 * existing guide `page.tsx` bodies (h1, intro, section titles/bodies,
 * breadcrumb) so NO new translation entries are required for the structured
 * data — the compiled catalogs already carry `en` / `de` / `es` `msgstr`.
 */
import { i18n } from "@lingui/core";
import { pairedRoute, type SiteLocale } from "./i18nRoutes";
import { BRAND } from "@rdm-studio/ui/brand";

export type GuideKey = "ipe" | "portal" | "naval" | "timber";

export const GUIDE_KEYS: readonly GuideKey[] = ["ipe", "portal", "naval", "timber"] as const;

/** FR-canonical route slug for each guide (the `LOCALE_ROUTE_PAIRS` `fr` value). */
const GUIDE_FR_SLUGS: Record<GuideKey, string> = {
  ipe: "/calcul-poutre-ipe",
  portal: "/calcul-portique-eurocode-3",
  naval: "/calcul-berceau-levage-naval",
  timber: "/calcul-poutre-bois-eurocode-5",
};

/** Localized route path for a guide in a given locale. */
export function guidePath(key: GuideKey, locale: SiteLocale): string {
  return pairedRoute(GUIDE_FR_SLUGS[key], locale);
}

export interface GuideFaqItem {
  q: string;
  a: string;
}

// ─── FAQ builders (verbatim msgids from the guide page.tsx files) ─────────────

export function buildIpeFaq(): GuideFaqItem[] {
  return [
    {
      q: i18n._({
        id: "site.calc.ipe.faq.wel.q",
        message: "Quelle différence entre Wel,y et Wpl,y pour une poutre IPE ?",
      }),
      a: i18n._({
        id: "site.calc.ipe.faq.wel.a",
        message:
          "Wel,y (module élastique) pilote la contrainte élastique σ = M/Wel, utilisée pour les classes 3 et 4 ou la vérification ELS. Wpl,y (module plastique) pilote Mc,Rd = Wpl,y·fy/γM0 pour les sections de classe 1 ou 2 — c'est le cas des IPE laminés en flexion forte axe : la fibre tendue peut plastifier, le moment résistant est d'environ 13 à 15 % supérieur.",
      }),
    },
    {
      q: i18n._({
        id: "site.calc.ipe.faq.deflection.q",
        message: "Comment vérifier la flèche d'une poutre IPE selon l'Eurocode 3 ?",
      }),
      a: i18n._({
        id: "site.calc.ipe.faq.deflection.a",
        message:
          "L'EN 1993-1-1 ne fixe pas de limite numérique : le tableau 7.2 de l'EN 1993-1-1 renvoie à l'Annexe nationale. En pratique courante en France, on retient w ≤ L/250 (éléments standard) à L/500 (éléments fragiles, matériaux de couverture sensibles) sous combinaison caractéristique ELS. {brandName} affiche ces deux limites avec le rapport w/L calculé.",
        values: { brandName: BRAND.name },
      }),
    },
    {
      q: i18n._({
        id: "site.calc.ipe.faq.web.q",
        message: "Le voilement de l'âme doit-il être vérifié pour un IPE ?",
      }),
      a: i18n._({
        id: "site.calc.ipe.faq.web.a",
        message:
          "Pour un IPE laminé soumis à la flexion simple, les âmes restent dans le domaine non-voilé (limites de classe respectées pour fy ≤ 460 MPa) sauf charges localisées très élevées ou cisaillement dominant : la vérification VEd/Vpl,Rd et la ripage de l'âme (§6.2.7) restent néanmoins calculées par l'atelier.",
      }),
    },
    {
      q: i18n._({
        id: "site.calc.ipe.faq.ltb.q",
        message: "La poutre IPE doit-elle être vérifiée au déversement ?",
      }),
      a: i18n._({
        id: "site.calc.ipe.faq.ltb.a",
        message:
          "Oui dès que la compression n'est pas bridée latéralement : la vérification §6.3.2 avec χLT s'applique (LTB). Sur la poutre d'exemple, un pontage ou un béton de dallage connecté empêche le déversement ; sans bridage, {brandName} calcule automatiquement Mcr, λ̄LT et χLT avec la méthode 1 ou 2 au choix.",
        values: { brandName: BRAND.name },
      }),
    },
  ];
}

export function buildPortalFaq(): GuideFaqItem[] {
  return [
    {
      q: i18n._({
        id: "site.calc.portal.faq.interaction.q",
        message: "Quand l'interaction 6.61 ou 6.62 s'applique-t-elle ?",
      }),
      a: i18n._({
        id: "site.calc.portal.faq.interaction.a",
        message:
          "L'équation 6.61 (NEd/MEd, profilés laminés, torsion négligeable) couvre le déversement pour sections bi-symétriques en flexion simple axe, la 6.62 la flexion bi-axiale. On choisit la plus défavorable des deux ; {brandName} calcule les deux taux et retient le maximum, avec le détail kyy/kyz et les facteurs d'équivalence Cmy,C0 traçables dans le CalcTrace.",
        values: { brandName: BRAND.name },
      }),
    },
    {
      q: i18n._({
        id: "site.calc.portal.faq.pdelta.q",
        message: "Comment le P-Δ est-il pris en compte dans un portique ?",
      }),
      a: i18n._({
        id: "site.calc.portal.faq.pdelta.a",
        message:
          "Par le coefficient αcr = Fcr/FEd (EN 1993-1-1 §5.2.1) : si αcr ≥ 10 (portiques contreventés) l'analyse du 1er ordre suffit ; entre 3 et 10, l'EN 1990 §5.1.4 (H) ou une analyse du 2nd ordre s'impose. Le solveur {brandName} calcule λcr (flambement linéaire global) et l'option P-Δ ajoute la raideur géométrique [Kg(N)] au système [Ke + Kg(N)]·u = F.",
        values: { brandName: BRAND.name },
      }),
    },
    {
      q: i18n._({
        id: "site.calc.portal.faq.curve.q",
        message: "Quelle courbe de flambement pour un HEA laminé ?",
      }),
      a: i18n._({
        id: "site.calc.portal.faq.curve.a",
        message:
          "Pour le flambement d'axe fort (y-y) d'un laminé en S235 avec h/b ≤ 1,2 (cas du HEA 200 : 190/200), l'annexe tabulaire du §6.3.1.2 donne la courbe b (αimp = 0,34) pour t ≤ 100 mm ; l'axe faible (z-z) prend la courbe c. {brandName} sélectionne la courbe automatiquement selon h/b, tf et l'acier.",
        values: { brandName: BRAND.name },
      }),
    },
  ];
}

export function buildNavalFaq(): GuideFaqItem[] {
  return [
    {
      q: i18n._({
        id: "site.calc.naval.faq.accel.q",
        message: "Quelles accélérations retenir pour un transport naval ou un levage ?",
      }),
      a: i18n._({
        id: "site.calc.naval.faq.accel.a",
        message:
          "Pour le levage, l'EN 13001 ou les coefficients d'amplification dynamique du manutentionnaire (φ = 1,2 à 1,4 selon la grue et le marnage) majorent g selon l'axe vertical. Pour le transport maritime, les règles de transport (DNV-ST-N001, Cargo Resistance) donnent (ax, ay, az) en fraction de g selon la zone de mer. {brandName} modélise ces champs comme des accélérations volumiques (ax, ay, az) × g appliquées à toute la structure, puis génère les combinaisons EN 1990 associées.",
        values: { brandName: BRAND.name },
      }),
    },
    {
      q: i18n._({
        id: "site.calc.naval.faq.combine.q",
        message: "Comment combiner les accélérations entre elles ?",
      }),
      a: i18n._({
        id: "site.calc.naval.faq.combine.a",
        message:
          "Chaque accélération devient une action variable : la combinaison fondamentale type devient G + az·g + ψ0,1·ay·g (+ ψ0,2·ax·g), avec les ψ0 issus des règles de transport ou fixés par l'ingénieur. L'atelier les traite comme des cas de charge classiques : 6.10, 6.10a/b avec groupes d'actions, y compris l'inversion de signe (deux gisements par accélération).",
      }),
    },
    {
      q: i18n._({
        id: "site.calc.naval.faq.material.q",
        message: "S355 ou aluminium 6061-T6 pour un berceau de levage ?",
      }),
      a: i18n._({
        id: "site.calc.naval.faq.material.a",
        message:
          "L'acier S355 offre une limite élastique de 355 MPa et une bonne résilience à froid (J2/K2) ; l'alu 6061-T6 (EN 1999-1-1, fo = 250 MPa, fu = 290 MPa) s'impose quand la masse embarquée prime (pont, structure soudable TIG/MIG). {brandName} vérifie les deux dans le même modèle : EN 1993-1-1 pour l'acier, EN 1999-1-1 (sections classes, soudabilité, facteurs ω) pour l'aluminium.",
        values: { brandName: BRAND.name },
      }),
    },
  ];
}

export function buildTimberFaq(): GuideFaqItem[] {
  return [
    {
      q: i18n._({
        id: "site.calc.timber.faq.kmod.q",
        message: "À quoi servent kmod et γM dans l'Eurocode 5 ?",
      }),
      a: i18n._({
        id: "site.calc.timber.faq.kmod.a",
        message:
          "kmod (EN 1995-1-1 §3.1.3, tableau 3.1) réduit la résistance selon la classe de service (humidité) et la durée de charge : 0,8 pour du GL24h en classe 1 à charge moyenne-terme. γM (tableau 2.3) vaut 1,3 pour le bois lamellé-collé. La résistance de calcul devient fm,d = kmod·fm,k/γM = 0,8 × 24 / 1,3 = 14,8 MPa — deux poutres identiques en classe 1 ou classe 3 n'ont pas la même résistance.",
      }),
    },
    {
      q: i18n._({
        id: "site.calc.timber.faq.deflection.q",
        message: "Quelles limites de flèche pour une poutre en bois ?",
      }),
      a: i18n._({
        id: "site.calc.timber.faq.deflection.a",
        message:
          "L'EN 1995-1-1 tableau 7.2 recommande (valeurs indicatives de l'Annexe Nationale) : winst ≤ L/300 à L/500, et wnet,fin ≤ L/150 à L/250 selon la sensibilité des finitions. La flèche finale ufin intègre le fluage via kdef (0,8 pour le GL en classe 1) appliqué aux parts quasi-permanentes des charges.",
      }),
    },
    {
      q: i18n._({
        id: "site.calc.timber.faq.solver.q",
        message: "Comment le solveur vérifie-t-il le bois ?",
      }),
      a: i18n._({
        id: "site.calc.timber.faq.solver.a",
        message:
          "Le solveur calcule les efforts internes (N, V, M) indépendamment du matériau ; la vérification applique ensuite les formules EN 1995-1-1 (6.11 σm,d ≤ fm,d, 6.13 τd ≤ fv.d) avec les propriétés du GL24h/GL28h/GL32h intégrées au catalogue. Le même modèle peut mélanger barreaux acier (EC3), poutres bois (EC5) et poteaux béton (EC2).",
      }),
    },
  ];
}

export function buildGuideFaq(key: GuideKey): GuideFaqItem[] {
  switch (key) {
    case "ipe":
      return buildIpeFaq();
    case "portal":
      return buildPortalFaq();
    case "naval":
      return buildNavalFaq();
    case "timber":
      return buildTimberFaq();
  }
}

// ─── Structured-data metadata (TechArticle / HowTo / BreadcrumbList) ─────────
// Reuses the existing guide h1 / intro / section title+body msgids verbatim so
// no new translation entries are required.

export interface GuideSchemaData {
  key: GuideKey;
  headline: string;
  description: string;
  datePublished: string;
  howToSteps: { name: string; text: string }[];
  faq: GuideFaqItem[];
}

export function buildGuideSchemaData(key: GuideKey): GuideSchemaData {
  switch (key) {
    case "ipe":
      return {
        key,
        headline: i18n._({
          id: "site.calc.ipe.h1",
          message: "Calcul de poutre IPE selon l'Eurocode 3 — flexion, cisaillement et flèche",
        }),
        description: i18n._({
          id: "site.calc.ipe.intro",
          message:
            "Méthode complète de vérification d'une poutre métallique IPE (catalogue EN 10365) en flexion simple : résistance plastique Mc,Rd, effort tranchant Vpl,Rd et flèche ELS, avec un exemple chiffré de bout en bout — exactement ce que reproduit {brandName} sur votre poste, sans cloud.",
          values: { brandName: BRAND.name },
        }),
        datePublished: "2026-11-01",
        howToSteps: [
          {
            name: i18n._({ id: "site.calc.ipe.s1.title", message: "1. Données du problème" }),
            text: i18n._({
              id: "site.calc.ipe.howto.s1",
              message:
                "Saisie du profilé IPE 300, de l'acier S235 et des charges réparties ELU/ELS.",
            }),
          },
          {
            name: i18n._({ id: "site.calc.ipe.s2.title", message: "2. Efforts internes (ELU)" }),
            text: i18n._({
              id: "site.calc.ipe.howto.s2",
              message: "Calcul du moment maximal à mi-portée et de l'effort tranchant sur appui.",
            }),
          },
          {
            name: i18n._({
              id: "site.calc.ipe.s3.title",
              message: "3. Résistance en flexion — EN 1993-1-1 §6.2.5",
            }),
            text: i18n._({
              id: "site.calc.ipe.howto.s3",
              message: "Vérification de la résistance plastique Mc,Rd en flexion forte axe.",
            }),
          },
          {
            name: i18n._({
              id: "site.calc.ipe.s4.title",
              message: "4. Résistance en effort tranchant — §6.2.6",
            }),
            text: i18n._({
              id: "site.calc.ipe.howto.s4",
              message: "Vérification de l'effort tranchant Vpl,Rd de l'âme.",
            }),
          },
          {
            name: i18n._({ id: "site.calc.ipe.s5.title", message: "5. Flèche ELS" }),
            text: i18n._({
              id: "site.calc.ipe.howto.s5",
              message: "Calcul de la flèche élastique et comparaison aux limites ELS.",
            }),
          },
        ],
        faq: buildIpeFaq(),
      };
    case "portal":
      return {
        key,
        headline: i18n._({
          id: "site.calc.portal.h1",
          message:
            "Calcul de portique selon l'Eurocode 3 — poteau en flexion-compression (6.61/6.62)",
        }),
        description: i18n._({
          id: "site.calc.portal.intro",
          message:
            "Méthode de vérification d'un poteau de portique HEA 200 en compression et flexion : flambement χy (§6.3.1), résistance plastique Mc,Rd, interaction 6.61, sensibilité P-Δ (αcr) — avec l'exemple chiffré complet que l'atelier {brandName} recalcule en moins de 20 ms dans votre navigateur.",
          values: { brandName: BRAND.name },
        }),
        datePublished: "2026-11-01",
        howToSteps: [
          {
            name: i18n._({ id: "site.calc.portal.s1.title", message: "1. Modèle et charges" }),
            text: i18n._({
              id: "site.calc.portal.howto.s1",
              message: "Modèle du portique 18 m et sollicitations ELU du poteau HEA 200.",
            }),
          },
          {
            name: i18n._({
              id: "site.calc.portal.s2.title",
              message: "2. Flambement d'axe fort — §6.3.1",
            }),
            text: i18n._({
              id: "site.calc.portal.howto.s2",
              message: "Calcul du flambement d'axe fort χy et de la résistance Nb,Rd.",
            }),
          },
          {
            name: i18n._({
              id: "site.calc.portal.s3.title",
              message: "3. Interaction flexion-compression — équation 6.61",
            }),
            text: i18n._({
              id: "site.calc.portal.howto.s3",
              message: "Vérification de l'interaction flexion-compression 6.61.",
            }),
          },
          {
            name: i18n._({
              id: "site.calc.portal.s4.title",
              message: "4. Sensibilité au 2nd ordre (P-Δ)",
            }),
            text: i18n._({
              id: "site.calc.portal.howto.s4",
              message: "Analyse de la sensibilité au second ordre P-Δ via αcr.",
            }),
          },
        ],
        faq: buildPortalFaq(),
      };
    case "naval":
      return {
        key,
        headline: i18n._({
          id: "site.calc.naval.h1",
          message: "Calcul de berceau de levage naval — accélérations (ax, ay, az) × g et S355",
        }),
        description: i18n._({
          id: "site.calc.naval.intro",
          message:
            "Dimensionner un berceau de transport/levage, c'est transformer un champ d'accélération en charges ELU puis vérifier les transverses en flexion. Méthode EN 1990 + EN 1993-1-1 avec l'exemple chiffré d'un colis de 12 t levé à az = 1,3 g — le type de modèle que {brandName} résout localement, accélération volumique comprise.",
          values: { brandName: BRAND.name },
        }),
        datePublished: "2026-11-01",
        howToSteps: [
          {
            name: i18n._({
              id: "site.calc.naval.s1.title",
              message: "1. Du champ d'accélération aux actions ELU",
            }),
            text: i18n._({
              id: "site.calc.naval.howto.s1",
              message: "Transformation du champ d'accélération (ax, ay, az) × g en actions ELU.",
            }),
          },
          {
            name: i18n._({
              id: "site.calc.naval.s2.title",
              message: "2. Sollicitations du transverse (IPE 200 S355, L = 2,40 m)",
            }),
            text: i18n._({
              id: "site.calc.naval.howto.s2",
              message: "Sollicitations du transverse IPE 200 sous charge concentrée.",
            }),
          },
          {
            name: i18n._({
              id: "site.calc.naval.s3.title",
              message: "3. Vérification EN 1993-1-1 (S355J2, γM0 = 1,0)",
            }),
            text: i18n._({
              id: "site.calc.naval.howto.s3",
              message: "Vérification EN 1993-1-1 du transverse en S355 (classe 1).",
            }),
          },
        ],
        faq: buildNavalFaq(),
      };
    case "timber":
      return {
        key,
        headline: i18n._({
          id: "site.calc.timber.h1",
          message: "Calcul de poutre bois selon l'Eurocode 5 — GL24h, kmod, flèches et fluage",
        }),
        description: i18n._({
          id: "site.calc.timber.intro",
          message:
            "Vérifier une poutre en lamellé-collé GL24h selon l'EN 1995-1-1 : résistance en flexion fm,d (kmod × fm,k / γM), cisaillement fv,d, flèches instantanée winst et finale ufin avec fluage kdef. Exemple chiffré complet — le multi-matériaux que {brandName} vérifie dans le même modèle que l'acier et le béton.",
          values: { brandName: BRAND.name },
        }),
        datePublished: "2026-11-01",
        howToSteps: [
          {
            name: i18n._({ id: "site.calc.timber.s1.title", message: "1. Données" }),
            text: i18n._({
              id: "site.calc.timber.howto.s1",
              message: "Données GL24h, section 160×320, kmod et γM.",
            }),
          },
          {
            name: i18n._({
              id: "site.calc.timber.s2.title",
              message: "2. Sollicitations et résistances (ELU)",
            }),
            text: i18n._({
              id: "site.calc.timber.howto.s2",
              message: "Sollicitations ELU et vérifications flexion/cisaillement.",
            }),
          },
          {
            name: i18n._({
              id: "site.calc.timber.s3.title",
              message: "3. Flèches ELS — instantanée et finale (fluage kdef)",
            }),
            text: i18n._({
              id: "site.calc.timber.howto.s3",
              message: "Flèches instantanée et finale avec fluage kdef.",
            }),
          },
        ],
        faq: buildTimberFaq(),
      };
  }
}
