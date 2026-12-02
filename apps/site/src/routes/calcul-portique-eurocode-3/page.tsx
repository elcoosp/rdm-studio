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
import { buildPortalFaq } from "../../lib/guideContent";

/**
 * `/calcul-portique-eurocode-3` — programmatic SEO landing page: portique
 * plane en acier, poteau HEA 200 en flexion-compression (EN 1993-1-1
 * §6.3.1 flambement + §6.61/6.62 interaction). Exemple chiffré issu du
 * catalogue EN 10365 du moteur.
 *
 * v3.1.0 — rebuilt on the shared Swiss Metrology guide primitives with a
 * native SSR SVG schematic of the portal frame. The localized `en` / `de` /
 * `es` routes are thin wrappers rendering this component.
 */

export default function CalculPortiquePage(): React.ReactElement {
  return (
    <I18nProvider i18n={siteI18n}>
      <article className="mx-auto max-w-6xl px-4 py-12 sm:px-6">
        <GuideHeroHeader
          breadcrumb={i18n._({ id: "site.calc.portal.breadcrumb", message: "Calcul de portique Eurocode 3" })}
          eyebrow={i18n._({ id: "site.calc.portal.eyebrow", message: "EN 1993-1-1 · flexion-compression" })}
          title={
            <Trans
              id="site.calc.portal.h1"
              message="Calcul de portique selon l'Eurocode 3 — poteau en flexion-compression (6.61/6.62)"
            />
          }
          intro={
            <Trans
              id="site.calc.portal.intro"
              message="Méthode de vérification d'un poteau de portique HEA 200 en compression et flexion : flambement χy (§6.3.1), résistance plastique Mc,Rd, interaction 6.61, sensibilité P-Δ (αcr) — avec l'exemple chiffré complet que l'atelier RDM Studio recalcule en moins de 20 ms dans votre navigateur."
            />
          }
          coordinate="HEA 200 · IPE 300 · S235JR · portée 18 m"
        />

        <SeoCta template="portal-frame" />

        <SchematicDiagram system="portal-frame" />

        <ParameterGrid
          title={i18n._({ id: "site.calc.portal.params.title", message: "Modèle et charges" })}
          items={[
            { label: i18n._({ id: "site.calc.portal.param.column", message: "Poteau" }), value: "HEA 200" },
            { label: i18n._({ id: "site.calc.portal.param.rafter", message: "Traverse" }), value: "IPE 300" },
            { label: i18n._({ id: "site.calc.portal.param.material", message: "Acier" }), value: "S235JR", unit: "fy = 235 MPa" },
            { label: i18n._({ id: "site.calc.portal.param.span", message: "Portée" }), value: "18,0", unit: "m" },
            { label: i18n._({ id: "site.calc.portal.param.Lcr", message: "Lcr,y" }), value: "4,00", unit: "m" },
            { label: i18n._({ id: "site.calc.portal.param.NEd", message: "NEd" }), value: "180", unit: "kN" },
            { label: i18n._({ id: "site.calc.portal.param.MEd", message: "MEd" }), value: "45,0", unit: "kN·m" },
            { label: i18n._({ id: "site.calc.portal.param.section", message: "Section A / Wpl,y" }), value: "53,8 / 430", unit: "cm² / cm³" },
          ]}
        />

        <CalculationStep
          number={1}
          clause="EN 1993-1-1 §6.3.1"
          title={<Trans id="site.calc.portal.s2.title" message="2. Flambement d'axe fort — §6.3.1" />}
        >
          <p className="mb-2">
            <Trans
              id="site.calc.portal.s1.body"
              message="Portique 18 m encastré-articulé : traverse IPE 300, poteaux HEA 200 (S235JR, catalogue EN 10365 : A = 53,8 cm², Iy = 3 690 cm⁴, Wpl,y = 430 cm³). Élancement effectif du poteau Lcr,y = 4,00 m (vent brisé par le panneau rigide). Sollicitations ELU au pied de poteau encastré : NEd = 180 kN (compression), MEd = 45 kN·m en tête."
            />
          </p>
          <p className="mb-2">
            <Trans
              id="site.calc.portal.s2.body"
              message="Force critique d'Euler, élancement normalisé (courbe b, α = 0,34), puis abaque de Perry :"
            />
          </p>
          <CopyableFormula id="portal-f1" label={i18n._({ id: "site.calc.portal.f1", message: "Ncr,y = π²·E·Iy / Lcr² = π² × 210 000 × 3 690 cm⁴ / 4,00² = 4 778 kN" })} />
          <CopyableFormula id="portal-f2" label={i18n._({ id: "site.calc.portal.f2", message: "λ̄y = √(A·fy / Ncr,y) = √(53,8 × 23 500 / 4 778 000) ≈ 0,51" })} />
          <CopyableFormula id="portal-f3" label={i18n._({ id: "site.calc.portal.f3", message: "χy = 0,878 (courbe b) → Nb,Rd = χy·A·fy/γM1 = 1 109,8 kN → ηN = 180 / 1 110 = 0,16" })} />
        </CalculationStep>

        <CalculationStep
          number={2}
          clause="EN 1993-1-1 §6.61"
          title={<Trans id="site.calc.portal.s3.title" message="3. Interaction flexion-compression — équation 6.61" />}
        >
          <p className="mb-2">
            <Trans
              id="site.calc.portal.s3.body"
              message="Résistance plastique de traverse/poteau et interaction simplifiée (facteur d'équivalence et moment du 2nd ordre pris à kyy = 1,0 par prudence ; le CalcTrace détaille la valeur exacte de Cmy,C0 et kyy) :"
            />
          </p>
          <CopyableFormula id="portal-f4" label={i18n._({ id: "site.calc.portal.f4", message: "Mc,Rd = Wpl,y · fy / γM0 = 430 cm³ × 235 MPa = 101,1 kN·m" })} />
          <CopyableFormula id="portal-f5" label={i18n._({ id: "site.calc.portal.f5", message: "NEd / Nb,Rd + kyy · MEd / Mc,Rd = 0,16 + 1,0 × 45 / 101,1 = 0,61 ≤ 1,00 → conforme" })} />
        </CalculationStep>

        <CalculationStep
          number={3}
          clause="EN 1993-1-1 §5.2.1"
          title={<Trans id="site.calc.portal.s4.title" message="4. Sensibilité au 2nd ordre (P-Δ)" />}
        >
          <p className="mb-2">
            <Trans
              id="site.calc.portal.s4.body"
              message="Le portique contreventé en encastré-articulé doit montrer αcr ≥ 10 pour s'affranchir du 2nd ordre :"
            />
          </p>
          <CopyableFormula id="portal-f6" label={i18n._({ id: "site.calc.portal.f6", message: "αcr = Fcr / FEd — si αcr ≥ 10 : analyse 1er ordre ; si 3 ≤ αcr < 10 : P-Δ requis" })} />
          <p className="mt-2">
            <Trans
              id="site.calc.portal.s4.body2"
              message="Le solveur calcule le flambement linéaire global λcr (premier mode du système complet : poteaux + traverse) et, si nécessaire, reformule la raideur en [Ke + Kg(N)] pour intégrer le 2nd ordre géométrique directement dans la matrice."
            />
          </p>
        </CalculationStep>

        <ParameterGrid
          title={i18n._({ id: "site.calc.portal.recap.title", message: "Récapitulatif" })}
          badge="output"
          items={[
            { label: i18n._({ id: "site.calc.portal.row.buckling", message: "Flambement §6.3.1" }), value: "η = 0,16", unit: "180 / 1 109,8" },
            { label: i18n._({ id: "site.calc.portal.row.bending", message: "Flexion §6.2.5" }), value: "η = 0,45", unit: "45,0 / 101,1" },
            { label: i18n._({ id: "site.calc.portal.row.interaction", message: "Interaction 6.61 (kyy = 1,0)" }), value: "η = 0,61", unit: "≤ 1,00" },
          ]}
        />

        <BackToGuides href="#modeles" />
        <RelatedGuidesGrid current="portal" />

        <DocsHandoff path="/guides/ec3-check-and-optimizer/" />
        <h2 className="mt-10 text-[20px] font-semibold text-ink-primary">
          <Trans id="site.calc.faq.title" message="Questions fréquentes" />
        </h2>
        <FaqList items={buildPortalFaq()} />
      </article>
    </I18nProvider>
  );
}
