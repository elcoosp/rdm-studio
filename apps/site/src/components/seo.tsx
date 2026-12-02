import type { ReactNode } from "react";
import { ArrowRight, BookOpen, ArrowLeft } from "lucide-react";
import { Trans } from "@lingui/react";
import { i18n } from "@lingui/core";
import { docsHref, studioHref } from "../lib/env";
import { currentSiteLocale } from "../i18n/i18n";
import { trackSiteEvent } from "../lib/productTelemetry";
import { CopyButton } from "@rdm-studio/ui/interior";
import { guidePath, GUIDE_KEYS, type GuideKey } from "../lib/guideContent";
import type { SiteLocale } from "../lib/i18nRoutes";

/**
 * Shared building blocks for the 16 programmatic Eurocode SEO landing pages
 * (4 topics × 4 locales). All user-facing strings are Lingui runtime calls.
 *
 * v3.1.0 — adds the reusable Swiss Metrology guide primitives:
 * `GuideHeroHeader`, `ParameterGrid`, `CalculationStep`, `SchematicDiagram`
 * (native SSR SVG schematics per structural system) and `RelatedGuidesGrid`.
 */

export function SeoCta({ template, label }: { template?: string; label?: string }) {
  const href = studioHref(template !== undefined ? `/geometry?template=${template}` : "/geometry");
  return (
    <div className="my-8 flex flex-wrap items-center gap-4 rounded-lg border border-accent bg-accent-tint p-4">
      <p className="min-w-0 flex-1 text-[13px] leading-5 text-ink-primary">
        {label ??
          i18n._({
            id: "site.seo.cta.defaultLabel",
            message:
              "Reproduisez ce modèle dans l'atelier : profilés EN 10365, combinaisons EN 1990 et vérification EC3 6.61/6.62 prêts à calculer, 100 % sur votre poste.",
          })}
      </p>
      <a
        href={href}
        data-testid="seo-cta"
        className="flex shrink-0 items-center gap-1.5 rounded-sm bg-accent px-4 py-2 text-[13px] font-semibold text-white transition-colors hover:bg-accent-strong"
        onClick={() => void trackSiteEvent("seo_page_cta_clicked", { template: template ?? "default" })}
      >
        <Trans id="site.seo.cta.open" message="Ouvrir dans l'atelier 3D" />
        <ArrowRight size={14} strokeWidth={1.5} aria-hidden />
      </a>
    </div>
  );
}

/** A normative formula line — JetBrains Mono, left cobalt rule. */
export function Formula({ children }: { children: ReactNode }) {
  return (
    <p className="font-data my-2.5 rounded-sm border border-hairline border-l-2 border-l-accent bg-canvas px-3 py-2 text-[12.5px] leading-5 text-ink-primary">
      {children}
    </p>
  );
}

export function FaqList({ items }: { items: { q: string; a: string }[] }) {
  return (
    <dl className="mt-4 divide-y divide-hairline overflow-hidden rounded-lg border border-hairline bg-canvas">
      {items.map((item, idx) => {
        const num = String(idx + 1).padStart(2, "0");
        return (
          <div key={item.q} className="p-4">
            <dt className="flex items-start gap-2.5 text-[14px] font-semibold text-ink-primary">
              <span className="font-data mt-0.5 shrink-0 rounded-xs border border-hairline bg-panel px-1.5 py-0.5 text-[10px] font-medium text-accent">
                {num}
              </span>
              <span>{item.q}</span>
            </dt>
            <dd className="mt-1.5 pl-8 text-[13px] leading-6 text-ink-secondary">{item.a}</dd>
          </div>
        );
      })}
    </dl>
  );
}

export function Breadcrumb({ page }: { page: string }) {
  const locale = currentSiteLocale();
  const home = locale === "fr" ? "/" : `/${locale}`;
  return (
    <nav
      aria-label={i18n._({ id: "site.seo.breadcrumb.aria", message: "fil d'ariane" })}
      className="font-data mb-4 text-[11px] text-ink-muted"
    >
      <a href={home} onClick={(e) => { e.preventDefault(); e.stopPropagation(); window.location.assign(home); }} className="hover:text-accent">
        <Trans id="site.seo.breadcrumb.home" message="Accueil" />
      </a>
      <span aria-hidden> / </span>
      <span className="text-ink-secondary">{page}</span>
    </nav>
  );
}

export function DocsHandoff({ path }: { path: string }) {
  return (
    <div className="mt-8 flex flex-wrap items-center justify-between gap-3 rounded-lg border border-hairline bg-canvas p-4">
      <div className="flex items-start gap-2.5 text-[13px] text-ink-secondary">
        <BookOpen size={16} className="mt-0.5 shrink-0 text-accent" aria-hidden />
        <span>
          <Trans
            id="site.seo.docsHandoff.text"
            message="Méthode complète, hypothèses et limites normatives dans la documentation :"
          />
        </span>
      </div>
      <a
        href={docsHref(path)}
        target="_blank"
        rel="noreferrer"
        className="font-data shrink-0 rounded-sm border border-hairline bg-panel px-3 py-1.5 text-[12px] font-medium text-accent transition-colors hover:border-accent hover:bg-accent-tint"
      >
        RDM Studio Docs <span aria-hidden>↗</span>
      </a>
    </div>
  );
}

// ─── v3.1.0 Swiss Metrology guide primitives ─────────────────────────────────

/** Eurocode clause pill — JetBrains Mono, hairline, cobalt text. */
export function ClausePill({ clause }: { clause: string }) {
  return (
    <span className="font-data inline-flex items-center rounded-xs border border-accent/30 bg-accent-tint px-2 py-0.5 text-[10px] font-semibold tracking-wide text-accent">
      {clause}
    </span>
  );
}

/**
 * Guide hero header — metrology coordinate framing: eyebrow clause, the h1,
 * the intro lede, and a JetBrains Mono coordinate pill (e.g. `IPE 300 · S235 ·
 * L = 6,00 m`) over a subtle metric-dot grid. Carries the single `<h1>` for
 * the page (one per route, asserted by the SEO test suite).
 */
export function GuideHeroHeader({
  breadcrumb,
  eyebrow,
  title,
  intro,
  coordinate,
}: {
  breadcrumb: string;
  eyebrow: string;
  title: ReactNode;
  intro: ReactNode;
  coordinate: string;
}) {
  return (
    <header className="rounded-lg border border-hairline bg-panel bg-[radial-gradient(#e2e8f0_1px,transparent_1px)] [background-size:18px_18px] p-5 sm:p-6">
      <Breadcrumb page={breadcrumb} />
      <div className="flex flex-wrap items-center gap-2">
        <ClausePill clause={eyebrow} />
        <span className="font-data rounded-xs border border-hairline bg-canvas px-2 py-0.5 text-[10px] font-medium text-ink-secondary">
          <Trans id="site.guide.readTime" message="≈ 8 min de lecture" />
        </span>
      </div>
      <h1 className="text-balance mt-3 text-[clamp(1.7rem,3.5vw,2.4rem)] font-semibold leading-[1.15] tracking-tight text-ink-primary">
        {title}
      </h1>
      <p className="mt-3 max-w-[72ch] text-[15px] leading-6 text-ink-secondary">{intro}</p>
      <div className="font-data mt-4 inline-flex flex-wrap items-center gap-x-2 gap-y-1 rounded-sm border border-hairline bg-canvas px-3 py-1.5 text-[12px] text-ink-primary">
        <span className="text-ink-muted">
          <Trans id="site.guide.coordinate" message="Repère" />
        </span>
        <span aria-hidden>·</span>
        <span className="font-medium">{coordinate}</span>
      </div>
    </header>
  );
}

/** A single input parameter card — label, JetBrains Mono value + unit. */
function ParameterCard({ label, value, unit }: { label: string; value: string; unit?: string }) {
  return (
    <div className="flex flex-col gap-1 rounded-md border border-hairline bg-canvas px-3 py-2.5">
      <span className="text-[11px] leading-4 text-ink-secondary">{label}</span>
      <span className="font-data flex items-baseline gap-1 text-[14px] font-medium text-ink-primary">
        {value}
        {unit !== undefined ? <span className="text-[11px] text-ink-muted">{unit}</span> : null}
      </span>
    </div>
  );
}

/**
 * Parameter grid — the input data of the worked example laid out as crisp
 * metrology cards (profile, span, loads, material…), each with an `Entrée`
 * eyebrow. Followed optionally by an output row.
 */
export function ParameterGrid({
  title,
  items,
  badge = "input",
}: {
  title: string;
  items: { label: string; value: string; unit?: string }[];
  badge?: "input" | "output";
}) {
  const badgeLabel =
    badge === "input"
      ? i18n._({ id: "site.calc.params.input", message: "Entrée" })
      : i18n._({ id: "site.calc.params.output", message: "Sortie" });
  return (
    <section className="mt-8">
      <div className="mb-3 flex items-center gap-2">
        <span className="font-data rounded-xs border border-hairline bg-canvas px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-ink-secondary">
          {badgeLabel}
        </span>
        <h2 className="text-[18px] font-semibold leading-6 text-ink-primary">{title}</h2>
      </div>
      <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-3 lg:grid-cols-4">
        {items.map((item) => (
          <ParameterCard key={item.label} label={item.label} value={item.value} unit={item.unit} />
        ))}
      </div>
    </section>
  );
}

/**
 * Numbered calculation-step card — the Eurocode clause pill up top, a
 * copyable formula slot, and the prose body. The step number renders in a
 * JetBrains Mono cobalt badge so the worked example reads as an audit trail.
 */
export function CalculationStep({
  number,
  clause,
  title,
  children,
}: {
  number: number;
  clause: string;
  title: ReactNode;
  children?: ReactNode;
}) {
  return (
    <section className="mt-8 rounded-lg border border-hairline bg-panel p-4 sm:p-5">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-hairline pb-3">
        <div className="flex items-center gap-2.5">
          <span className="font-data flex h-7 w-7 shrink-0 items-center justify-center rounded-sm bg-accent text-[12px] font-semibold text-white">
            {String(number).padStart(2, "0")}
          </span>
          <h2 className="text-[18px] font-semibold leading-6 text-ink-primary">{title}</h2>
        </div>
        <ClausePill clause={clause} />
      </div>
      <div className="mt-3 text-[14px] leading-6 text-ink-secondary">{children}</div>
    </section>
  );
}

/** A formula line with a one-click copy button (TSV-ready for spreadsheets). */
export function CopyableFormula({ id, label }: { id: string; label: string }) {
  return (
    <div className="mt-2 flex items-center gap-2">
      <Formula>{label}</Formula>
      <CopyButton
        value={label}
        label={i18n._({ id: "site.calc.step.copy", message: "Copier la formule" })}
        copiedLabel={i18n._({ id: "site.calc.step.copied", message: "Copié" })}
        testId={`copy-formula-${id}`}
        className="rounded-sm shrink-0"
      />
    </div>
  );
}

// ─── Native SSR SVG schematics ───────────────────────────────────────────────
// One crisp architectural diagram per structural system, prerendered during
// SSR (pure <svg>, no client JS) so the SEO test suite can assert an `<svg>`
// is present in the static markup of every guide. Daylight Swiss Metrology
// palette only: #1D4ED8 Cobalt strokes, #E2E8F0 hairlines, #FFFFFF fills.

export type SchematicSystem = "ipe-beam" | "portal-frame" | "naval-cradle" | "timber-beam";

const SCHEMATIC_VIEWBOX = "0 0 480 200";

function IpeBeamSchematic() {
  return (
    <svg viewBox={SCHEMATIC_VIEWBOX} className="h-full w-full" fill="none" role="img" aria-hidden>
      {/* beam */}
      <rect x="60" y="120" width="360" height="14" rx="2" fill="#FFFFFF" stroke="#1D4ED8" strokeWidth="2" />
      {/* I-section hint (flanges) */}
      <rect x="60" y="116" width="360" height="3" fill="#1D4ED8" />
      <rect x="60" y="135" width="360" height="3" fill="#1D4ED8" />
      {/* supports */}
      <path d="M70 134 L80 150 L60 150 Z" fill="#FFFFFF" stroke="#475569" strokeWidth="1.5" />
      <path d="M410 134 L420 150 L400 150 Z" fill="#FFFFFF" stroke="#475569" strokeWidth="1.5" />
      <line x1="55" y1="150" x2="85" y2="150" stroke="#475569" strokeWidth="1.5" />
      <line x1="395" y1="150" x2="425" y2="150" stroke="#475569" strokeWidth="1.5" />
      {/* distributed load arrows */}
      {Array.from({ length: 9 }).map((_, i) => {
        const x = 80 + i * 35;
        return (
          <g key={i}>
            <line x1={x} y1="60" x2={x} y2="110" stroke="#1D4ED8" strokeWidth="1.5" />
            <path d={`M${x - 4} 104 L${x} 112 L${x + 4} 104`} stroke="#1D4ED8" strokeWidth="1.5" fill="none" />
          </g>
        );
      })}
      <line x1="75" y1="55" x2="405" y2="55" stroke="#1D4ED8" strokeWidth="2" />
      {/* span dimension */}
      <line x1="60" y1="172" x2="420" y2="172" stroke="#94A3B8" strokeWidth="1" />
      <line x1="60" y1="166" x2="60" y2="178" stroke="#94A3B8" strokeWidth="1" />
      <line x1="420" y1="166" x2="420" y2="178" stroke="#94A3B8" strokeWidth="1" />
      <text x="240" y="188" textAnchor="middle" fontSize="13" fontFamily="JetBrains Mono, monospace" fill="#475569">
        L = 6,00 m
      </text>
      {/* deflection curve */}
      <path d="M60 120 Q240 150 420 120" stroke="#06B6D4" strokeWidth="1.5" strokeDasharray="4 3" fill="none" />
    </svg>
  );
}

function PortalFrameSchematic() {
  return (
    <svg viewBox={SCHEMATIC_VIEWBOX} className="h-full w-full" fill="none" role="img" aria-hidden>
      {/* columns */}
      <rect x="70" y="60" width="12" height="110" fill="#FFFFFF" stroke="#1D4ED8" strokeWidth="2" />
      <rect x="398" y="60" width="12" height="110" fill="#FFFFFF" stroke="#1D4ED8" strokeWidth="2" />
      {/* rafter */}
      <line x1="76" y1="60" x2="240" y2="40" stroke="#1D4ED8" strokeWidth="3" />
      <line x1="240" y1="40" x2="404" y2="60" stroke="#1D4ED8" strokeWidth="3" />
      {/* bases (encastre) */}
      <line x1="60" y1="170" x2="92" y2="170" stroke="#475569" strokeWidth="2" />
      <line x1="60" y1="170" x2="66" y2="178" stroke="#475569" strokeWidth="1.5" />
      <line x1="70" y1="170" x2="76" y2="178" stroke="#475569" strokeWidth="1.5" />
      <line x1="80" y1="170" x2="86" y2="178" stroke="#475569" strokeWidth="1.5" />
      <line x1="388" y1="170" x2="420" y2="170" stroke="#475569" strokeWidth="2" />
      <line x1="388" y1="170" x2="394" y2="178" stroke="#475569" strokeWidth="1.5" />
      <line x1="398" y1="170" x2="404" y2="178" stroke="#475569" strokeWidth="1.5" />
      <line x1="408" y1="170" x2="414" y2="178" stroke="#475569" strokeWidth="1.5" />
      {/* wind load arrows */}
      {Array.from({ length: 5 }).map((_, i) => {
        const y = 70 + i * 18;
        return (
          <g key={i}>
            <line x1="20" y1={y} x2="60" y2={y} stroke="#1D4ED8" strokeWidth="1.5" />
            <path d={`M54 ${y - 4} L62 ${y} L54 ${y + 4}`} stroke="#1D4ED8" strokeWidth="1.5" fill="none" />
          </g>
        );
      })}
      {/* apex node */}
      <circle cx="240" cy="40" r="3" fill="#1D4ED8" />
      {/* span + height dims */}
      <line x1="70" y1="190" x2="410" y2="190" stroke="#94A3B8" strokeWidth="1" />
      <text x="240" y="172" textAnchor="middle" fontSize="11" fontFamily="JetBrains Mono, monospace" fill="#475569">
        18 m
      </text>
      <text x="40" y="120" textAnchor="middle" fontSize="11" fontFamily="JetBrains Mono, monospace" fill="#475569">
        h
      </text>
    </svg>
  );
}

function NavalCradleSchematic() {
  return (
    <svg viewBox={SCHEMATIC_VIEWBOX} className="h-full w-full" fill="none" role="img" aria-hidden>
      {/* package */}
      <rect x="160" y="40" width="160" height="50" rx="3" fill="#FFFFFF" stroke="#475569" strokeWidth="1.5" />
      <text x="240" y="70" textAnchor="middle" fontSize="12" fontFamily="JetBrains Mono, monospace" fill="#475569">
        12 t
      </text>
      {/* two transverses (IPE) */}
      <rect x="100" y="100" width="280" height="12" rx="2" fill="#FFFFFF" stroke="#1D4ED8" strokeWidth="2" />
      <rect x="100" y="96" width="280" height="3" fill="#1D4ED8" />
      <rect x="100" y="113" width="280" height="3" fill="#1D4ED8" />
      {/* supports under transverse */}
      <path d="M110 112 L120 132 L100 132 Z" fill="#FFFFFF" stroke="#475569" strokeWidth="1.5" />
      <path d="M370 112 L380 132 L360 132 Z" fill="#FFFFFF" stroke="#475569" strokeWidth="1.5" />
      <line x1="95" y1="132" x2="125" y2="132" stroke="#475569" strokeWidth="1.5" />
      <line x1="355" y1="132" x2="385" y2="132" stroke="#475569" strokeWidth="1.5" />
      {/* acceleration vectors */}
      <line x1="240" y1="100" x2="240" y2="160" stroke="#DC2626" strokeWidth="2" />
      <path d="M234 152 L240 162 L246 152" stroke="#DC2626" strokeWidth="2" fill="none" />
      <text x="252" y="158" fontSize="11" fontFamily="JetBrains Mono, monospace" fill="#DC2626">
        az = 1,3 g
      </text>
      <line x1="160" y1="106" x2="120" y2="106" stroke="#06B6D4" strokeWidth="2" />
      <path d="M128 100 L118 106 L128 112" stroke="#06B6D4" strokeWidth="2" fill="none" />
      <text x="60" y="110" fontSize="11" fontFamily="JetBrains Mono, monospace" fill="#06B6D4">
        ay
      </text>
    </svg>
  );
}

function TimberBeamSchematic() {
  return (
    <svg viewBox={SCHEMATIC_VIEWBOX} className="h-full w-full" fill="none" role="img" aria-hidden>
      {/* timber beam (wood tone via hairline hatch) */}
      <rect x="60" y="118" width="360" height="18" rx="2" fill="#FFFFFF" stroke="#1D4ED8" strokeWidth="2" />
      {Array.from({ length: 18 }).map((_, i) => (
        <line key={i} x1={70 + i * 20} y1="118" x2={70 + i * 20} y2="136" stroke="#E2E8F0" strokeWidth="1" />
      ))}
      {/* supports */}
      <path d="M70 136 L80 152 L60 152 Z" fill="#FFFFFF" stroke="#475569" strokeWidth="1.5" />
      <path d="M410 136 L420 152 L400 152 Z" fill="#FFFFFF" stroke="#475569" strokeWidth="1.5" />
      <line x1="55" y1="152" x2="85" y2="152" stroke="#475569" strokeWidth="1.5" />
      <line x1="395" y1="152" x2="425" y2="152" stroke="#475569" strokeWidth="1.5" />
      {/* section detail (160×320) */}
      <rect x="430" y="60" width="34" height="68" fill="#FFFFFF" stroke="#1D4ED8" strokeWidth="1.5" />
      <text x="447" y="100" textAnchor="middle" fontSize="9" fontFamily="JetBrains Mono, monospace" fill="#475569">
        160×320
      </text>
      {/* load arrows */}
      {Array.from({ length: 7 }).map((_, i) => {
        const x = 90 + i * 50;
        return (
          <g key={i}>
            <line x1={x} y1="70" x2={x} y2="110" stroke="#1D4ED8" strokeWidth="1.5" />
            <path d={`M${x - 4} 104 L${x} 112 L${x + 4} 104`} stroke="#1D4ED8" strokeWidth="1.5" fill="none" />
          </g>
        );
      })}
      <line x1="85" y1="65" x2="395" y2="65" stroke="#1D4ED8" strokeWidth="2" />
      <line x1="60" y1="174" x2="420" y2="174" stroke="#94A3B8" strokeWidth="1" />
      <text x="240" y="190" textAnchor="middle" fontSize="13" fontFamily="JetBrains Mono, monospace" fill="#475569">
        GL24h · L = 6,00 m
      </text>
    </svg>
  );
}

const SCHEMATIC_RENDERERS: Record<SchematicSystem, () => React.ReactElement> = {
  "ipe-beam": IpeBeamSchematic,
  "portal-frame": PortalFrameSchematic,
  "naval-cradle": NavalCradleSchematic,
  "timber-beam": TimberBeamSchematic,
};

function schematicCaption(system: SchematicSystem): string {
  switch (system) {
    case "ipe-beam":
      return i18n._({
        id: "site.guide.schematic.ipe",
        message: "Poutre IPE sur deux appuis sous charge uniforme q — flèche élastique à mi-portée",
      });
    case "portal-frame":
      return i18n._({
        id: "site.guide.schematic.portal",
        message: "Portique encastré-articulé : poteaux HEA + traverse IPE, action du vent",
      });
    case "naval-cradle":
      return i18n._({
        id: "site.guide.schematic.naval",
        message: "Berceau de levage : colis sur deux transverses IPE 200, champ (ax, ay, az) × g",
      });
    case "timber-beam":
      return i18n._({
        id: "site.guide.schematic.timber",
        message: "Poutre bois GL24h 160×320 sur deux appuis — section et portée",
      });
  }
}

/**
 * Native SSR architectural schematic for a structural system. Renders a pure
 * `<svg>` (no client JS) inside a daylight metrology frame with a localized
 * caption — the SEO test suite asserts the `<svg>` is present in static markup.
 */
export function SchematicDiagram({ system }: { system: SchematicSystem }) {
  const Renderer = SCHEMATIC_RENDERERS[system];
  return (
    <figure
      data-testid={`schematic-${system}`}
      className="mt-8 overflow-hidden rounded-lg border border-hairline bg-canvas"
    >
      <div className="flex items-center justify-between border-b border-hairline bg-panel px-3 py-2">
        <span className="font-data text-[11px] font-semibold uppercase tracking-wider text-accent">
          <Trans id="site.guide.schematic.label" message="Schéma du système structural" />
        </span>
        <span className="font-data text-[10px] text-ink-muted">SVG · SSR</span>
      </div>
      <div className="h-48 w-full p-3 sm:h-56">
        <Renderer />
      </div>
      <figcaption className="border-t border-hairline bg-panel px-3 py-2 text-[12px] leading-4 text-ink-secondary">
        {schematicCaption(system)}
      </figcaption>
    </figure>
  );
}

/**
 * Cross-links to the 3 sibling Eurocode guides in the same locale — keeps
 * link equity inside the guide cluster and gives the reader the next worked
 * example. Routes resolve through `guidePath(key, locale)` for the active
 * locale so EN/DE/ES pages link to EN/DE/ES siblings.
 */
function guideRelatedLabel(key: GuideKey): string {
  switch (key) {
    case "ipe":
      return i18n._({ id: "site.landing.guides.beam", message: "Poutre IPE fléchie & flèche" });
    case "portal":
      return i18n._({ id: "site.landing.guides.portal", message: "Portique acier HEA / IPE" });
    case "naval":
      return i18n._({ id: "site.landing.guides.cradle", message: "Berceau de levage naval" });
    case "timber":
      return i18n._({ id: "site.landing.guides.timber", message: "Poutre lamellé-collé GL24h" });
  }
}

export function RelatedGuidesGrid({ current }: { current: GuideKey }) {
  const locale: SiteLocale = currentSiteLocale();
  const siblings = GUIDE_KEYS.filter((k) => k !== current);
  const codeMap: Record<GuideKey, string> = {
    ipe: "EN 1993-1-1 §6.2.5",
    portal: "EN 1993-1-1 §6.61",
    naval: "EN 1990 · DNV",
    timber: "EN 1995-1-1 GL24h",
  };
  return (
    <section className="mt-10">
      <h2 className="text-[18px] font-semibold leading-6 text-ink-primary">
        <Trans id="site.guide.related.title" message="Guides de calcul associés" />
      </h2>
      <p className="mt-1 text-[13px] leading-5 text-ink-secondary">
        <Trans
          id="site.guide.related.intro"
          message="Poursuivez avec un autre exemple chiffré Eurocode dans la même langue."
        />
      </p>
      <div className="mt-3 grid gap-2.5 sm:grid-cols-3">
        {siblings.map((key) => {
          const href = guidePath(key, locale);
          return (
            <a
              key={key}
              href={href}
              data-testid={`related-guide-${key}`}
              onClick={(e) => {
                e.preventDefault();
                e.stopPropagation();
                window.location.assign(href);
              }}
              className="group flex flex-col justify-between rounded-md border border-hairline bg-canvas px-3 py-2.5 transition-all hover:-translate-y-0.5 hover:border-accent hover:bg-accent-tint/40 hover:shadow-[0_8px_24px_rgba(15,23,42,0.08)]"
            >
              <span className="font-data text-[10px] font-medium text-accent">{codeMap[key]}</span>
              <span className="mt-1 flex items-center gap-1 text-[13px] font-semibold text-ink-primary group-hover:text-accent">
                {guideRelatedLabel(key)}
                <ArrowRight size={13} strokeWidth={1.5} aria-hidden className="transition-transform group-hover:translate-x-0.5" />
              </span>
            </a>
          );
        })}
      </div>
    </section>
  );
}

/** Back-to-guides anchor pill placed after the recap table. */
export function BackToGuides({ href }: { href: string }) {
  return (
    <a
      href={href}
      onClick={(e) => { e.preventDefault(); e.stopPropagation(); window.location.assign(href); }}
      className="font-data mt-6 inline-flex items-center gap-1.5 rounded-sm border border-hairline bg-canvas px-3 py-1.5 text-[12px] font-medium text-ink-secondary transition-colors hover:border-accent hover:text-accent"
    >
      <ArrowLeft size={13} strokeWidth={1.5} aria-hidden />
      <Trans id="site.guide.backToGuides" message="Tous les guides de calcul" />
    </a>
  );
}
