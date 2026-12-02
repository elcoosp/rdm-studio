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
import { buildNavalFaq } from "../../lib/guideContent";

/**
 * `/calcul-berceau-levage-naval` — programmatic SEO landing page: berceau
 * de levage / transport naval sous champs d'accélération (ax, ay, az) × g,
 * transverses IPE 200 en S355, EN 1990 combinaisons + EN 1993-1-1.
 * Exemple chiffré : colis 12 t, az = 1,3 g, ay = 0,4 g.
 *
 * v3.1.0 — rebuilt on the shared Swiss Metrology guide primitives with a
 * native SSR SVG schematic of the lifting cradle.
 */

export default function CalculBerceauNavalPage(): React.ReactElement {
  return (
    <I18nProvider i18n={siteI18n}>
      <article className="mx-auto max-w-6xl px-4 py-12 sm:px-6">
        <GuideHeroHeader
          breadcrumb={i18n._({ id: "site.calc.naval.breadcrumb", message: "Calcul de berceau de levage naval" })}
          eyebrow={i18n._({ id: "site.calc.naval.eyebrow", message: "EN 1990 · DNV-ST-N001 · levage" })}
          title={
            <Trans
              id="site.calc.naval.h1"
              message="Calcul de berceau de levage naval — accélérations (ax, ay, az) × g et S355"
            />
          }
          intro={
            <Trans
              id="site.calc.naval.intro"
              message="Dimensionner un berceau de transport/levage, c'est transformer un champ d'accélération en charges ELU puis vérifier les transverses en flexion. Méthode EN 1990 + EN 1993-1-1 avec l'exemple chiffré d'un colis de 12 t levé à az = 1,3 g — le type de modèle que RDM Studio résout localement, accélération volumique comprise."
            />
          }
          coordinate="IPE 200 · S355J2 · colis 12 t · az = 1,3 g"
        />

        <SeoCta />

        <SchematicDiagram system="naval-cradle" />

        <ParameterGrid
          title={i18n._({ id: "site.calc.naval.params.title", message: "Champ d'accélération et géométrie" })}
          items={[
            { label: i18n._({ id: "site.calc.naval.param.profile", message: "Transverse" }), value: "IPE 200" },
            { label: i18n._({ id: "site.calc.naval.param.material", message: "Acier" }), value: "S355J2", unit: "fy = 355 MPa" },
            { label: i18n._({ id: "site.calc.naval.param.mass", message: "Colis" }), value: "12,0", unit: "t" },
            { label: i18n._({ id: "site.calc.naval.param.span", message: "Longueur transverse" }), value: "2,40", unit: "m" },
            { label: i18n._({ id: "site.calc.naval.param.az", message: "az (levage)" }), value: "1,3", unit: "× g" },
            { label: i18n._({ id: "site.calc.naval.param.ay", message: "ay (roulis)" }), value: "0,4", unit: "× g" },
            { label: i18n._({ id: "site.calc.naval.param.Wply", message: "Wpl,y" }), value: "220,6", unit: "cm³" },
            { label: i18n._({ id: "site.calc.naval.param.gamma", message: "γM0" }), value: "1,0" },
          ]}
        />

        <CalculationStep
          number={1}
          clause="EN 1990 §6.4.3"
          title={<Trans id="site.calc.naval.s1.title" message="1. Du champ d'accélération aux actions ELU" />}
        >
          <p className="mb-2">
            <Trans
              id="site.calc.naval.s1.body"
              message="Colis de m = 12 t posé sur deux transverses (un berceau = 2 appuis linéiques), levage avec coefficient dynamique az = 1,3 g et roulis de manutention ay = 0,4 g. Chaque transverse reprend la moitié du poids colis, amplifiée :"
            />
          </p>
          <CopyableFormula id="naval-f1" label={i18n._({ id: "site.calc.naval.f1", message: "Fd = (m/2) · az = 6 000 × 1,3 × 9,81 = 76,5 kN" })} />
          <CopyableFormula id="naval-f2" label={i18n._({ id: "site.calc.naval.f2", message: "Fy = (m/2) · ay = 6 000 × 0,4 × 9,81 = 23,5 kN (cisaillement / roulis)" })} />
          <p className="mt-2">
            <Trans
              id="site.calc.naval.s1.body2"
              message="Dans l'atelier, ces mêmes valeurs naissent du champ volumique : (0 ; 0,4 ; 1,3) × g appliqué au berceau complet — la masse propre des profilés est donc automatiquement majorée elle aussi, sans charge fictive."
            />
          </p>
        </CalculationStep>

        <CalculationStep
          number={2}
          clause="RDM poutre sur 2 appuis"
          title={<Trans id="site.calc.naval.s2.title" message="2. Sollicitations du transverse (IPE 200 S355, L = 2,40 m)" />}
        >
          <p className="mb-2">
            <Trans
              id="site.calc.naval.s2.body"
              message="Charge concentrée Fd au milieu d'un transverse isostatique de 2,40 m :"
            />
          </p>
          <CopyableFormula id="naval-f3" label={i18n._({ id: "site.calc.naval.f3", message: "MEd = Fd · L / 4 = 76,5 × 2,40 / 4 = 45,9 kN·m" })} />
          <CopyableFormula id="naval-f4" label={i18n._({ id: "site.calc.naval.f4", message: "VEd = Fd / 2 = 38,3 kN (+ 23,5 kN suivant l'axe de roulis)" })} />
        </CalculationStep>

        <CalculationStep
          number={3}
          clause="EN 1993-1-1 §6.2"
          title={<Trans id="site.calc.naval.s3.title" message="3. Vérification EN 1993-1-1 (S355J2, γM0 = 1,0)" />}
        >
          <p className="mb-2">
            <Trans
              id="site.calc.naval.s3.body"
              message="IPE 200 (Wpl,y = 220,6 cm³) en S355, section de classe 1 en flexion forte axe (semelle c/t = 10,5 ≤ 33ε, âme c/t = 23 ≤ 72ε avec ε = √(235/355)) :"
            />
          </p>
          <CopyableFormula id="naval-f5" label={i18n._({ id: "site.calc.naval.f5", message: "Mc,Rd = Wpl,y · fy / γM0 = 220,6 cm³ × 355 MPa = 78,3 kN·m" })} />
          <CopyableFormula id="naval-f6" label={i18n._({ id: "site.calc.naval.f6", message: "η flexion = 45,9 / 78,3 = 0,59 ≤ 1,00 → conforme" })} />
          <CopyableFormula id="naval-f7" label={i18n._({ id: "site.calc.naval.f7", message: "Av = 1 400 mm² → Vpl,Rd = 286,9 kN → η cisaillement = 0,13 ≤ 1,00" })} />
          <p className="mt-2">
            <Trans
              id="site.calc.naval.s3.body2"
              message="Le déversement est ici empêché par les longerons du berceau ; sur un transverse libre, la vérification χLT (§6.3.2) s'ajoute automatiquement. En aluminium 6082-T6, la même géométrie serait vérifiée selon l'EN 1999-1-1 avec les propriétés fo = 250 MPa."
            />
          </p>
        </CalculationStep>

        <ParameterGrid
          title={i18n._({ id: "site.calc.naval.recap.title", message: "Récapitulatif" })}
          badge="output"
          items={[
            { label: i18n._({ id: "site.calc.naval.row.bending", message: "Flexion §6.61 (az = 1,3 g)" }), value: "η = 0,59", unit: "45,9 / 78,3" },
            { label: i18n._({ id: "site.calc.naval.row.shear", message: "Cisaillement §6.62 (ay = 0,4 g)" }), value: "η = 0,08", unit: "23,5 / 286,9" },
          ]}
        />

        <BackToGuides href="#modeles" />
        <RelatedGuidesGrid current="naval" />

        <DocsHandoff path="/tutorials/naval-cradle-verification/" />
        <h2 className="mt-10 text-[20px] font-semibold text-ink-primary">
          <Trans id="site.calc.faq.title" message="Questions fréquentes" />
        </h2>
        <FaqList items={buildNavalFaq()} />
      </article>
    </I18nProvider>
  );
}
