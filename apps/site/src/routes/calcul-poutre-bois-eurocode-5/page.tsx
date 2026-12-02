import { I18nProvider, Trans } from "@lingui/react";
import { i18n as siteI18n } from "../../i18n/i18n";
import { i18n } from "@lingui/core";
import {
  BackToGuides,
  CalculationStep,
  CopyableFormula,
  DocsHandoff,
  FaqList,
  GuideHeroHeader,
  ParameterGrid,
  RelatedGuidesGrid,
  SeoCta,
  SchematicDiagram,
} from "../../components/seo";
import { buildTimberFaq } from "../../lib/guideContent";

/**
 * `/calcul-poutre-bois-eurocode-5` — programmatic SEO landing page: poutre
 * en bois lamellé-collé GL24h (EN 1995-1-1), kmod/γM, résistance fm,d,
 * cisaillement fv,d et flèches winst/ufin. Exemple chiffré : section
 * 160 × 320 mm, L = 6,0 m, qELU = 6 kN/m, qSLS = 4 kN/m.
 *
 * v3.1.0 — rebuilt on the shared Swiss Metrology guide primitives with a
 * native SSR SVG schematic of the glulam beam and its cross-section.
 */

export default function CalculPoutreBoisPage(): React.ReactElement {
  return (
    <I18nProvider i18n={siteI18n}>
      <article className="mx-auto max-w-6xl px-4 py-12 sm:px-6">
        <GuideHeroHeader
          breadcrumb={i18n._({ id: "site.calc.timber.breadcrumb", message: "Calcul de poutre bois Eurocode 5" })}
          eyebrow={i18n._({ id: "site.calc.timber.eyebrow", message: "EN 1995-1-1 · GL24h · fluage" })}
          title={
            <Trans
              id="site.calc.timber.h1"
              message="Calcul de poutre bois selon l'Eurocode 5 — GL24h, kmod, flèches et fluage"
            />
          }
          intro={
            <Trans
              id="site.calc.timber.intro"
              message="Vérifier une poutre en lamellé-collé GL24h selon l'EN 1995-1-1 : résistance en flexion fm,d (kmod × fm,k / γM), cisaillement fv,d, flèches instantanée winst et finale ufin avec fluage kdef. Exemple chiffré complet — le multi-matériaux que RDM Studio vérifie dans le même modèle que l'acier et le béton."
            />
          }
          coordinate="GL24h · 160×320 mm · L = 6,00 m · classe 1"
        />

        <SeoCta
          template="glulam-beam"
          label={i18n._({
            id: "site.calc.timber.ctaLabel",
            message:
              "Reproduisez ce modèle dans l'atelier : poutre GL24h, kmod et γM, vérifications EN 1995-1-1 (flexion §6.11, cisaillement §6.13) et flèches winst/ufin avec fluage kdef, prêtes à calculer, 100 % sur votre poste.",
          })}
        />

        <SchematicDiagram system="timber-beam" />

        <ParameterGrid
          title={i18n._({ id: "site.calc.timber.params.title", message: "Données" })}
          items={[
            { label: i18n._({ id: "site.calc.timber.param.material", message: "Matériau" }), value: "GL24h", unit: "fm,k = 24 MPa" },
            { label: i18n._({ id: "site.calc.timber.param.section", message: "Section b×h" }), value: "160×320", unit: "mm" },
            { label: i18n._({ id: "site.calc.timber.param.span", message: "Portée" }), value: "6,00", unit: "m" },
            { label: i18n._({ id: "site.calc.timber.param.service", message: "Classe de service" }), value: "1", unit: "couvert, chauffé" },
            { label: i18n._({ id: "site.calc.timber.param.kmod", message: "kmod" }), value: "0,8", unit: "moyenne-terme" },
            { label: i18n._({ id: "site.calc.timber.param.gammaM", message: "γM" }), value: "1,3" },
            { label: i18n._({ id: "site.calc.timber.param.qelu", message: "Charge ELU" }), value: "6,0", unit: "kN/m" },
            { label: i18n._({ id: "site.calc.timber.param.qels", message: "Charge ELS" }), value: "4,0", unit: "kN/m" },
          ]}
        />

        <CalculationStep
          number={1}
          clause="EN 1995-1-1 §3.1.3"
          title={<Trans id="site.calc.timber.s1.title" message="1. Données" />}
        >
          <p className="mb-2">
            <Trans
              id="site.calc.timber.s1.body"
              message="Poutre isostatique GL24h (fm,k = 24 MPa, fvk = 3,5 MPa, E0,mean = 11 500 MPa) section 160 × 320 mm, portée L = 6,00 m, classe de service 1 (couvert, chauffé), charge moyenne-terme (kmod = 0,8, γM = 1,3, kdef = 0,8). ELU q = 6,0 kN/m, ELS caractéristique q = 4,0 kN/m."
            />
          </p>
          <CopyableFormula id="timber-f1" label={i18n._({ id: "site.calc.timber.f1", message: "fm,d = kmod · fm,k / γM = 0,8 × 24 / 1,3 = 14,77 MPa" })} />
          <CopyableFormula id="timber-f2" label={i18n._({ id: "site.calc.timber.f2", message: "fvd = kmod · fvk / γM = 0,8 × 3,5 / 1,3 = 2,15 MPa" })} />
        </CalculationStep>

        <CalculationStep
          number={2}
          clause="EN 1995-1-1 §6.11 / §6.13"
          title={<Trans id="site.calc.timber.s2.title" message="2. Sollicitations et résistances (ELU)" />}
        >
          <p className="mb-2">
            <Trans
              id="site.calc.timber.s2.body"
              message="Module de flexion Wel = b·h²/6 = 2 731 cm³, effort tranchant sur appui, contraintes de calcul :"
            />
          </p>
          <CopyableFormula id="timber-f3" label={i18n._({ id: "site.calc.timber.f3", message: "MEd = q·L²/8 = 6,0 × 6,00²/8 = 27,0 kN·m → σm,d = MEd/Wel = 9,89 MPa" })} />
          <CopyableFormula id="timber-f4" label={i18n._({ id: "site.calc.timber.f4", message: "σm,d ≤ fm,d : 9,89 ≤ 14,77 MPa → η = 0,67 ≤ 1,00 → conforme (§6.11)" })} />
          <CopyableFormula id="timber-f5" label={i18n._({ id: "site.calc.timber.f5", message: "VEd = q·L/2 = 18,0 kN → τd = 1,5·VEd/(b·h) = 0,53 MPa ≤ fv,d = 2,15 MPa (§6.13)" })} />
        </CalculationStep>

        <CalculationStep
          number={3}
          clause="EN 1995-1-1 §7.2"
          title={<Trans id="site.calc.timber.s3.title" message="3. Flèches ELS — instantanée et finale (fluage kdef)" />}
        >
          <p className="mb-2">
            <Trans
              id="site.calc.timber.s3.body"
              message="Inertie I = b·h³/12 = 4 369 cm⁴, flèche instantanée sous combinaison caractéristique, puis flèche finale intégrant le fluage (kdef = 0,8 sur la part quasi-permanente) :"
            />
          </p>
          <CopyableFormula id="timber-f6" label={i18n._({ id: "site.calc.timber.f6", message: "winst = 5·q·L⁴/(384·E0,mean·I) = 13,4 mm ≤ L/300 = 20,0 mm → conforme" })} />
          <CopyableFormula id="timber-f7" label={i18n._({ id: "site.calc.timber.f7", message: "ufin ≈ winst × (1 + kdef) = 24,2 mm ≈ L/250 = 24,0 mm — en limite, à arbitrer" })} />
          <p className="mt-2">
            <Trans
              id="site.calc.timber.s3.body2"
              message="L'arbitrage final se joue sur la part quasi-permanente réelle des charges (la formule exacte sépare G·(1 + kdef) et Q·(1 + ψ2·kdef)) : c'est précisément le genre de vérification où le CalcTrace de l'atelier affiche chaque coefficient source."
            />
          </p>
        </CalculationStep>

        <ParameterGrid
          title={i18n._({ id: "site.calc.timber.recap.title", message: "Récapitulatif" })}
          badge="output"
          items={[
            { label: i18n._({ id: "site.calc.timber.row.bending", message: "Flexion §6.11" }), value: "η = 0,67", unit: "9,89 / 14,77 MPa" },
            { label: i18n._({ id: "site.calc.timber.row.shear", message: "Cisaillement §6.13" }), value: "η = 0,25", unit: "0,53 / 2,15 MPa" },
            { label: i18n._({ id: "site.calc.timber.row.deflection", message: "Flèche winst (L/300)" }), value: "η = 0,67", unit: "13,4 / 20,0 mm" },
          ]}
        />

        <BackToGuides href="#modeles" />
        <RelatedGuidesGrid current="timber" />

        <DocsHandoff path="/guides/advanced-analyses/" />
        <h2 className="mt-10 text-[20px] font-semibold text-ink-primary">
          <Trans id="site.calc.faq.title" message="Questions fréquentes" />
        </h2>
        <FaqList items={buildTimberFaq()} />
      </article>
    </I18nProvider>
  );
}
