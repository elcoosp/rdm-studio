import { Island } from "@oxide-fw/react";
import { Check, Cpu, Download, HardDrive, Lock, Monitor, ShieldCheck, Terminal, Boxes, Stethoscope, Gauge, FileCheck2, ArrowRight } from "lucide-react";
import { I18nProvider, Trans } from "@lingui/react";
import { i18n as siteI18n } from "../../i18n/i18n";
import { sectionHash } from "../../lib/i18nRoutes";
import { i18n } from "@lingui/core";
import { CONTACT_URL, docsHref, SITE_VERSION  } from "../../lib/env";
import { studioHref } from "../../lib/env";
import { buildFaq } from "../../lib/content";
import { guidePath, type GuideKey } from "../../lib/guideContent";
import { currentSiteLocale } from "../../i18n/i18n";
import { trackSiteEvent, trackBentoCardClicked, trackOpensourceCtaClicked } from "../../lib/productTelemetry";
import {
  ConcreteBeamIcon,
  DynamicAcceleration,
  MagneticSnap,
  SectionCut,
  SteelJointIcon,
  VolumetricMesh,
} from "../../components/icons";
import { MotionReveal } from "../../components/MotionReveal";
import {
  CopyButton,
  StatusBadge,
  Tooltip,
  TooltipGroup,
} from "@rdm-studio/ui/interior";

/**
 * Landing page at `/` (v2.3.0) — the v2.1.2 flagship commercial layer
 * ported verbatim to the Oxide static adapter: the interactive Three.js 3D
 * Hero island, the 4-metric technical proof strip, the asymmetric
 * 12-column _Swiss Metrology_ Bento Grid showcasing EVERY real engine
 * capability beside its Stitch illustration, the interactive 15-model
 * showcase island, the 3 open-source cards (Édition Open Source / Soutenir
 * / Prestations B2B) and the engineering FAQ island. Designed to DESIGN.md:
 * #F8FAFC canvas, #FFFFFF panels, 1px #E2E8F0 hairlines, #1D4ED8 Deep
 * Cobalt, Inter + JetBrains Mono tabular-nums, zero dark classes.
 *
 * Cross-app wiring: every studio CTA resolves through `PUBLIC_APP_URL` and
 * every docs link through `PUBLIC_DOCS_URL` (lib/env.ts) — beta testers on
 * the three `.vercel.app` hosts jump seamlessly between Site, Docs and
 * Studio.
 *
 * i18n (v2.3.0): every string is a Lingui runtime call (`<Trans>` /
 * `i18n._`, explicit IDs) resolved at render time in the active locale.
 * `buildBento()` and the inline string arrays are evaluated inside the
 * component render (never at module scope — the locale is only known once
 * `RootLayout` activated it). The page-level `<meta>` export that used to
 * live here was dead code (the worker only evaluates `page.server.ts`
 * `meta`); the live meta is in `page.server.ts`.
 */

type BentoCard = {
  icon: React.ComponentType<{ size?: number }>;
  metric: string;
  metricLabel: string;
  title: string;
  body: string;
  formula?: string;
  /** Asymmetric 12-column span (lg) — static classes for Tailwind JIT. */
  spanClass: "md:col-span-4" | "md:col-span-5" | "md:col-span-6" | "md:col-span-7" | "md:col-span-8";
  illustration?: string;
  tags?: readonly string[];
  /** Crisp architectural diagram slug for zero-empty-void cards. */
  diagram?: "local-first";
};

function buildBento(): BentoCard[] {
  return [
    {
      icon: VolumetricMesh,
      metric: "< 20 ms",
      metricLabel: i18n._({ id: "site.landing.bento.solver.metricLabel", message: "solveur par pas de temps" }),
      title: i18n._({ id: "site.landing.bento.solver.title", message: "Solveur Timoshenko 3D + P-Δ + flambement" }),
      body: i18n._({
        id: "site.landing.bento.solver.body",
        message:
          "Poutres 3D 6 DDL en Rust/WASM (Cholesky creuse faer) : cisaillement Timoshenko, second ordre géométrique P-Δ et flambement linéaire global λcr — résolus localement dans votre navigateur.",
      }),
      formula: "[Ke + Kg(N)]·u = F · λcr",
      spanClass: "md:col-span-7",
      illustration: "/illustrations/bento-solver-pdelta.png",
    },
    {
      icon: SectionCut,
      metric: "6.61 / 6.62 + C1",
      metricLabel: i18n._({ id: "site.landing.bento.ec3.metricLabel", message: "vérifications EC3" }),
      title: i18n._({ id: "site.landing.bento.ec3.title", message: "EC3 complet + CalcTrace traçable" }),
      body: i18n._({
        id: "site.landing.bento.ec3.body",
        message:
          "Sections classes 1–4, χy / χz / χLT, Nb,Rd, Mc,Rd : chaque clause s'ouvre en formule KaTeX pas-à-pas, vérifiable par le contresignateur, avec empreinte SHA-256 du modèle.",
      }),
      illustration: "/illustrations/bento-ec3-calctrace.png",
      spanClass: "md:col-span-5",
    },
    {
      icon: ConcreteBeamIcon,
      metric: "EC2 · EC5 · EC8 · EC9",
      metricLabel: i18n._({ id: "site.landing.bento.multimaterial.metricLabel", message: "multi-matériaux" }),
      title: i18n._({ id: "site.landing.bento.multimaterial.title", message: "Acier, inox, alu, bois, béton, boulons, feu" }),
      body: i18n._({
        id: "site.landing.bento.multimaterial.body",
        message:
          "Un même modèle traverse les matériaux : profils EN 10365 / 10210 / 10056, S235–S460, inox 304L, alu 6061/6082-T6 (EN 1999), lamellé-collé GL24h (EN 1995), béton armé (EN 1992), studio assemblages boulonnés EC3-1-8 (Mj,Rd, Sj,ini) et feu R30–R120.",
      }),
      illustration: "/illustrations/bento-multimaterial.png",
      tags: [
        i18n._({ id: "site.landing.bento.multimaterial.tag.steel", message: "Acier S235–S460" }),
        i18n._({ id: "site.landing.bento.multimaterial.tag.stainless", message: "Inox 304L" }),
        i18n._({ id: "site.landing.bento.multimaterial.tag.alu", message: "Alu EN 1999" }),
        i18n._({ id: "site.landing.bento.multimaterial.tag.timber", message: "Bois GL24h" }),
        i18n._({ id: "site.landing.bento.multimaterial.tag.concrete", message: "Béton EN 1992" }),
        i18n._({ id: "site.landing.bento.multimaterial.tag.fire", message: "Feu R30–R120" }),
      ],
      spanClass: "md:col-span-4",
    },
    {
      icon: DynamicAcceleration,
      metric: "(ax, ay, az) × g",
      metricLabel: i18n._({ id: "site.landing.bento.naval.metricLabel", message: "actions navales & levage" }),
      title: i18n._({ id: "site.landing.bento.naval.title", message: "Naval, levage & dynamique" }),
      body: i18n._({
        id: "site.landing.bento.naval.body",
        message:
          "Champs d'accélération 3D roulis / tangage / levage, analyse modale f₁..f₆, combinaisons CQC / SRSS (EN 1998-1), dérive inter-étages ELS et convois d'essieux EN 1991-2 LM1 avec lignes d'influence uz.",
      }),
      illustration: "/illustrations/bento-naval-dynamic.png",
      tags: [
        i18n._({ id: "site.landing.bento.naval.tag.modal", message: "Modal f₁..f₆" }),
        i18n._({ id: "site.landing.bento.naval.tag.cqc", message: "CQC / SRSS" }),
        i18n._({ id: "site.landing.bento.naval.tag.lm1", message: "EN 1991-2 LM1" }),
      ],
      spanClass: "md:col-span-4",
    },
    {
      icon: MagneticSnap,
      metric: "⌘Z",
      metricLabel: i18n._({ id: "site.landing.bento.cad.metricLabel", message: "optimiseur 1-clic" }),
      title: i18n._({ id: "site.landing.bento.cad.title", message: "CAO 3D interactive + optimiseur EC3" }),
      body: i18n._({
        id: "site.landing.bento.cad.body",
        message:
          "Accrochage magnétique 10/50/100 mm, import DXF / STEP / IGES, studio Sections Droites Composées (Huygens-Steiner, ANP, diagramme σ(z)) et optimiseur Pareto EC3 par groupes — annulable instantanément.",
      }),
      illustration: "/illustrations/bento-cad-optimizer.png",
      tags: [
        i18n._({ id: "site.landing.bento.cad.tag.import", message: "DXF / STEP / IGES" }),
        i18n._({ id: "site.landing.bento.cad.tag.sections", message: "PRS / RHS / CHS" }),
        i18n._({ id: "site.landing.bento.cad.tag.pareto", message: "Pareto EC3" }),
      ],
      spanClass: "md:col-span-4",
    },
    {
      icon: VolumetricMesh,
      metric: "CST + 9-DOF DKT",
      metricLabel: i18n._({ id: "site.landing.bento.fem2d.metricLabel", message: "éléments finis 2D" }),
      title: i18n._({ id: "site.landing.bento.fem2d.title", message: "FEM surfacique 2D : membrane CST & plaques minces DKT" }),
      body: i18n._({
        id: "site.landing.bento.fem2d.body",
        message:
          "Mailleur Delaunay contraint (CDT), contrainte/déformation plane CST et flexion de plaque mince DKT à 9 DDL (< 2 % d'erreur analytique de Navier) — résolus localement en Rust/WASM.",
      }),
      tags: [
        i18n._({ id: "site.landing.bento.fem2d.tag.cdt", message: "Mailleur CDT" }),
        i18n._({ id: "site.landing.bento.fem2d.tag.cst", message: "Membrane CST" }),
        i18n._({ id: "site.landing.bento.fem2d.tag.dkt", message: "Plaque DKT < 2 %" }),
      ],
      illustration: "/illustrations/bento-fem2d-dkt.png",
      spanClass: "md:col-span-6",
    },
    {
      icon: DynamicAcceleration,
      metric: "EN 1991-1-3/1-4 · §5.2.2",
      metricLabel: i18n._({ id: "site.landing.bento.climatePushover.metricLabel", message: "climat & pushover" }),
      title: i18n._({ id: "site.landing.bento.climatePushover.title", message: "Vent & neige 3D, flambement auto §5.2.2 & pushover" }),
      body: i18n._({
        id: "site.landing.bento.climatePushover.body",
        message:
          "Projection 3D automatique du vent EN 1991-1-4 (qp(z), cpe,10) et de la neige EN 1991-1-3 (μ1/μ2), classification sway §5.2.2 (αcr, ky/kz) et analyse pushover non-linéaire à rotules plastiques EN 1998-1.",
      }),
      tags: [
        i18n._({ id: "site.landing.bento.climatePushover.tag.wind", message: "Vent EN 1991-1-4" }),
        i18n._({ id: "site.landing.bento.climatePushover.tag.snow", message: "Neige EN 1991-1-3" }),
        i18n._({ id: "site.landing.bento.climatePushover.tag.pushover", message: "Pushover & §5.2.2" }),
      ],
      illustration: "/illustrations/bento-climate-pushover.png",
      spanClass: "md:col-span-6",
    },
    {
      icon: SteelJointIcon,
      metric: "A4 · .docx · IFC4",
      metricLabel: i18n._({ id: "site.landing.bento.report.metricLabel", message: "exports vectoriels" }),
      title: i18n._({ id: "site.landing.bento.report.title", message: "Note de calcul vectorielle & BIM" }),
      body: i18n._({
        id: "site.landing.bento.report.body",
        message:
          "PDF A4 vectoriel Takumi (polices embarquées), .docx structuré, BIM IFC4 / SAF / OpenSees / glTF et maquette 3D HTML autonome — la note de calcul sort prête à signer.",
      }),
      illustration: "/illustrations/bento-report-bim.png",
      spanClass: "md:col-span-8",
    },
    {
      icon: Lock,
      metric: i18n._({ id: "site.landing.bento.localFirst.metric", message: "0 octet" }),
      metricLabel: i18n._({ id: "site.landing.bento.localFirst.metricLabel", message: "zéro cloud" }),
      title: i18n._({ id: "site.landing.bento.localFirst.title", message: "Local-first, RGPD par conception" }),
      body: i18n._({
        id: "site.landing.bento.localFirst.body",
        message:
          "Projets chiffrés dans IndexedDB, partage par URL compressée, service worker hors-ligne : aucune donnée d'ingénierie ne quitte votre poste.",
      }),
      illustration: "/illustrations/bento-local-first.png",
      spanClass: "md:col-span-4",
    },
  ];
}

/**
 * 5-step engineering pipeline strip — the studio's single navigation spine
 * (DESIGN.md §1) surfaced on the marketing site as deep-link jump pills: each
 * step opens the matching studio route in the active locale. Prerendered SSR.
 */
function PipelineStrip({ locale }: { locale: ReturnType<typeof currentSiteLocale> }) {
  const steps: { label: string; desc: string; href: string; tag: string }[] = [
    {
      label: i18n._({ id: "site.landing.pipeline.s1", message: "Géométrie & Générateurs" }),
      desc: i18n._({ id: "site.landing.pipeline.s1.desc", message: "CAO @x,y,z, 8 générateurs paramétriques" }),
      href: studioHref("/geometry?template=portal-frame"),
      tag: "L<θ · L<θ<φ",
    },
    {
      label: i18n._({ id: "site.landing.pipeline.s2", message: "Liaisons & Étages" }),
      desc: i18n._({ id: "site.landing.pipeline.s2.desc", message: "Encastrements, rotules, appuis élastiques" }),
      href: studioHref("/geometry?template=mezzanine"),
      tag: "6 DDL",
    },
    {
      label: i18n._({ id: "site.landing.pipeline.s3", message: "Charges & Climat 3D" }),
      desc: i18n._({ id: "site.landing.pipeline.s3.desc", message: "Vent & neige EN 1991, accélérations navales" }),
      href: studioHref("/loads"),
      tag: "EN 1991-1-3/1-4",
    },
    {
      label: i18n._({ id: "site.landing.pipeline.s4", message: "Solveur & Eurocodes" }),
      desc: i18n._({ id: "site.landing.pipeline.s4.desc", message: "Timoshenko, P-Δ, flambement, EC3 6.61/6.62" }),
      href: studioHref("/analysis"),
      tag: "EN 1990 → 1999",
    },
    {
      label: i18n._({ id: "site.landing.pipeline.s5", message: "Note PDF/A & BIM" }),
      desc: i18n._({ id: "site.landing.pipeline.s5.desc", message: "PDF/A vectoriel, IFC4, SAF, .docx signé" }),
      href: studioHref("/report"),
      tag: "Ed25519 + SHA-256",
    },
  ];
  return (
    <section
      className="border-b border-hairline bg-canvas"
      data-testid="pipeline-strip"
      aria-label={i18n._({ id: "site.landing.pipeline.aria", message: "Pipeline d'ingénierie en 5 étapes" })}
    >
      <div className="mx-auto max-w-6xl px-4 py-10 sm:px-6">
        <div className="mb-5 flex flex-wrap items-end justify-between gap-3">
          <div>
            <span className="font-data inline-flex items-center rounded-xs border border-hairline bg-panel px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-accent">
              <Trans id="site.landing.pipeline.eyebrow" message="Pipeline d'ingénierie" />
            </span>
            <h2 className="mt-2 text-balance text-[22px] font-semibold leading-7 tracking-tight text-ink-primary">
              <Trans id="site.landing.pipeline.title" message="Du modèle à la note signée, en 5 étapes." />
            </h2>
          </div>
          <p className="max-w-md text-[13px] leading-5 text-ink-secondary">
            <Trans id="site.landing.pipeline.intro" message="Chaque pilule ouvre l'étape correspondante de l'atelier, dans votre langue — la même colonne vertébrale que dans le studio." />
          </p>
        </div>
        <ol className="grid grid-cols-2 gap-2.5 sm:grid-cols-3 lg:grid-cols-5">
          {steps.map((step, idx) => (
            <li key={step.label}>
              <a
                href={step.href}
                data-testid={`pipeline-step-${idx + 1}`}
                onClick={() => void trackSiteEvent("pipeline_step_clicked", { step: idx + 1, locale })}
                className="group flex h-full flex-col gap-2 rounded-md border border-hairline bg-panel p-3 transition-all hover:-translate-y-0.5 hover:border-accent hover:shadow-[0_8px_24px_rgba(15,23,42,0.08)]"
              >
                <div className="flex items-center justify-between">
                  <span className="font-data flex h-6 w-6 items-center justify-center rounded-sm bg-accent text-[11px] font-semibold text-white">
                    {idx + 1}
                  </span>
                  <span className="font-data rounded-xs border border-hairline bg-canvas px-1.5 py-0.5 text-[9px] text-ink-secondary">
                    {step.tag}
                  </span>
                </div>
                <span className="text-[13px] font-semibold leading-4 text-ink-primary group-hover:text-accent">
                  {step.label}
                </span>
                <span className="text-[11px] leading-4 text-ink-secondary">{step.desc}</span>
                <span className="font-data mt-auto inline-flex items-center gap-1 text-[10px] font-medium text-accent">
                  <Trans id="site.landing.pipeline.open" message="Ouvrir" />
                  <ArrowRight size={11} strokeWidth={1.5} aria-hidden className="transition-transform group-hover:translate-x-0.5" />
                </span>
              </a>
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
}

/**
 * M15–M22 studio capabilities strip — the AutoCAD-style command line, the
 * 12-mode snap v2 + 8 parametric generators, the Model Doctor, the automated
 * nomenclature / paint Am/V / 3D CoG, and the Ed25519-signed BET calculation
 * notes with SHA-256 model fingerprints. Showcased across all 4 locales.
 */
function CapabilitiesStrip() {
  const caps: { icon: React.ComponentType<{ size?: number }>; tag: string; title: string; body: string }[] = [
    {
      icon: Terminal,
      tag: "@x,y,z · L<θ · L<θ<φ",
      title: i18n._({ id: "site.landing.cap.cmdline.title", message: "Ligne de commande AutoCAD-style" }),
      body: i18n._({
        id: "site.landing.cap.cmdline.body",
        message:
          "Saisie coordonnée @x,y,z, longueur-cap L<θ et double inclinaison L<θ<φ, accrochage magnétique 12 modes v2 (nœud, milieu, grille, intersection) et 8 générateurs paramétriques : Pratt, Howe, Warren, bow-string, portique bi-pente, passerelle, mezzanine, ossature BA.",
      }),
    },
    {
      icon: Stethoscope,
      tag: "15 défauts · auto-repair",
      title: i18n._({ id: "site.landing.cap.doctor.title", message: "Model Doctor — 15 familles de défauts" }),
      body: i18n._({
        id: "site.landing.cap.doctor.body",
        message:
          "Détection 1-clic des nœuds confondus, barres en double, appuis surabondants, masses orphelines, sections non profilées et 10 autres familles ; réparation automatique tracée dans le journal d'annulation groupé.",
      }),
    },
    {
      icon: Gauge,
      tag: "Am/V · CoG 3D",
      title: i18n._({ id: "site.landing.cap.nomenclature.title", message: "Nomenclature, peinture Am/V & CoG 3D" }),
      body: i18n._({
        id: "site.landing.cap.nomenclature.body",
        message:
          "Nomenclature CSV/XLSX automatique (parité masse solveur 1e-9), surface de peinture Am/V par profilé et centre de gravité 3D par niveau — exportés prêts pour le métré et la logistique de levage.",
      }),
    },
    {
      icon: FileCheck2,
      tag: "Ed25519 · SHA-256",
      title: i18n._({ id: "site.landing.cap.signed.title", message: "Notes de calcul signées Ed25519 + empreinte SHA-256" }),
      body: i18n._({
        id: "site.landing.cap.signed.body",
        message:
          "Chaque note PDF/A vectorielle (Takumi) et rapport .docx porte la signature Ed25519 du modèle et l'empreinte SHA-256 de la géométrie calculée — vérifiable hors-ligne par le contresignataire, sans appel réseau.",
      }),
    },
  ];
  return (
    <section
      className="border-b border-hairline bg-panel"
      data-testid="capabilities-strip"
      aria-label={i18n._({ id: "site.landing.cap.aria", message: "Capacités du studio M15 à M22" })}
    >
      <div className="mx-auto max-w-6xl px-4 py-14 sm:px-6">
        <MotionReveal>
          <div className="max-w-2xl">
            <span className="font-data inline-flex items-center rounded-xs border border-hairline bg-canvas px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-accent">
              <Trans id="site.landing.cap.eyebrow" message="Atelier · capacités récentes" />
            </span>
            <h2 className="mt-3 text-balance text-[24px] font-semibold leading-8 tracking-tight text-ink-primary">
              <Trans id="site.landing.cap.title" message="La précision d'un atelier CAO, la rigueur d'un moteur Eurocode." />
            </h2>
            <p className="mt-2 text-[14px] leading-6 text-ink-secondary">
              <Trans
                id="site.landing.cap.intro"
                message="Ligne de commande métrique, Model Doctor, métré automatique et notes signées — les capacités qui font gagner un temps de cotisation sur chaque affaire, en local sur votre poste."
              />
            </p>
          </div>
          <div className="mt-8 grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
            {caps.map((cap) => {
              const Icon = cap.icon;
              return (
                <article
                  key={cap.title}
                  className="flex h-full flex-col rounded-lg border border-hairline bg-canvas p-4 transition-all hover:-translate-y-0.5 hover:border-accent hover:shadow-[0_8px_24px_rgba(15,23,42,0.08)]"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="flex h-9 w-9 items-center justify-center rounded-sm bg-accent-tint text-accent">
                      <Icon size={20} />
                    </span>
                    <span className="font-data text-right text-[10px] leading-3 text-accent">{cap.tag}</span>
                  </div>
                  <h3 className="mt-3 text-[14px] font-semibold leading-5 text-ink-primary">{cap.title}</h3>
                  <p className="mt-1.5 text-[12.5px] leading-5 text-ink-secondary">{cap.body}</p>
                </article>
              );
            })}
          </div>
        </MotionReveal>
      </div>
    </section>
  );
}

export default function LandingPage(): React.ReactElement {
  const bento = buildBento();
  const faq = buildFaq();
  const locale = currentSiteLocale();
  const home = locale === "fr" ? "/" : `/${locale}`;
  const PROOF_METRICS: [string, string][] = [
    ["49 / 49", i18n._({ id: "site.landing.proof.benchmarks", message: "benchmarks analytiques" })],
    ["< 20 ms", i18n._({ id: "site.landing.proof.solver", message: "solveur Cholesky WASM" })],
    ["EN 1990 → 1999", i18n._({ id: "site.landing.proof.standards", message: "multi-matériaux" })],
    [
      i18n._({ id: "site.landing.proof.cloud", message: "0 octet cloud" }),
      i18n._({ id: "site.landing.proof.local", message: "100 % local-first" }),
    ],
  ];
  return (
    <I18nProvider i18n={siteI18n}>
    <div className="flex flex-col">
      {/* Hero — editorial left column + the interactive 3D stage island. */}
      <section
        className="border-b border-hairline bg-panel bg-[radial-gradient(#cbd5e1_1px,transparent_1px)] [background-size:20px_20px]"
      >
        <MotionReveal
          className="mx-auto grid max-w-6xl gap-8 px-4 py-14 sm:px-6 md:grid-cols-[1.05fr_0.95fr] md:items-start md:py-20"
        >
          <div>
            <div className="mb-4 flex items-center gap-3.5">
              <div className="relative shrink-0" style={{ width: 96, height: 96 }}>
                <img
                  id="hero-ssr-logo"
                  src="/logo-rdm-studio.png"
                  alt=""
                  aria-hidden="true"
                  width={96}
                  height={96}
                  loading="eager"
                  decoding="sync"
                  fetchPriority="high"
                  className="pointer-events-none absolute inset-0 h-full w-full object-contain transition-opacity duration-500 ease-out"
                />
                <div className="relative z-10 h-full w-full">
                  <Island component="SpectralLogoCube" chunk="SpectralLogoCube" strategy="load" />
                </div>
              </div>
              <span className="font-data inline-flex items-center gap-1.5 rounded-xs border border-hairline bg-canvas px-2.5 py-0.5 text-[10px] font-semibold tracking-wide text-accent">
                <span>v{SITE_VERSION}</span>
                <span className="text-ink-secondary" aria-hidden>·</span>
                <Trans id="site.landing.hero.badge" message="100 % OPEN SOURCE · GRATUIT & HORS-LIGNE" />
              </span>
            </div>
            <h1 className="text-balance text-[clamp(1.9rem,4.5vw,3rem)] font-semibold leading-[1.15] tracking-tight text-ink-primary">
              <Trans
                id="site.landing.hero.h1"
                message="Le calcul de structures 3D aux Eurocodes, entièrement sur votre poste."
              />
            </h1>
            <p className="mt-4 max-w-xl text-[15px] leading-6 text-ink-secondary">
              <Trans
                id="site.landing.hero.intro"
                message="RDM Studio réunit le solveur poutres 3D Timoshenko, la CAO interactive et les vérifications EN 1990 → 1999 dans un atelier local-first : vos projets restent dans votre navigateur, le solveur Rust tourne en WASM, aucun serveur ne voit vos données."
              />
            </p>
            <div className="mt-6 flex flex-wrap items-center gap-3">
              <a
                href={studioHref("/geometry")}
                data-testid="hero-cta"
                className="flex items-center gap-1.5 rounded-sm bg-accent px-4 py-2 text-[14px] font-semibold text-white hover:bg-accent-strong"
                onClick={() => void trackSiteEvent("seo_page_cta_clicked", { template: "hero" })}
              >
                <Trans id="site.landing.hero.cta" message="Ouvrir l'atelier 3D →" />
              </a>
              <a
                href={`#${sectionHash("models")}`}
                className="rounded-sm border border-hairline px-4 py-2 text-[14px] font-semibold text-ink-secondary hover:border-accent hover:text-accent"
              >
                <Trans id="site.landing.hero.explore" message="Explorer les 15 modèles" />
              </a>
            <a
              href="#desktop"
              className="inline-flex items-center gap-1.5 px-1 py-2 text-[13px] font-medium text-ink-secondary transition-colors hover:text-accent"
            >
              <Download size={14} />
              <Trans id="site.landing.desktop.cta" message="Télécharger l'app Desktop" />
            </a>
            
            </div>
            {/* Live technical badges — JetBrains Mono, hairline pills. */}
            <TooltipGroup openDelay={300} skipDelay={400} className="font-data mt-6 flex flex-wrap gap-2">
              {[
                [
                  i18n._({ id: "site.landing.hero.badge.solver", message: "Rust + WASM · < 20 ms" }),
                  i18n._({
                    id: "site.landing.hero.badge.solver.tip",
                    message:
                      "Solveur Timoshenko 3D compilé en WASM, résolution Cholesky creuse < 20 ms par pas de temps, exécutée localement.",
                  }),
                ],
                [
                  i18n._({
                    id: "site.landing.hero.badge.eurocodes",
                    message: "EN 1990 / 1991 / 1992 / 1993 / 1995 / 1998 / 1999",
                  }),
                  i18n._({
                    id: "site.landing.hero.badge.eurocodes.tip",
                    message:
                      "Tous les Eurocodes structurels : actions, acier, béton, bois, aluminium, seismic et feu.",
                  }),
                ],
                [
                  i18n._({ id: "site.landing.hero.badge.offline", message: "100 % hors-ligne & zéro cloud" }),
                  i18n._({
                    id: "site.landing.hero.badge.offline.tip",
                    message:
                      "Projets chiffrés dans IndexedDB, solveur Rust/WASM dans votre navigateur, aucune donnée ne quitte votre poste.",
                  }),
                ],
              ].map(([badge, tip]) => (
                <span key={badge} className="inline-flex rounded-xs border border-hairline bg-canvas px-2 py-1">
                  <Tooltip label={tip} side="top">
                    <span className="text-[11px] text-ink-secondary">{badge}</span>
                  </Tooltip>
                </span>
              ))}
            </TooltipGroup>
          </div>
          {/* Client-only hero island: the prerender emits the architectural
              SVG skeleton; WebGL swaps in after hydration. */}
          <Island component="Hero3D" chunk="Hero3D" strategy="visible" />
        </MotionReveal>
      </section>

      {/* 4-metric technical proof strip. */}
      <section
        className="border-b border-hairline bg-panel"
        data-testid="proof-strip"
        aria-label={i18n._({ id: "site.landing.proof.aria", message: "Preuves techniques" })}
      >
        <div className="mx-auto max-w-6xl px-4 sm:px-6">
          <div className="grid grid-cols-2 sm:grid-cols-4">
            {PROOF_METRICS.map(([metric, label], idx) => (
              <div
                key={metric}
                className={idx === 0 ? "flex flex-col gap-0.5 py-4 pr-4" : "flex flex-col gap-0.5 py-4 px-4 sm:border-l sm:border-hairline"}
              >
                <span className="font-data text-[15px] font-medium text-ink-primary">{metric}</span>
                <span className="text-[12px] text-ink-secondary">{label}</span>
              </div>
            ))}
          </div>
        </div>
      </section>

      {/* 5-step engineering pipeline strip — deep-link jump pills into the studio. */}
      <PipelineStrip locale={locale} />

      {/* Interactive 14-model showcase island. */}
      <section id={sectionHash("models")} className="scroll-mt-20 mx-auto max-w-6xl px-4 py-14 sm:px-6">
        <MotionReveal>
          <h2 className="text-balance text-[24px] font-semibold leading-8 tracking-tight text-ink-primary">
            <Trans id="site.landing.showcase.h2" message="Tous les modèles métiers — lancez-les en un clic." />
          </h2>
          <p className="mt-2 max-w-2xl text-[14px] leading-6 text-ink-secondary">
            <Trans
              id="site.landing.showcase.intro"
              message="Choisissez un secteur, puis un modèle : il s’ouvre profilé, appuyé et prêt à calculer dans l’atelier via le slug canonique (ex. {slug})."
              values={{
                slug: (
                  <code className="font-data rounded-xs border border-hairline bg-panel px-1.5 py-0.5 text-[12px] text-accent">
                    ?template=naval-cradle
                  </code>
                ),
              }}
            />
          </p>
          <div className="mt-6">
            <Island component="ShowcaseTabs" chunk="ShowcaseTabs" strategy="visible" />
          </div>
          <div className="mt-6 rounded-lg border border-hairline bg-panel p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="font-data text-[11px] font-semibold uppercase tracking-wider text-accent">
                <Trans id="site.landing.guides.label" message="Guides de calcul pas-à-pas (exemples chiffrés)" />
              </span>
              <span className="font-data text-[11px] text-ink-secondary">EN 1993 · EN 1995</span>
            </div>
            <div className="mt-3 grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
              {(
                [
                  {
                    key: "portal" as GuideKey,
                    code: "EN 1993-1-1 §6.61",
                    label: i18n._({ id: "site.landing.guides.portal", message: "Portique acier HEA / IPE" }),
                    input: i18n._({ id: "site.landing.guides.portal.input", message: "HEA 200 · 18 m · NEd 180 kN" }),
                    output: i18n._({ id: "site.landing.guides.portal.output", message: "η interaction = 0,61" }),
                  },
                  {
                    key: "ipe" as GuideKey,
                    code: "EN 1993-1-1 §6.2.5",
                    label: i18n._({ id: "site.landing.guides.beam", message: "Poutre IPE fléchie & flèche" }),
                    input: i18n._({ id: "site.landing.guides.beam.input", message: "IPE 300 · 6 m · q 15 kN/m" }),
                    output: i18n._({ id: "site.landing.guides.beam.output", message: "η flèche = 0,80" }),
                  },
                  {
                    key: "naval" as GuideKey,
                    code: "EN 1990 · DNV",
                    label: i18n._({ id: "site.landing.guides.cradle", message: "Berceau de levage naval" }),
                    input: i18n._({ id: "site.landing.guides.cradle.input", message: "IPE 200 · 12 t · az 1,3 g" }),
                    output: i18n._({ id: "site.landing.guides.cradle.output", message: "η flexion = 0,59" }),
                  },
                  {
                    key: "timber" as GuideKey,
                    code: "EN 1995-1-1 GL24h",
                    label: i18n._({ id: "site.landing.guides.timber", message: "Poutre lamellé-collé GL24h" }),
                    input: i18n._({ id: "site.landing.guides.timber.input", message: "GL24h · 160×320 · 6 m" }),
                    output: i18n._({ id: "site.landing.guides.timber.output", message: "η flexion = 0,67" }),
                  },
                ] as const
              ).map((g) => {
                const href = guidePath(g.key, locale);
                return (
                  <a
                    key={g.key}
                    href={href}
                    data-testid={`guide-preview-${g.key}`}
                    onClick={(e) => {
                      e.preventDefault();
                      e.stopPropagation();
                      window.location.assign(href);
                    }}
                    className="group flex flex-col justify-between rounded-md border border-hairline bg-canvas px-3 py-2.5 transition-all hover:-translate-y-0.5 hover:border-accent hover:bg-accent-tint/40 hover:shadow-[0_8px_24px_rgba(15,23,42,0.08)]"
                  >
                    <span className="font-data text-[10px] font-medium text-accent">{g.code}</span>
                    <span className="mt-1 text-[12.5px] font-semibold leading-4 text-ink-primary group-hover:text-accent">
                      {g.label}
                    </span>
                    <div className="mt-2 flex flex-col gap-1">
                      <span className="font-data inline-flex items-center gap-1 text-[10px] text-ink-secondary">
                        <span className="rounded-xs border border-hairline bg-panel px-1 py-0.5 text-ink-muted">
                          <Trans id="site.calc.params.input" message="Entrée" />
                        </span>
                        <span className="min-w-0 truncate">{g.input}</span>
                      </span>
                      <span className="font-data inline-flex items-center gap-1 text-[10px] text-ink-secondary">
                        <span className="rounded-xs border border-pass-border bg-pass-bg px-1 py-0.5 text-pass-text">
                          <Trans id="site.calc.params.output" message="Sortie" />
                        </span>
                        <span className="min-w-0 truncate font-medium text-ink-primary">{g.output}</span>
                      </span>
                    </div>
                  </a>
                );
              })}
            </div>
          </div>
        </MotionReveal>
      </section>

      {/* Asymmetric 12-column Swiss Metrology Bento Grid. */}
      <section id={sectionHash("features")} className="scroll-mt-20 border-y border-hairline bg-panel">
        <div className="mx-auto max-w-6xl px-4 py-14 sm:px-6">
          <MotionReveal>
            <h2 className="text-balance text-[24px] font-semibold leading-8 tracking-tight text-ink-primary">
              <Trans
                id="site.landing.bento.h2"
                message="Un bureau d’études complet, du modèle à la note de calcul."
              />
            </h2>
            <div className="mt-8 grid grid-cols-1 gap-4 md:grid-cols-12">
              {bento.map((cap, index) => {
                const Icon = cap.icon;
                return (
                  <MotionReveal key={cap.title} className={cap.spanClass}>
                    <article
                      className="flex h-full flex-col rounded-lg border border-hairline bg-panel p-5 transition-all duration-200 hover:-translate-y-0.5 hover:border-accent/60 hover:shadow-[0_8px_24px_rgba(15,23,42,0.08)]"
                      data-testid={`bento-${index}`}
                      onClick={() => void trackBentoCardClicked(cap.title)}
                    >
                    <div className="flex items-center justify-between gap-3">
                      <span className="flex h-9 w-9 items-center justify-center rounded-sm bg-accent-tint text-accent">
                        <Icon size={22} />
                      </span>
                      <span className="font-data text-right text-[12px] leading-4 text-ink-secondary">
                        <span className="block text-[13px] font-medium text-ink-primary">
                          {cap.metric}
                        </span>
                        {cap.metricLabel}
                      </span>
                    </div>
                    <h3 className="mt-4 text-[15px] font-semibold text-ink-primary">{cap.title}</h3>
                    <p className="mt-1.5 text-[13px] leading-5 text-ink-secondary">{cap.body}</p>
                    {cap.formula !== undefined ? (
                      <div className="mt-2 flex items-center gap-2">
                        <span className="font-data rounded-sm border border-hairline bg-canvas px-2 py-1 text-[11px] text-accent">
                          {cap.formula}
                        </span>
                        <CopyButton
                          value={cap.formula}
                          label={i18n._({ id: "site.landing.bento.copyFormula", message: "Copier la formule" })}
                          copiedLabel={i18n._({ id: "site.landing.bento.copied", message: "Copié" })}
                          testId={`copy-formula-${index}`}
                          className="rounded-sm shrink-0"
                        />
                      </div>
                    ) : null}
                    {cap.tags !== undefined ? (
                      <ul className="mt-2 flex flex-wrap gap-1">
                        {cap.tags.map((tag) => (
                          <li
                            key={tag}
                            className="font-data rounded-xs border border-hairline bg-panel-subtle px-1.5 py-0.5 text-[10px] text-ink-secondary"
                          >
                            {tag}
                          </li>
                        ))}
                      </ul>
                    ) : null}
                    {cap.illustration !== undefined ? (
                      <img
                        src={`${cap.illustration}?v=${SITE_VERSION}`}
                        alt=""
                        loading="lazy"
                        width={960}
                    height={540}
                    className="mt-4 h-44 w-full bg-panel object-contain"
                      />
                    ) : null}
                    {cap.diagram === "local-first" ? (
                      <div className="mt-3 h-44 w-full border border-hairline rounded-sm bg-canvas p-2 flex items-center justify-center overflow-hidden">
                        <svg
                          width="100%"
                          height="100%"
                          viewBox="0 0 100 60"
                          fill="none"
                          xmlns="http://www.w3.org/2000/svg"
                          className="text-ink-secondary"
                        >
                          {/* Cobalt shield */}
                          <path
                            d="M20 8 L40 4 L60 8 L60 42 Q60 52 40 56 Q20 52 20 42 L20 8 Z"
                            stroke="#1D4ED8"
                            strokeWidth="2.5"
                            fill="#1D4ED8/10"
                            strokeLinejoin="round"
                          />
                          {/* Shield inner accent */}
                          <path
                            d="M30 20 L40 14 L50 20 L40 26 L30 20 Z"
                            stroke="#1D4ED8"
                            strokeWidth="2"
                            fill="none"
                            strokeLinejoin="round"
                          />
                          {/* Browser window (IndexedDB) */}
                          <rect x="6" y="36" width="16" height="12" rx="1.5" stroke="#E2E8F0" strokeWidth="1.5" fill="#FFFFFF" />
                          <rect x="8" y="36" width="12" height="3" rx="0.5" fill="#E2E8F0" />
                          <rect x="10" y="41" width="8" height="2" rx="0.5" fill="#E2E8F0" />
                          <rect x="10" y="44" width="6" height="2" rx="0.5" fill="#1D4ED8" />
                          {/* WASM Worker */}
                          <rect x="74" y="36" width="16" height="12" rx="1.5" stroke="#E2E8F0" strokeWidth="1.5" fill="#FFFFFF" />
                          <rect x="76" y="36" width="12" height="3" rx="0.5" fill="#E2E8F0" />
                          <rect x="78" y="41" width="8" height="2" rx="0.5" fill="#E2E8F0" />
                          <rect x="78" y="44" width="6" height="2" rx="0.5" fill="#1D4ED8" />
                          {/* Data flow arrows */}
                          <path d="M23 42 L29 42" stroke="#1D4ED8" strokeWidth="1.5" strokeLinecap="round" />
                          <path d="M32 42 L35 39 L32 36" stroke="#1D4ED8" strokeWidth="1.5" strokeLinecap="round" fill="none" />
                          <path d="M66 42 L71 42" stroke="#1D4ED8" strokeWidth="1.5" strokeLinecap="round" />
                          <path d="M74 42 L77 39 L74 36" stroke="#1D4ED8" strokeWidth="1.5" strokeLinecap="round" fill="none" />
                          {/* Blocked cloud (0 octet) — prohibition mark above a
                              single readable label; nothing overlaps the
                              WASM worker box below. */}
                          <circle cx="85" cy="15" r="8" stroke="#E2E8F0" strokeWidth="2" fill="none" />
                          <path d="M79 21 L91 9" stroke="#F2303F" strokeWidth="2" strokeLinecap="round" />
                          <text x="85" y="32" textAnchor="middle" fontSize="7" fontFamily="monospace" fill="#475569" fontWeight="600">{i18n._({ id: "site.landing.bento.localFirst.diagram", message: "0 octet" })}</text>
                        </svg>
                      </div>
                    ) : null}
                  </article>
                </MotionReveal>
              );
            })}
          </div>
        </MotionReveal>
      </div>
      </section>

      {/* M15–M22 studio capabilities — command line, Model Doctor, métré, notes signées. */}
      <CapabilitiesStrip />

      {/* Native Desktop Workstation (Tauri v2) — Dedicated section right after Bento */}
      <section className="border-b border-hairline bg-canvas">
        <div className="mx-auto max-w-6xl px-4 py-14 sm:px-6">
          <MotionReveal>
            {/* Native Desktop Workstation (Tauri v2) & Offline Installers */}
          <article
            id="desktop"
            data-testid="desktop-download-section"
            className=" rounded-lg border border-hairline bg-panel p-5 sm:p-6"
          >
            {/* Header row matching Swiss Metrology bento cards */}
            <div className="flex flex-wrap items-start justify-between gap-4 border-b border-hairline pb-5">
              <div className="flex items-start gap-3.5">
                <span className="flex h-10 w-10 shrink-0 items-center justify-center rounded-md bg-accent-tint text-accent">
                  <Monitor size={20} />
                </span>
                <div>
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-data rounded-xs border border-accent/30 bg-accent-tint px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-accent">
                      <Trans id="site.landing.desktop.badge" message="APPLICATION DESKTOP NATIVE · TAURI V2" />
                    </span>
                    <span className="font-data rounded-xs border border-hairline bg-canvas px-2 py-0.5 text-[10px] font-medium text-ink-secondary">
                      macOS · Windows · Linux
                    </span>
                  </div>
                  <h3 className="mt-2 text-[18px] font-semibold tracking-tight text-ink-primary">
                    <Trans
                      id="site.landing.desktop.title"
                      message="Poste d'ingénierie natif hors-ligne — macOS, Windows & Linux"
                    />
                  </h3>
                  <p className="mt-1 max-w-2xl text-[13.5px] leading-5 text-ink-secondary">
                    <Trans
                      id="site.landing.desktop.body"
                      message="Toute la puissance du moteur Rust sans navigateur : calcul multi-cœurs sans plafond mémoire, ouverture directe des fichiers .rdm et coffres chiffrés .rdmx sur votre réseau d'entreprise."
                    />
                  </p>
                </div>
              </div>

              <div className="flex flex-wrap items-center gap-2.5">
                <a
                  href={`${CONTACT_URL.replace(/\/discussions\/?$/, "/releases/latest")}`}
                  target="_blank"
                  rel="noopener noreferrer"
                  data-testid="desktop-download-cta"
                  className="inline-flex items-center justify-center gap-2 rounded-sm bg-accent px-4 py-2 text-[13px] font-semibold text-white transition-colors hover:bg-accent-strong"
                >
                  <Download size={15} />
                  <span>
                    <Trans id="site.landing.desktop.cta" message="Télécharger l'app Desktop" />
                  </span>
                </a>
                <a
                  href={docsHref("/reference/desktop-vault-and-privacy/")}
                  target="_blank"
                  rel="noopener noreferrer"
                  data-testid="desktop-docs-link"
                  className="inline-flex items-center justify-center rounded-sm border border-hairline bg-canvas px-3.5 py-2 text-[12.5px] font-medium text-ink-secondary transition-colors hover:border-accent hover:text-accent"
                >
                  <Trans id="site.landing.desktop.docs" message="Architecture & coffre .rdmx ↗" />
                </a>
              </div>
            </div>

            {/* 3 Visual Engineering Pillars */}
            <div className="mt-5 grid gap-4 sm:grid-cols-3">
              <div className="rounded-md border border-hairline bg-canvas p-4">
                <div className="flex items-center justify-between gap-2">
                  <span className="flex h-8 w-8 items-center justify-center rounded-sm bg-accent-tint text-accent">
                    <Cpu size={17} />
                  </span>
                  <span className="font-data text-[11px] font-semibold text-accent">RAYON + SIMD</span>
                </div>
                <h4 className="mt-3 text-[14px] font-semibold text-ink-primary">
                  <Trans id="site.landing.desktop.f1.title" message="Solveur multi-cœurs sans limite RAM" />
                </h4>
                <p className="mt-1 text-[12.5px] leading-5 text-ink-secondary">
                  <Trans
                    id="site.landing.desktop.f1.body"
                    message="Exécution native AVX2 / NEON sur tous les cœurs CPU pour les maillages FEM 2D denses et modèles > 10 000 DDL."
                  />
                </p>
              </div>

              <div className="rounded-md border border-hairline bg-canvas p-4">
                <div className="flex items-center justify-between gap-2">
                  <span className="flex h-8 w-8 items-center justify-center rounded-sm bg-accent-tint text-accent">
                    <HardDrive size={17} />
                  </span>
                  <span className="font-data text-[11px] font-semibold text-accent">.RDM · SMB / NFS</span>
                </div>
                <h4 className="mt-3 text-[14px] font-semibold text-ink-primary">
                  <Trans id="site.landing.desktop.f2.title" message="Association OS & serveur fichiers BET" />
                </h4>
                <p className="mt-1 text-[12.5px] leading-5 text-ink-secondary">
                  <Trans
                    id="site.landing.desktop.f2.body"
                    message="Ouverture double-clic des projets .rdm, sauvegarde atomique anti-corruption sur lecteur réseau et exports CAO/BIM directs."
                  />
                </p>
              </div>

              <div className="rounded-md border border-hairline bg-canvas p-4">
                <div className="flex items-center justify-between gap-2">
                  <span className="flex h-8 w-8 items-center justify-center rounded-sm bg-accent-tint text-accent">
                    <ShieldCheck size={17} />
                  </span>
                  <span className="font-data text-[11px] font-semibold text-accent">AES-256-GCM</span>
                </div>
                <h4 className="mt-3 text-[14px] font-semibold text-ink-primary">
                  <Trans id="site.landing.desktop.f3.title" message="Coffre .rdmx & réseau air-gapped" />
                </h4>
                <p className="mt-1 text-[12.5px] leading-5 text-ink-secondary">
                  <Trans
                    id="site.landing.desktop.f3.body"
                    message="Chiffrement local Argon2id, verrouillage automatique d'inactivité et activation de licence Ed25519 sans aucun appel réseau."
                  />
                </p>
              </div>
            </div>

            {/* Platform Installer Strip */}
            <div className="mt-4 flex flex-wrap items-center justify-between gap-2 rounded-sm border border-hairline bg-canvas px-3.5 py-2 text-[11.5px] text-ink-secondary">
              <span className="font-data font-semibold text-ink-primary">
                <Trans id="site.landing.desktop.installers" message="Installateurs natifs signés :" />
              </span>
              <div className="font-data flex flex-wrap items-center gap-3">
                <span>macOS Universal (.dmg)</span>
                <span className="text-hairline">|</span>
                <span>Windows x64 (.msi / .exe)</span>
                <span className="text-hairline">|</span>
                <span>Linux (.AppImage / .deb)</span>
              </div>
            </div>
          </article>
          </MotionReveal>
        </div>
      </section>

      {/* Open-Source Ecosystem — 100 % gratuit + sponsoring & B2B intranet. */}
      <section id={sectionHash("openSource")} className="scroll-mt-20 mx-auto max-w-6xl px-4 py-14 sm:px-6">
        <span id="tarifs" />
        <MotionReveal>
          <div className="max-w-2xl">
            <span className="font-data inline-flex items-center rounded-xs border border-hairline bg-panel px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-accent">
              <Trans id="site.landing.opensource.eyebrow" message="MODÈLE OUVERT & TRANSPARENT" />
            </span>
            <h2 className="mt-3 text-balance text-[24px] font-semibold leading-8 tracking-tight text-ink-primary">
              <Trans id="site.landing.opensource.h2" message="100 % des calculs gratuits — Option Branding BET à 29 €/mois" />
            </h2>
            <p className="mt-2 text-[14px] leading-6 text-ink-secondary">
              <Trans
                id="site.landing.opensource.intro"
                message="Aucun bridage sur le solveur, les normes ou le nombre de barres : tout le moteur de calcul est gratuit à vie, sans compte et sans cloud. Seule la personnalisation marque blanche de vos résultats et livrables (cartouche, logo, notes PDF et .docx) est proposée à 29 €/mois."
              />
            </p>
          </div>

          <div className="mt-8 grid items-stretch gap-5 sm:grid-cols-2">
            {/* Card 1: Open Source Edition */}
            <article
              className="flex h-full flex-col justify-between rounded-lg border border-hairline bg-panel p-5"
              data-testid="opensource-edition"
            >
              <div>
                <div className="flex items-center justify-between gap-2">
                  <h3 className="text-[16px] font-semibold text-ink-primary">
                    <Trans id="site.landing.opensource.edition.title" message="Édition Open Source" />
                  </h3>
                  <span className="font-data rounded-xs border border-hairline bg-canvas px-2 py-0.5 text-[10px] font-medium text-ink-secondary">
                    <Trans id="site.landing.opensource.edition.badge" message="MIT · HORS-LIGNE" />
                  </span>
                </div>

                <div className="mt-3 flex items-baseline gap-1.5">
                  <span className="font-data text-[24px] font-semibold tracking-tight text-ink-primary">
                    <Trans id="site.landing.opensource.edition.price" message="0 €" />
                  </span>
                  <span className="text-[12px] text-ink-secondary">
                    <Trans id="site.landing.opensource.edition.period" message="/ gratuit à vie" />
                  </span>
                </div>
                <p className="mt-1 text-[12.5px] text-ink-secondary">
                  <Trans id="site.landing.opensource.edition.subtitle" message="100 % du moteur d'ingénierie sans limite de nœuds ni de barres." />
                </p>

                <ul className="mt-4 space-y-2 border-t border-hairline pt-4 text-[13px] leading-5 text-ink-secondary">
                  <li className="flex items-start gap-2.5">
                    <Check size={15} className="mt-0.5 shrink-0 text-accent" />
                    <span>
                      <Trans id="site.landing.opensource.edition.b1" message="Solveur 3D Timoshenko, P-Δ, modal, flambement & pushover non-linéaire" />
                    </span>
                  </li>
                  <li className="flex items-start gap-2.5">
                    <Check size={15} className="mt-0.5 shrink-0 text-accent" />
                    <span>
                      <Trans id="site.landing.opensource.edition.b4" message="FEM surfacique 2D : mailleur CDT, membrane CST & plaques minces DKT" />
                    </span>
                  </li>
                  <li className="flex items-start gap-2.5">
                    <Check size={15} className="mt-0.5 shrink-0 text-accent" />
                    <span>
                      <Trans id="site.landing.opensource.edition.b5" message="Eurocodes EN 1990–1999 complets, vent/neige 3D & assemblages EC3-1-8" />
                    </span>
                  </li>
                  <li className="flex items-start gap-2.5">
                    <Check size={15} className="mt-0.5 shrink-0 text-accent" />
                    <span>
                      <Trans id="site.landing.opensource.edition.b2" message="15 modèles métiers, sections composées & optimiseur Pareto EC3" />
                    </span>
                  </li>
                  <li className="flex items-start gap-2.5">
                    <Check size={15} className="mt-0.5 shrink-0 text-accent" />
                    <span>
                      <Trans id="site.landing.opensource.edition.b3" message="Exécution 100 % locale dans votre navigateur — zéro compte, zéro cloud" />
                    </span>
                  </li>
                </ul>
              </div>

              <a
                href={studioHref("/geometry")}
                data-testid="opensource-cta"
                className="mt-5 flex items-center justify-center rounded-sm py-2 bg-accent px-4 text-[13px] font-semibold text-white transition-colors hover:bg-accent-strong"
                onClick={() => void trackOpensourceCtaClicked()}
              >
                <Trans id="site.landing.opensource.edition.cta" message="Ouvrir l'atelier 3D →" />
              </a>
            </article>

            {/* Card 2: Engineering Firm White-Label Branding */}
            <article
              className="flex h-full flex-col justify-between rounded-lg border border-accent bg-panel p-5"
              data-testid="pricing-branding"
            >
              <div>
                <div className="flex items-center justify-between gap-2">
                  <h3 className="text-[16px] font-semibold text-ink-primary">
                    <Trans id="site.landing.branding.title" message="Branding Bureau d'Études" />
                  </h3>
                  <span className="font-data rounded-xs bg-accent-tint px-2 py-0.5 text-[10px] font-semibold text-accent">
                    <Trans id="site.landing.branding.badge" message="MARQUE BLANCHE BET" />
                  </span>
                </div>

                <div className="mt-3 flex items-baseline gap-1.5">
                  <span className="font-data text-[24px] font-semibold tracking-tight text-ink-primary">
                    <Trans id="site.landing.branding.price" message="29 €" />
                  </span>
                  <span className="text-[12px] text-ink-secondary">
                    <Trans id="site.landing.branding.period" message="/ mois · sans engagement" />
                  </span>
                </div>
                <p className="mt-1 text-[12.5px] text-ink-secondary">
                  <Trans id="site.landing.branding.subtitle" message="Signez vos notes de calcul et livrables clients à l'identité de votre cabinet." />
                </p>

                <ul className="mt-4 space-y-2 border-t border-hairline pt-4 text-[13px] leading-5 text-ink-secondary">
                  <li className="flex items-start gap-2.5">
                    <Check size={15} className="mt-0.5 shrink-0 text-accent" />
                    <span>
                      <Trans id="site.landing.branding.b3" message="Strictement 100 % des mêmes calculs, solveurs et normes (aucun bridage)" />
                    </span>
                  </li>
                  <li className="flex items-start gap-2.5">
                    <Check size={15} className="mt-0.5 shrink-0 text-accent" />
                    <span>
                      <Trans id="site.landing.branding.b1" message="Logo, en-tête et cartouche complet du bureau d'études sur vos livrables" />
                    </span>
                  </li>
                  <li className="flex items-start gap-2.5">
                    <Check size={15} className="mt-0.5 shrink-0 text-accent" />
                    <span>
                      <Trans id="site.landing.branding.b4" message="Notes de calcul vectorielles PDF A4 et rapports .docx prêts à viser" />
                    </span>
                  </li>
                  <li className="flex items-start gap-2.5">
                    <Check size={15} className="mt-0.5 shrink-0 text-accent" />
                    <span>
                      <Trans id="site.landing.branding.b2" message="Suppression intégrale du filigrane RDM Studio sur résultats et exports" />
                    </span>
                  </li>
                  <li className="flex items-start gap-2.5">
                    <Check size={15} className="mt-0.5 shrink-0 text-accent" />
                    <span>
                      <Trans id="site.landing.branding.b5" message="Abonnement mensuel résiliable en un clic · activation immédiate" />
                    </span>
                  </li>
                </ul>
              </div>

              <Island component="ProCheckout" chunk="ProCheckout" strategy="load" props={{ locale, fallbackHref: studioHref("/geometry") }} />
            </article>
          </div>
        </MotionReveal>
      </section>

      {/* Eurocode Starter Kit & Email Lead Magnet funnel (Umami-instrumented). */}
      <section className="border-t border-hairline bg-canvas">
        <div className="mx-auto max-w-4xl px-4 py-12 sm:px-6">
          <MotionReveal>
            <Island component="LeadMagnet" chunk="LeadMagnet" strategy="visible" props={{ locale }} />
          </MotionReveal>
        </div>
      </section>

      {/* Engineering FAQ island — smooth ExpandablePanels with topic filters. */}
      <section className="border-t border-hairline bg-panel">
        <div className="mx-auto max-w-4xl px-4 py-14 sm:px-6">
          <MotionReveal>
            <div className="flex flex-wrap items-end justify-between gap-4">
              <div>
                <span className="font-data inline-flex items-center rounded-xs border border-hairline bg-canvas px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-accent">
                  <Trans id="site.landing.faq.eyebrow" message="SPÉCIFICATIONS & ARCHITECTURE" />
                </span>
                <h2 className="mt-2 text-balance text-[24px] font-semibold leading-8 tracking-tight text-ink-primary">
                  <Trans id="site.landing.faq.h2" message="Questions d'ingénieurs" />
                </h2>
                <p className="mt-1 text-[13.5px] text-ink-secondary">
                  <Trans id="site.landing.faq.subtitle" message="Hypothèses mécaniques, traçabilité Eurocodes, formats CAO/BIM et exécution locale." />
                </p>
              </div>
              <div className="flex items-center gap-2">
                <a href={docsHref("/")} target="_blank" rel="noreferrer" className="font-data rounded-sm border border-hairline bg-canvas px-3 py-1.5 text-[12px] font-medium text-ink-secondary transition-colors hover:border-accent hover:text-accent">
                  <Trans id="site.landing.faq.docsLink" message="Documentation technique ↗" />
                </a>
                <a href={CONTACT_URL} target="_blank" rel="noreferrer" className="font-data rounded-sm border border-hairline bg-canvas px-3 py-1.5 text-[12px] font-medium text-ink-secondary transition-colors hover:border-accent hover:text-accent">
                  <Trans id="site.landing.faq.discussionsLink" message="GitHub Discussions ↗" />
                </a>
              </div>
            </div>
            <div className="mt-6">
              <Island component="FaqAccordion" chunk="FaqAccordion" strategy="visible" props={{ faq }} />
            </div>
          </MotionReveal>
        </div>
      </section>
    </div>
    </I18nProvider>
  );
}
