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
import { buildIpeFaq } from "../../lib/guideContent";

/**
 * `/calcul-poutre-ipe` — programmatic Eurocode SEO landing page: flexion
 * simple d'une poutre IPE (EN 1993-1-1 §6.2), résistance en flexion et en
 * effort tranchant, flèche ELS. Exemple chiffré : IPE 300 S235 (catalogue
 * EN 10365 embarqué du moteur), L = 6,0 m, qELU = 15 kN/m, qELS = 10 kN/m.
 *
 * v3.1.0 — rebuilt on the shared Swiss Metrology guide primitives
 * (`GuideHeroHeader`, `ParameterGrid`, `CalculationStep`, `SchematicDiagram`,
 * `RelatedGuidesGrid`) with a native SSR SVG schematic of the simply
 * supported beam. The localized `en` / `de` / `es` routes are thin wrappers
 * that activate their locale and render this component verbatim — the FAQ
 * comes from the shared `buildIpeFaq()` so the visible `<FaqList>` and the
 * `FAQPage` JSON-LD (`page.server.ts`) stay in lockstep.
 */

export default function CalculPoutreIpePage(): React.ReactElement {
  return (
    <I18nProvider i18n={siteI18n}>
      <article className="mx-auto max-w-6xl px-4 py-12 sm:px-6">
        <GuideHeroHeader
          breadcrumb={i18n._({ id: "site.calc.ipe.breadcrumb", message: "Calcul de poutre IPE" })}
          eyebrow={i18n._({ id: "site.calc.ipe.eyebrow", message: "EN 1993-1-1 · flexion simple" })}
          title={
            <Trans
              id="site.calc.ipe.h1"
              message="Calcul de poutre IPE selon l'Eurocode 3 — flexion, cisaillement et flèche"
            />
          }
          intro={
            <Trans
              id="site.calc.ipe.intro"
              message="Méthode complète de vérification d'une poutre métallique IPE (catalogue EN 10365) en flexion simple : résistance plastique Mc,Rd, effort tranchant Vpl,Rd et flèche ELS, avec un exemple chiffré de bout en bout — exactement ce que reproduit RDM Studio sur votre poste, sans cloud."
            />
          }
          coordinate="IPE 300 · S235JR · L = 6,00 m · qELU = 15 kN/m"
        />

        <SeoCta template="continuous-beam" />

        <SchematicDiagram system="ipe-beam" />

        <ParameterGrid
          title={i18n._({ id: "site.calc.ipe.params.title", message: "Données du problème" })}
          items={[
            { label: i18n._({ id: "site.calc.ipe.param.profile", message: "Profilé" }), value: "IPE 300" },
            { label: i18n._({ id: "site.calc.ipe.param.material", message: "Acier" }), value: "S235JR", unit: "fy = 235 MPa" },
            { label: i18n._({ id: "site.calc.ipe.param.span", message: "Portée" }), value: "6,00", unit: "m" },
            { label: i18n._({ id: "site.calc.ipe.param.Wply", message: "Wpl,y" }), value: "628,4", unit: "cm³" },
            { label: i18n._({ id: "site.calc.ipe.param.Iy", message: "Iy" }), value: "8 356", unit: "cm⁴" },
            { label: i18n._({ id: "site.calc.ipe.param.qelu", message: "Charge ELU" }), value: "15", unit: "kN/m" },
            { label: i18n._({ id: "site.calc.ipe.param.qels", message: "Charge ELS" }), value: "10", unit: "kN/m" },
            { label: i18n._({ id: "site.calc.ipe.param.support", message: "Appuis" }), value: "2 × simple" },
          ]}
        />

        <CalculationStep
          number={1}
          clause="EN 10365"
          title={<Trans id="site.calc.ipe.s1.title" message="1. Données du problème" />}
        >
          <p className="mb-2">
            <Trans
              id="site.calc.ipe.s1.body"
              message="Poutre isostatique IPE 300 en S235JR (fy = 235 MPa, E = 210 GPa, catalogue EN 10365 : Wpl,y = 628,4 cm³, Iy = 8 356 cm⁴), portée L = 6,00 m, appuis simples, pontage latéral continu (pas de déversement). Charges réparties : ELU q = 15 kN/m, ELS caractéristique q = 10 kN/m."
            />
          </p>
        </CalculationStep>

        <CalculationStep
          number={2}
          clause="EN 1990 §6.4.3"
          title={<Trans id="site.calc.ipe.s2.title" message="2. Efforts internes (ELU)" />}
        >
          <p className="mb-2">
            <Trans
              id="site.calc.ipe.s2.body"
              message="Poutre sur deux appuis sous charge uniforme — moment sur appui nul, moment maximal à mi-portée :"
            />
          </p>
          <CopyableFormula id="ipe-f1" label={i18n._({ id: "site.calc.ipe.f1", message: "MEd = q·L² / 8 = 15 × 6,00² / 8 = 67,50 kN·m" })} />
          <CopyableFormula id="ipe-f2" label={i18n._({ id: "site.calc.ipe.f2", message: "VEd = q·L / 2 = 15 × 6,00 / 2 = 45,0 kN" })} />
        </CalculationStep>

        <CalculationStep
          number={3}
          clause="EN 1993-1-1 §6.2.5"
          title={<Trans id="site.calc.ipe.s3.title" message="3. Résistance en flexion — EN 1993-1-1 §6.2.5" />}
        >
          <p className="mb-2">
            <Trans
              id="site.calc.ipe.s3.body"
              message="L'IPE 300 laminé est de classe 1 en flexion forte axe : le moment résistant plastique s'applique (γM0 = 1,0) :"
            />
          </p>
          <CopyableFormula id="ipe-f3" label={i18n._({ id: "site.calc.ipe.f3", message: "Mc,Rd = Wpl,y · fy / γM0 = 628,4 cm³ × 235 MPa = 147,7 kN·m" })} />
          <CopyableFormula id="ipe-f4" label={i18n._({ id: "site.calc.ipe.f4", message: "η flexion = MEd / Mc,Rd = 67,50 / 147,7 = 0,46 ≤ 1,00 → conforme" })} />
          <p className="mt-2">
            <Trans
              id="site.calc.ipe.s3.body2"
              message="Le taux de travail de 46 % laisse une réserve confortable ; le passage au S275 ou l'IPE 240 deviennent des candidats d'optimisation — l'optimiseur Pareto de l'atelier les classe par masse et taux EC3 en un clic."
            />
          </p>
        </CalculationStep>

        <CalculationStep
          number={4}
          clause="EN 1993-1-1 §6.2.6"
          title={<Trans id="site.calc.ipe.s4.title" message="4. Résistance en effort tranchant — §6.2.6" />}
        >
          <p className="mb-2">
            <Trans
              id="site.calc.ipe.s4.body"
              message="Aire de cisaillement de l'âme chargée (η = 1,2 en comparaison conservative), puis résistance plastique :"
            />
          </p>
          <CopyableFormula id="ipe-f5" label={i18n._({ id: "site.calc.ipe.f5", message: "Av = A − 2·b·tf + (tw + 2r)·tf = 2 568 mm² (≥ η·hw·tw)" })} />
          <CopyableFormula id="ipe-f6" label={i18n._({ id: "site.calc.ipe.f6", message: "Vpl,Rd = Av · fy / (√3 · γM0) = 348,4 kN → η cisaillement = 0,13 ≤ 1,00" })} />
          <p className="mt-2">
            <Trans
              id="site.calc.ipe.s4.body2"
              message="VEd = 45 kN < 0,5·Vpl,Rd : pas d'interaction flexion-cisaillement §6.2.8 à vérifier."
            />
          </p>
        </CalculationStep>

        <CalculationStep
          number={5}
          clause="EN 1993-1-1 §7"
          title={<Trans id="site.calc.ipe.s5.title" message="5. Flèche ELS" />}
        >
          <p className="mb-2">
            <Trans
              id="site.calc.ipe.s5.body"
              message="Flèche élastique maximale à mi-portée sous la combinaison caractéristique :"
            />
          </p>
          <CopyableFormula id="ipe-f7" label={i18n._({ id: "site.calc.ipe.f7", message: "w = 5·q·L⁴ / (384·E·Iy) = 5 × 10 × 6,00⁴ / (384 × 210 000 × 8 356 cm⁴) = 9,62 mm" })} />
          <CopyableFormula id="ipe-f8" label={i18n._({ id: "site.calc.ipe.f8", message: "w/L = 1/624 ≤ 1/500 → conforme (1/250 = 24,0 mm)" })} />
        </CalculationStep>

        <ParameterGrid
            title={i18n._({ id: "site.calc.ipe.recap.title", message: "Récapitulatif" })}
            badge="output"
            items={[
              { label: i18n._({ id: "site.calc.ipe.row.bending", message: "Flexion §6.61" }), value: "η = 0,46", unit: "67,5 / 147,7" },
              { label: i18n._({ id: "site.calc.ipe.row.shear", message: "Cisaillement §6.62" }), value: "η = 0,13", unit: "45,0 / 348,4" },
              { label: i18n._({ id: "site.calc.ipe.row.deflection", message: "Flèche ELS (L/500)" }), value: "η = 0,80", unit: "9,62 / 12,0 mm" },
            ]}
          />

        <BackToGuides href="#modeles" />
        <RelatedGuidesGrid current="ipe" />

        <DocsHandoff path="/guides/ec3-check-and-optimizer/" />
        <h2 className="mt-10 text-[20px] font-semibold text-ink-primary">
          <Trans id="site.calc.faq.title" message="Questions fréquentes" />
        </h2>
        <FaqList items={buildIpeFaq()} />
      </article>
    </I18nProvider>
  );
}
