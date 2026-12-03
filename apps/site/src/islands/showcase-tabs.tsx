import { useMemo, useState } from "react";
import { I18nProvider, Trans, useLingui } from "@lingui/react";
import type { MessageDescriptor } from "@lingui/core";
import { currentSiteLocale, i18n as siteI18n } from "../i18n/i18n";
import { SegmentedControl } from "@rdm-studio/ui/interior";
import { Button } from "@rdm-studio/ui/primitives";
import { studioHref } from "../lib/env";
import { ENGINEERING_CATALOG, type EngineeringModel, type Sector } from "@rdm-studio/ui/templates";
import { StatusBadge, Tooltip, TooltipGroup } from "@rdm-studio/ui/interior";
import {
  trackSiteEvent,
  trackShowcaseFilterChanged,
  trackShowcaseModelViewed,
  trackShowcaseLaunchStudio,
} from "../lib/productTelemetry";

/**
 * ShowcaseTabs island (v2.3.0): the 15-model sector-filtered interactive
 * gallery. Replaces the 3-model static list with every canonical model from
 * `@rdm-studio/ui/templates` (`ENGINEERING_CATALOG`), including the naval &
 * lifting flagships. Renders rich architectural SVG previews, section /
 * mass / Eurocode telemetry and 1-click launch buttons to canonical English
 * `?template=<slug>` studio deep links.
 *
 * i18n: the island renders in its own React root (outside the layout's
 * `<I18nProvider>`), so it wraps itself in the provider over the shared
 * singleton. The catalog (`ENGINEERING_CATALOG`) is the SSOT for the French
 * descriptions and English titles; the island holds the French display
 * titles (`FR_TITLE`) and the English descriptions (`EN_DESCRIPTION`) keyed
 * by slug, and picks the pair for the active locale at render time.
 */

type Filter = "all" | Sector;

const FILTERS: { value: Filter; label: React.ReactNode }[] = [
  { value: "all", label: <Trans id="site.showcase.filter.all" message="Tous (15)" /> },
  {
    value: "Naval & Lifting",
    label: <Trans id="site.showcase.filter.naval" message="Naval & Levage" />,
  },
  {
    value: "Building & Framing",
    label: <Trans id="site.showcase.filter.building" message="Bâtiment & Charpente" />,
  },
  {
    value: "Bridges & Frames",
    label: <Trans id="site.showcase.filter.bridges" message="Passerelles & Ossatures" />,
  },
  {
    value: "Timber & Multi-Material",
    label: <Trans id="site.showcase.filter.timber" message="Bois & Multi-matériaux" />,
  },
];

function renderFilterLabel(value: Filter): React.ReactNode {
  switch (value) {
    case "all":
      return <Trans id="site.showcase.filter.all" message="Tous (15)" />;
    case "Naval & Lifting":
      return <Trans id="site.showcase.filter.naval" message="Naval & Levage" />;
    case "Building & Framing":
      return <Trans id="site.showcase.filter.building" message="Bâtiment & Charpente" />;
    case "Bridges & Frames":
      return <Trans id="site.showcase.filter.bridges" message="Passerelles & Ossatures" />;
    case "Timber & Multi-Material":
      return <Trans id="site.showcase.filter.timber" message="Bois & Multi-matériaux" />;
  }
}

function getModelCopy(
  i18n: typeof siteI18n,
  slug: string,
  fallbackTitle: string,
  fallbackDesc: string,
): { title: string; description: string } {
  switch (slug) {
    case "portal-frame":
      return {
        title: i18n._({
          id: "site.showcase.model.portalFrame.title",
          message: "Portique acier 18 m",
        }),
        description: i18n._({
          id: "site.showcase.model.portalFrame.desc",
          message:
            "Portique simple travée poteaux HEA 200 et traverse IPE 300, pieds encastrés-articulés. Flambement χy, interaction 6.61 et effets P-Δ selon EN 1993-1-1.",
        }),
      };
    case "warren-truss":
      return {
        title: i18n._({
          id: "site.showcase.model.warrenTruss.title",
          message: "Treillis Warren 24 m",
        }),
        description: i18n._({
          id: "site.showcase.model.warrenTruss.desc",
          message:
            "Poutre treillis Warren isostatique portée 24 m, hauteur 3 m, diagonales CHS 139,7×5. Flambement χz des membrures, déversement χLT et descente de charges nodale selon EN 1993-1-1.",
        }),
      };
    case "continuous-beam":
      return {
        title: i18n._({
          id: "site.showcase.model.continuousBeam.title",
          message: "Poutre continue 3 travées 18 m",
        }),
        description: i18n._({
          id: "site.showcase.model.continuousBeam.desc",
          message:
            "Trois travées égales de 6 m, profilé continu IPE 300 sur poteaux. Redistribution des moments, réactions d'appui et flèche ELS L/250 selon EN 1993-1-1.",
        }),
      };
    case "cantilever":
      return {
        title: i18n._({
          id: "site.showcase.model.cantilever.title",
          message: "Potence acier HEA 200",
        }),
        description: i18n._({
          id: "site.showcase.model.cantilever.desc",
          message:
            "Console HEA 200 de 6 m encastrée en pied. Déversement χLT, flèche en bout et vérification moment/effort tranchant à l'encastrement selon EN 1993-1-1.",
        }),
      };
    case "pitched-portal":
      return {
        title: i18n._({
          id: "site.showcase.model.pitchedPortal.title",
          message: "Portique toit en pente 15 m",
        }),
        description: i18n._({
          id: "site.showcase.model.pitchedPortal.desc",
          message:
            "Portique à versants inclinés, portée 15 m, pente 15°, jarrets IPE. Neige EN 1991-1-3, vent EN 1991-1-4 et calcul plastique classe 1 selon EC3.",
        }),
      };
    case "pratt-truss":
      return {
        title: i18n._({
          id: "site.showcase.model.prattTruss.title",
          message: "Pont treillis Pratt 30 m",
        }),
        description: i18n._({
          id: "site.showcase.model.prattTruss.desc",
          message:
            "Pont-treillis Pratt isostatique de 30 m pour passerelle piétonne et cyclable. Règles ponts EN 1993-2, fatigue et convoi routier LM1 selon EN 1991-2.",
        }),
      };
    case "howe-truss":
      return {
        title: i18n._({
          id: "site.showcase.model.howeTruss.title",
          message: "Treillis Howe industriel 28 m",
        }),
        description: i18n._({
          id: "site.showcase.model.howeTruss.desc",
          message:
            "Ferme Howe de 28 m supportant un chemin de roulement de pont roulant. Charpentes de levage EN 1993-6, majoration dynamique φ et flambement latéral des membrures comprimées.",
        }),
      };
    case "braced-frame":
      return {
        title: i18n._({
          id: "site.showcase.model.bracedFrame.title",
          message: "Cadre contreventé 3 étages",
        }),
        description: i18n._({
          id: "site.showcase.model.bracedFrame.desc",
          message:
            "Ossature métallique de bureaux R+2 à palées de stabilité centrées. Séisme EN 1998-1 (CQC/SRSS), vent EN 1991-1-4, vérifications EC3 et optimiseur Pareto en un clic.",
        }),
      };
    case "cantilever-canopy":
      return {
        title: i18n._({
          id: "site.showcase.model.cantileverCanopy.title",
          message: "Potence d'atelier 5 t",
        }),
        description: i18n._({
          id: "site.showcase.model.cantileverCanopy.desc",
          message:
            "Auvent porte-à-faux architectural de 8 m, section CHS 219,1×8. Soulèvement au vent EN 1991-1-4, accumulation de neige et vibration ELS f₁ > 3 Hz.",
        }),
      };
    case "pedestrian-bridge":
      return {
        title: i18n._({
          id: "site.showcase.model.pedestrianBridge.title",
          message: "Passerelle piétonne 40 m",
        }),
        description: i18n._({
          id: "site.showcase.model.pedestrianBridge.desc",
          message:
            "Passerelle bow-string de 40 m en acier S355 J2. Fatigue selon EN 1993-2, charge de foule EN 1991-2 et critère de confort vibratoire vertical 0,5 m/s².",
        }),
      };
    case "naval-cradle":
      return {
        title: i18n._({
          id: "site.showcase.model.navalCradle.title",
          message: "Berceau de transport naval DNV",
        }),
        description: i18n._({
          id: "site.showcase.model.navalCradle.desc",
          message:
            "Berceau de mise à l'eau 120 t sur bogies ferroviaires 3 essieux. Vérifications barres EN 1993-1-1, charges rail EN 1991-2 et champ d'accélération (ax, ay, az) × g pour transport.",
        }),
      };
    case "lifting-beam":
      return {
        title: i18n._({
          id: "site.showcase.model.liftingBeam.title",
          message: "Palonnier de levage 20 t EN 13155",
        }),
        description: i18n._({
          id: "site.showcase.model.liftingBeam.desc",
          message:
            "Palonnier de levage 20 t, portée 6 m, IPE 500 raidisseur. Déversement χLT selon EN 1993-1-1, fréquences propres modales f₁..f₆ et coefficient dynamique d'élingage.",
        }),
      };
    case "offshore-skid":
      return {
        title: i18n._({
          id: "site.showcase.model.offshoreSkid.title",
          message: "Châssis offshore",
        }),
        description: i18n._({
          id: "site.showcase.model.offshoreSkid.desc",
          message:
            "Skid de module offshore 12×6 m multi-matériaux (acier + caillebotis). Inox 304L EN 1993-1-4, vent EN 1991-1-4, séisme EN 1998-1 et analyse modale.",
        }),
      };
    case "glulam-beam":
      return {
        title: i18n._({
          id: "site.showcase.model.glulamBeam.title",
          message: "Poutre lamellé-collé GL24h 12 m",
        }),
        description: i18n._({
          id: "site.showcase.model.glulamBeam.desc",
          message:
            "Poutre isostatique de 12 m en bois lamellé-collé GL24h. Flexion fm,k, cisaillement fv,k, vibration ELS et fluage kdef selon EN 1995-1-1.",
        }),
      };
    case "composite-beam":
      return {
        title: i18n._({
          id: "site.showcase.model.compositeBeam.title",
          message: "Poutre mixte acier-béton",
        }),
        description: i18n._({
          id: "site.showcase.model.compositeBeam.desc",
          message:
            "Viga compuesta IPE 300 + losa de hormigón de 150 mm, conectores. Interacción parcial, ancho eficaz y fases constructivas según EN 1993-1-1 y EN 1992-1-1.",
        }),
      };
    default:
      return { title: fallbackTitle, description: fallbackDesc };
  }
}

function ShowcaseTabsContent(): React.ReactElement {
  const { i18n } = useLingui();
  const [sector, setSector] = useState<Filter>("all");
  const locale = currentSiteLocale();
  const models = useMemo<EngineeringModel[]>(() => {
    if (sector === "all") return ENGINEERING_CATALOG;
    return ENGINEERING_CATALOG.filter((m) => m.sector === sector);
  }, [sector]);
  const count = models.length;
  const filterOptions = FILTERS.map((f) => ({ value: f.value, label: f.label }));
  const numberFormat = useMemo(
    () => new Intl.NumberFormat(locale === "en" ? "en-US" : "fr-FR"),
    [locale],
  );

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between gap-3 border-b border-hairline pb-2">
        <SegmentedControl
          data-testid="showcase-filter"
          options={filterOptions}
          value={sector}
          onValueChange={(next) => {
            const f = next as Filter;
            setSector(f);
            void trackShowcaseFilterChanged(f);
          }}
        />
        <span className="font-data shrink-0 text-[11px] text-ink-muted">
          {i18n._({
            id: "site.showcase.count",
            message: "{count, plural, one {# modèle} other {# modèles}}",
            values: { count },
          })}
        </span>
      </div>

      <div className="grid gap-4 md:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
        {models.map((model) => {
          const preview = model.previewSvg.replace("<svg ", '<svg width="100%" height="100%" ');
          const { title, description } = getModelCopy(
            siteI18n,
            model.slug,
            model.title,
            model.description,
          );
          const sectorLabel = FILTERS.find((f) => f.value === model.sector)?.label ?? model.sector;
          return (
            <article
              key={model.slug}
              className="rounded-lg border border-hairline bg-panel p-4 flex flex-col h-full"
              data-testid={`showcase-${model.slug}`}
              onClick={() => void trackShowcaseModelViewed(model.slug)}
            >
              <div
                className="h-32 w-full flex items-center justify-center bg-canvas border border-hairline rounded-md p-2 text-accent"
                dangerouslySetInnerHTML={{ __html: preview }}
              />
              <h3 className="mt-2 text-[14px] font-semibold text-ink-primary">{title}</h3>
              <StatusBadge tone="accent" mono className="mt-1.5 shrink-0">
                {sectorLabel}
              </StatusBadge>
              <p className="mt-1.5 text-[12px] leading-5 text-ink-secondary">{description}</p>
              <dl className="mt-3 font-data grid grid-cols-2 gap-x-3 gap-y-2 text-[11px]">
                <div>
                  <dt className="text-ink-muted">
                    <Trans id="site.showcase.mass" message="Masse" />
                  </dt>
                  <dd className="mt-0.5 text-ink-primary tabular-nums">
                    {numberFormat.format(model.massKg)} kg
                  </dd>
                </div>
                <div>
                  <dt className="text-ink-muted">
                    <Trans id="site.showcase.section" message="Profil" />
                  </dt>
                  <dd className="mt-0.5 text-ink-primary">{model.primarySection}</dd>
                </div>
                <div className="col-span-2">
                  <dt className="text-ink-muted">
                    <Trans id="site.showcase.eurocodes" message="Eurocodes" />
                  </dt>
                  <dd className="mt-1 text-ink-secondary">
                    <TooltipGroup
                      openDelay={300}
                      skipDelay={400}
                      className="flex flex-wrap items-center gap-1"
                    >
                      {model.eurocodes.map((ec) => (
                        <Tooltip
                          key={ec}
                          label={i18n._({
                            id: "site.showcase.eurocode.tooltip",
                            message: "Vérifications {ec} intégrées (classes 1-4, χ, Nb,Rd, Mc,Rd)",
                            values: { ec },
                          })}
                          side="top"
                        >
                          <span className="whitespace-nowrap rounded-xs border border-hairline bg-panel px-1 py-0.5 text-[10px]">
                            {ec}
                          </span>
                        </Tooltip>
                      ))}
                    </TooltipGroup>
                  </dd>
                </div>
              </dl>
              <div className="mt-auto pt-4">
                <Button asChild variant="primary" size="sm" className="w-full">
                  <a
                    href={studioHref(`/geometry?template=${model.slug}`)}
                    data-testid={`launch-${model.slug}`}
                    className="flex items-center justify-center gap-1.5"
                    onClick={(e) => {
                      e.stopPropagation();
                      void trackShowcaseLaunchStudio(model.slug);
                    }}
                  >
                    <Trans id="site.showcase.open" message="Ouvrir dans l'atelier →" />
                  </a>
                </Button>
              </div>
            </article>
          );
        })}
      </div>
    </div>
  );
}

export default function ShowcaseTabsIsland(): React.ReactElement {
  return (
    <I18nProvider i18n={siteI18n}>
      <ShowcaseTabsContent />
    </I18nProvider>
  );
}
