import type { ComponentType } from "react";
import { isTauri } from "@tauri-apps/api/core";
import {
  createFileRoute,
  Link,
  Outlet,
  redirect,
  useLocation,
  useMatches,
} from "@tanstack/react-router";
import {
  Component,
  lazy,
  Suspense,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
  type ErrorInfo,
  type ReactNode,
} from "react";
import { motion } from "motion/react";
import { Trans, useLingui } from "@lingui/react/macro";
import { BadgeCheck, ChevronDown, Compass, MessageSquarePlus } from "lucide-react";
import { retainSearchParams } from "@tanstack/react-router";
import { getStudioSteps } from "@/router";
import { useMediaQuery } from "@/hooks/useMediaQuery";
import { SettingsPopover } from "@/components/SettingsPopover";
import { ValidationModal } from "@/components/ValidationModal";
import { OnboardingTour } from "@/components/OnboardingTour";
import { ProjectGalleryModal } from "@/components/ProjectGalleryModal";
import { WhatsNewModal, WhatsNewTrigger } from "@/components/WhatsNewModal";
const Fem2dStudioModal = lazy(() =>
  import("@/components/Fem2dStudioModal").then((m) => ({ default: m.Fem2dStudioModal })),
);
const ClimaticLoadsModal = lazy(() =>
  import("@/components/ClimaticLoadsModal").then((m) => ({ default: m.ClimaticLoadsModal })),
);
// M16.15–M16.45: dynamics lens, footing studio, foundation table, signed
// review and encrypted share — shell-level modals (⌘K + header triggers).
import { DynamicsLensModal } from "@/components/DynamicsLensModal";
import { FootingStudioModal } from "@/components/FootingStudioModal";
import { FoundationTablePanel } from "@/components/FoundationTablePanel";
import { ReviewPanel } from "@/components/ReviewPanel";
import { ShareSnapshotModal } from "@/components/ShareSnapshotModal";
import { FeedbackModal } from "@/components/FeedbackModal";
import { BetaFeedbackBar } from "@/components/BetaFeedbackBar";
import { startSessionRecorder } from "@/lib/sessionRecorder";
import { clearCrashGuard, hasSessionFault, startFlightRecorder } from "@/lib/flightRecorder";
import { startBetaTelemetryRelay } from "@/lib/betaTelemetryRelay";
import { TEST_IDS } from "@rdm-studio/ui/testIds";
import { SegmentedControl, Tooltip } from "@rdm-studio/ui/interior";
import { BrandMark, Button } from "@rdm-studio/ui/primitives";
import { openProjectOrCadFile } from "@/hooks/useFileOpening";
import { useProjectStore } from "@/state/projectStore";
import { parseProject, readSharedPayload, stripSharedPayload } from "@/lib/urlShare";
import { quickStartProject, rehydrateProject, type QuickStartKind } from "@/state/projectStore";
import { PersistentStage } from "@/viewport3d/PersistentStage";
import { KeycapHint } from "@/components/KeycapHints";
import { StudioBaseSearchSchema, type StudioBaseSearch } from "@/schemas/searchParams.schema";
import { trackProductEvent } from "@/lib/productTelemetry";

/**
 * `_studio` pathless layout (v2.1.2): the locked `100dvh` CAD workstation
 * — the redesigned 48px Swiss Metrology header (h-12, uniform 28px h-7
 * controls, grouped hairline dividers), the 5-step workflow bar (derived
 * from `getStudioSteps()`), the ONE persistent 3D stage and the phone tab
 * bar live here, NOT in `__root`.
 *
 * URL entry contracts handled by `beforeLoad`:
 * - `?p=<lz-string>` — compressed `.rdm` share link, Valibot-validated,
 *   hydrated BEFORE the first studio render then STRIPPED from the URL.
 * - `?template=<slug>` — quick-start gallery model, loaded then
 *   stripped the same way. `quickStartProject` resolves every slug:
 *   the canonical English slugs (`portal-frame`, `warren-truss`,
 *   `continuous-beam`, `cantilever`, `naval-cradle`, `lifting-beam`,
 *   `workshop-jib`), all `ENGINEERING_TEMPLATES` ids, the English
 *   gallery slugs and the legacy aliases (`portique`, `warren`,
 *   `travees`, `potence`).
 * - Neither present — IndexedDB `rehydrateProject()` on the initial mount
 *   only (local-first continuity, zero cloud).
 *
 * `retainSearchParams` keeps the viewport/selection params (`beam`, `node`,
 * `view`, `render`, `snap`, `layers`) alive across Steps 1–5 navigation,
 * so the 3D viewport state and the current selection survive every step
 * switch WITHOUT any Zustand mirror.
 */

/** Runs once per page load: cold-start IndexedDB hydration guard. */
let didInitialRehydrate = false;

export const Route = createFileRoute("/_studio")({
  staticData: { surface: "studio" },
  validateSearch: StudioBaseSearchSchema,
  search: {
    middlewares: [retainSearchParams(["beam", "node", "view", "render", "snap", "layers"])],
  },
  beforeLoad: async ({ search, location }) => {
    const { p, template, ...rest } = search as StudioBaseSearch;
    if (template !== undefined) {
      didInitialRehydrate = true;
      useProjectStore.getState().loadProject(quickStartProject(template as QuickStartKind));
      throw redirect({ to: location.pathname, search: { ...rest }, replace: true });
    }
    // M14.0 (Zero-Bytes-Cloud): the shared project rides the URL HASH
    // FRAGMENT (`#p=<lz-string>`, never sent to HTTP servers/CDNs); the
    // legacy `?p=` query stays readable as a fallback. Either payload is
    // hydrated then stripped from the address bar.
    const shared = readSharedPayload(window.location.hash, window.location.search);
    if (shared !== null) {
      const parsed = parseProject(shared);
      if (parsed.ok) {
        useProjectStore.getState().loadProject(parsed.project as never);
      } else {
        console.warn("deep link rejected:", parsed.error);
      }
      didInitialRehydrate = true;
      stripSharedPayload(window.location.hash, window.location.search);
      throw redirect({ to: location.pathname, search: { ...rest }, replace: true });
    }
    if (typeof p === "string" && p.length > 0) {
      const parsed = parseProject(p);
      if (parsed.ok) {
        useProjectStore.getState().loadProject(parsed.project as never);
      } else {
        console.warn("deep link rejected:", parsed.error);
      }
      didInitialRehydrate = true;
      throw redirect({ to: location.pathname, search: { ...rest }, replace: true });
    }
    if (!didInitialRehydrate) {
      didInitialRehydrate = true;
      await rehydrateProject();
    }
  },
  component: StudioLayout,
});

/** Reads the persisted locale signal the i18n module maintains. */
function useProjectLocale(): "fr" | "en" {
  return useSyncExternalStore(
    (notify) => {
      window.addEventListener("rdm-locale-change", notify);
      return () => window.removeEventListener("rdm-locale-change", notify);
    },
    () => (window.localStorage.getItem("rdm-locale") === "en" ? "en" : "fr"),
    () => "fr",
  );
}

/**
 * v2.1.2 header locale switch: the interior.dev `SegmentedControl`
 * (shared `layoutId` spring pill, zero layout jump) at the uniform h-7
 * height — the FR / EN buttons keep their exact accessible names for the
 * v1.6.0 layout matrix.
 */
export function LocaleSwitch() {
  const current = useProjectLocale();
  const switchLocale = async (locale: "fr" | "en") => {
    const { activateLocale } = await import("@/i18n/i18n");
    await activateLocale(locale);
    void trackProductEvent("locale_switched", { from: current, to: locale });
  };
  return (
    <SegmentedControl
      size="sm"
      className="shrink-0"
      value={current}
      onValueChange={(next) => void switchLocale(next === "en" ? "en" : "fr")}
      options={[
        { value: "fr", label: "FR" },
        { value: "en", label: "EN" },
      ]}
    />
  );
}

/** Offline status pill (DESIGN.md §7.7). */
function OfflinePill() {
  const [online, setOnline] = useState(() => navigator.onLine);
  useEffect(() => {
    const update = () => setOnline(navigator.onLine);
    window.addEventListener("online", update);
    window.addEventListener("offline", update);
    return () => {
      window.removeEventListener("online", update);
      window.removeEventListener("offline", update);
    };
  }, []);
  if (online) {
    return null;
  }
  return (
    <span className="rounded border border-warn-border bg-warn-bg px-1.5 py-0.5 font-data text-[11px] text-warn-text">
      Mode hors-ligne actif
    </span>
  );
}

/**
 * v2.1.2 inline-editable project title: click to edit, `Enter` saves
 * (`setName`), `Escape` cancels, blur commits the draft unchanged.
 */
function AnimatedStepIcon({
  path,
  active,
  engaged,
  size = 20,
}: {
  Icon?: React.ComponentType<{ size?: number; className?: string }>;
  path: string;
  active: boolean;
  engaged: boolean;
  size?: number;
}) {
  const accent = active || engaged ? "var(--color-accent)" : "var(--color-ink-muted)";

  if (path === "/geometry") {
    return (
      <svg
        width={size}
        height={size}
        viewBox="0 0 24 24"
        fill="none"
        stroke="var(--color-ink-secondary)"
        strokeWidth={1.15}
        strokeLinecap="round"
        strokeLinejoin="round"
        aria-hidden="true"
        className="shrink-0 overflow-visible"
      >
        <motion.polygon
          points="4,10 13,5 20,8 20,15 11,20 4,17"
          animate={engaged ? { scale: [1, 1.04, 1] } : { scale: 1 }}
          style={{ transformOrigin: "12px 12.5px" }}
          transition={{ duration: 0.45, ease: "easeOut" }}
        />
        <motion.polyline
          points="4,10 11,13 20,8"
          stroke={accent}
          animate={engaged ? { pathLength: [0.25, 1] } : { pathLength: 1 }}
          transition={{ duration: 0.42, ease: "easeOut" }}
        />
        <motion.line
          x1="11"
          y1="13"
          x2="11"
          y2="20"
          stroke={accent}
          animate={engaged ? { pathLength: [0, 1] } : { pathLength: 1 }}
          transition={{ duration: 0.35, delay: 0.08, ease: "easeOut" }}
        />
        <motion.circle
          cx="11"
          cy="13"
          r="1.35"
          fill={accent}
          stroke="none"
          initial={false}
          animate={{ scale: engaged ? 1 : 0, opacity: engaged ? 1 : 0 }}
          transition={{ type: "spring", stiffness: 520, damping: 26 }}
        />
      </svg>
    );
  }

  if (path === "/supports") {
    return (
      <svg
        width={size}
        height={size}
        viewBox="0 0 24 24"
        fill="none"
        stroke="var(--color-ink-secondary)"
        strokeWidth={1.15}
        strokeLinecap="round"
        strokeLinejoin="round"
        aria-hidden="true"
        className="shrink-0 overflow-visible"
      >
        <line x1="7" y1="5" x2="7" y2="19" />
        <motion.line
          x1="7"
          y1="12"
          x2="19"
          y2="12"
          stroke={accent}
          animate={engaged ? { pathLength: [0.35, 1] } : { pathLength: 1 }}
          transition={{ duration: 0.38, ease: "easeOut" }}
        />
        <motion.line
          x1={4}
          y1={7}
          x2={7}
          y2={5}
          animate={engaged ? { x: [0, -1.2, 0], opacity: [0.55, 1] } : { x: 0, opacity: 1 }}
          transition={{ duration: 0.32, delay: 0, ease: "easeOut" }}
        />
        <motion.line
          x1={4}
          y1={11}
          x2={7}
          y2={9}
          animate={engaged ? { x: [0, -1.2, 0], opacity: [0.55, 1] } : { x: 0, opacity: 1 }}
          transition={{ duration: 0.32, delay: 0.045, ease: "easeOut" }}
        />
        <motion.line
          x1={4}
          y1={15}
          x2={7}
          y2={13}
          animate={engaged ? { x: [0, -1.2, 0], opacity: [0.55, 1] } : { x: 0, opacity: 1 }}
          transition={{ duration: 0.32, delay: 0.09, ease: "easeOut" }}
        />
        <motion.line
          x1={4}
          y1={19}
          x2={7}
          y2={17}
          animate={engaged ? { x: [0, -1.2, 0], opacity: [0.55, 1] } : { x: 0, opacity: 1 }}
          transition={{ duration: 0.32, delay: 0.135, ease: "easeOut" }}
        />
        <motion.circle
          cx="7"
          cy="12"
          r="1.4"
          fill={accent}
          stroke="none"
          initial={false}
          animate={{ scale: engaged ? 1 : 0, opacity: engaged ? 1 : 0 }}
          transition={{ type: "spring", stiffness: 520, damping: 26 }}
        />
      </svg>
    );
  }

  if (path === "/loads") {
    return (
      <svg
        width={size}
        height={size}
        viewBox="0 0 24 24"
        fill="none"
        stroke="var(--color-ink-secondary)"
        strokeWidth={1.15}
        strokeLinecap="round"
        strokeLinejoin="round"
        aria-hidden="true"
        className="shrink-0 overflow-visible"
      >
        <motion.g
          stroke={accent}
          animate={engaged ? { y: [0, 1.8, 0] } : { y: 0 }}
          transition={{ duration: 0.48, ease: [0.22, 1, 0.36, 1] }}
        >
          <line x1="12" y1="4" x2="12" y2="14.5" />
          <polyline points="9,11.5 12,14.5 15,11.5" />
        </motion.g>
        <motion.circle
          cx="12"
          cy="18.25"
          r="2.25"
          animate={
            engaged
              ? {
                  scale: [1, 1.24, 1],
                  stroke: [
                    "var(--color-ink-secondary)",
                    "var(--color-accent)",
                    "var(--color-ink-secondary)",
                  ],
                }
              : { scale: 1 }
          }
          style={{ transformOrigin: "12px 18.25px" }}
          transition={{ duration: 0.45, delay: 0.08, ease: "easeOut" }}
        />
      </svg>
    );
  }

  if (path === "/results") {
    return (
      <svg
        width={size}
        height={size}
        viewBox="0 0 24 24"
        fill="none"
        stroke="var(--color-ink-secondary)"
        strokeWidth={1.15}
        strokeLinecap="round"
        strokeLinejoin="round"
        aria-hidden="true"
        className="shrink-0 overflow-visible"
      >
        <rect x="4" y="9" width="16" height="6" rx="0.75" />
        <motion.line
          x1="12"
          y1="4.5"
          x2="12"
          y2="19.5"
          stroke="var(--color-accent)"
          strokeDasharray="2.5 2.5"
          animate={
            engaged
              ? { pathLength: [0.2, 1], strokeDashoffset: [5, 0] }
              : { pathLength: 1, strokeDashoffset: 0 }
          }
          transition={{ duration: 0.45, ease: "easeOut" }}
        />
      </svg>
    );
  }

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="var(--color-ink-secondary)"
      strokeWidth={1.15}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      className="shrink-0 overflow-visible"
    >
      <rect x="4" y="4" width="16" height="16" rx="2" />
      <motion.line
        x1="8"
        y1="10"
        x2="16"
        y2="10"
        stroke="var(--color-accent)"
        animate={engaged ? { pathLength: [0, 1] } : { pathLength: 1 }}
        transition={{ duration: 0.3, ease: "easeOut" }}
      />
      <motion.line
        x1="8"
        y1="14"
        x2="14"
        y2="14"
        stroke="var(--color-accent)"
        animate={engaged ? { pathLength: [0, 1] } : { pathLength: 1 }}
        transition={{ duration: 0.3, delay: 0.07, ease: "easeOut" }}
      />
      <motion.line
        x1="8"
        y1="18"
        x2="12"
        y2="18"
        stroke="var(--color-accent)"
        animate={engaged ? { pathLength: [0, 1] } : { pathLength: 1 }}
        transition={{ duration: 0.3, delay: 0.14, ease: "easeOut" }}
      />
    </svg>
  );
}

function HeaderActionsDropdown({
  betFaultSeen,
  onOpenWhatsNew,
  onOpenValidation,
  onOpenFeedback,
}: {
  betFaultSeen: boolean;
  onOpenWhatsNew: () => void;
  onOpenValidation: () => void;
  onOpenFeedback: () => void;
}) {
  const { t } = useLingui();
  const [open, setOpen] = useState(false);
  const hostRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (hostRef.current && !hostRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [open]);

  return (
    <div ref={hostRef} className="relative flex items-center xl:hidden">
      <button
        type="button"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={t`Menu outils et aide`}
        title={t`Menu outils et aide`}
        onClick={() => setOpen((v) => !v)}
        className="relative flex h-7 items-center gap-1 rounded-sm border border-hairline bg-panel px-2 text-[12px] font-medium text-ink-secondary transition-colors hover:bg-panel-subtle hover:text-ink-primary"
      >
        <span>⋯</span>
        <ChevronDown
          size={12}
          strokeWidth={1.6}
          className={`transition-transform ${open ? "rotate-180" : ""}`}
          aria-hidden
        />
        {betFaultSeen ? <span className="size-1.5 rounded-full bg-amber-500" aria-hidden /> : null}
      </button>
      {open ? (
        <div
          role="menu"
          aria-label={t`Outils de l'atelier`}
          className="absolute top-full right-0 z-50 mt-1.5 w-60 rounded-panel border border-hairline bg-panel p-1 shadow-lg"
        >
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              setOpen(false);
              window.dispatchEvent(new Event("rdm-open-palette"));
            }}
            className="flex w-full items-center justify-between rounded-sm px-2.5 py-1.5 text-left text-[12.5px] text-ink-secondary hover:bg-panel-subtle hover:text-ink-primary"
          >
            <span>
              <Trans>Palette de commandes</Trans>
            </span>
            <span className="font-data text-[10.5px] text-ink-muted">⌘K</span>
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              setOpen(false);
              onOpenWhatsNew();
            }}
            className="flex w-full items-center justify-between rounded-sm px-2.5 py-1.5 text-left text-[12.5px] text-ink-secondary hover:bg-panel-subtle hover:text-ink-primary"
          >
            <span>
              <Trans>Nouveautés</Trans>
            </span>
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              setOpen(false);
              onOpenValidation();
            }}
            className="flex w-full items-center justify-between rounded-sm px-2.5 py-1.5 text-left text-[12.5px] text-ink-secondary hover:bg-panel-subtle hover:text-ink-primary"
          >
            <span className="flex items-center gap-1.5">
              <BadgeCheck size={14} className="text-pass-text" aria-hidden />
              <span>
                <Trans>Validation (49 / 49)</Trans>
              </span>
            </span>
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              setOpen(false);
              onOpenFeedback();
            }}
            className="flex w-full items-center justify-between rounded-sm px-2.5 py-1.5 text-left text-[12.5px] text-ink-secondary hover:bg-panel-subtle hover:text-ink-primary"
          >
            <span className="flex items-center gap-1.5">
              <MessageSquarePlus size={14} aria-hidden />
              <span>
                <Trans>Retour & Studio Replay</Trans>
              </span>
            </span>
            {betFaultSeen ? (
              <span className="size-1.5 rounded-full bg-amber-500" aria-hidden />
            ) : null}
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              setOpen(false);
              window.dispatchEvent(new Event("rdm-start-tour"));
            }}
            className="flex w-full items-center justify-between rounded-sm px-2.5 py-1.5 text-left text-[12.5px] text-ink-secondary hover:bg-panel-subtle hover:text-ink-primary"
          >
            <span className="flex items-center gap-1.5">
              <Compass size={14} aria-hidden />
              <span>
                <Trans>Visite guidée illustrée</Trans>
              </span>
            </span>
          </button>
        </div>
      ) : null}
    </div>
  );
}

function ProjectTitle({ name }: { name: string }) {
  const setName = useProjectStore((s) => s.setName);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(name);
  const inputRef = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (editing) {
      inputRef.current?.select();
    }
  }, [editing]);
  if (!editing) {
    return (
      <button
        type="button"
        title="Renommer le projet"
        className="block min-w-0 max-w-[115px] truncate rounded px-1 py-0.5 text-left text-[12px] font-medium text-ink-primary hover:bg-panel-subtle sm:max-w-[160px] lg:max-w-[175px] xl:max-w-[220px]"
        data-testid="project-title"
        onClick={() => {
          setDraft(name);
          setEditing(true);
        }}
      >
        {name}
      </button>
    );
  }
  return (
    <input
      ref={inputRef}
      value={draft}
      aria-label="Nom du projet"
      data-testid="project-title-input"
      onChange={(e) => setDraft(e.target.value)}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          const trimmed = draft.trim();
          if (trimmed.length > 0) setName(trimmed);
          setEditing(false);
        }
        if (e.key === "Escape") {
          setDraft(name);
          setEditing(false);
        }
      }}
      onBlur={() => {
        setEditing(false);
      }}
      className="font-data h-7 w-44 rounded-sm border border-accent-ring bg-panel px-1.5 text-[12px] text-ink-primary focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent-ring"
    />
  );
}

function WorkflowStepLinks({
  steps,
  pathname,
  engagedStep,
  onEngageStep,
  translateShort,
  translateFull,
  variant,
}: {
  steps: readonly {
    path: string;
    stepOrder: number;
    label: string;
    mobileLabel: string;
    icon?: ComponentType<{ size?: number; className?: string }>;
  }[];
  pathname: string;
  engagedStep: string | null;
  onEngageStep: (path: string | null) => void;
  translateShort: (label: string) => string;
  translateFull: (label: string) => string;
  variant: "header" | "mobile";
}) {
  const isHeader = variant === "header";
  return (
    <>
      {steps.map((step) => {
        const active = pathname === step.path;
        const engaged = engagedStep === step.path;
        const shortLabel = translateShort(step.mobileLabel);
        const fullLabel = translateFull(step.label);
        return (
          <Link
            key={step.path}
            to={step.path}
            aria-current={active ? "page" : undefined}
            title={isHeader ? fullLabel : undefined}
            aria-label={`Étape ${step.stepOrder} : ${shortLabel}`}
            onMouseEnter={isHeader ? () => onEngageStep(step.path) : undefined}
            onMouseLeave={isHeader ? () => onEngageStep(engaged ? null : engagedStep) : undefined}
            onPointerDown={!isHeader ? () => onEngageStep(step.path) : undefined}
            onPointerUp={!isHeader ? () => onEngageStep(null) : undefined}
            onPointerCancel={!isHeader ? () => onEngageStep(null) : undefined}
            className={
              isHeader
                ? `group relative flex shrink-0 items-center gap-2 px-2.5 text-[13px] tracking-[-0.01em] transition-colors lg:px-3 ${
                    active
                      ? "font-semibold text-accent"
                      : "font-medium text-ink-secondary hover:text-ink-primary"
                  }`
                : `group relative flex flex-1 flex-col items-center justify-center gap-0.5 text-[10px] transition-colors ${
                    active ? "font-semibold text-accent" : "text-ink-secondary active:text-accent"
                  }`
            }
          >
            {isHeader && engaged && !active ? (
              <motion.span
                layoutId="stepper-hover"
                transition={{ type: "spring", stiffness: 500, damping: 38 }}
                className="pointer-events-none absolute inset-x-0.5 inset-y-2 rounded-md bg-panel-subtle/80"
              />
            ) : null}
            {step.icon !== undefined ? (
              <span
                className={`relative z-10 inline-flex shrink-0 transition-colors ${
                  active
                    ? "text-accent"
                    : isHeader
                      ? "text-ink-muted group-hover:text-accent"
                      : "text-ink-secondary group-active:text-accent"
                }`}
              >
                <AnimatedStepIcon
                  Icon={step.icon}
                  path={step.path}
                  active={active}
                  engaged={engaged || active}
                  size={isHeader ? 17 : 20}
                />
              </span>
            ) : null}
            <span className={isHeader ? "relative z-10 whitespace-nowrap" : "relative z-10"}>
              {shortLabel}
            </span>
            {active ? (
              <motion.span
                layoutId={isHeader ? "stepper-pill" : "mobile-stepper-pill"}
                transition={{ type: "spring", stiffness: 520, damping: 38 }}
                className={
                  isHeader
                    ? "absolute inset-x-1.5 bottom-0 h-[2px] rounded-full bg-accent"
                    : "absolute inset-x-3 top-0 h-[2px] rounded-full bg-accent"
                }
              />
            ) : null}
          </Link>
        );
      })}
    </>
  );
}

class StudioOutletErrorBoundary extends Component<
  { children: ReactNode; resetKey: string; onReportBug: () => void },
  { error: Error | null; prevKey: string }
> {
  override state: { error: Error | null; prevKey: string } = {
    error: null,
    prevKey: this.props.resetKey,
  };

  static getDerivedStateFromError(error: Error): { error: Error } {
    return { error };
  }

  static getDerivedStateFromProps(
    props: { resetKey: string },
    state: { error: Error | null; prevKey: string },
  ): { error: Error | null; prevKey: string } | null {
    if (props.resetKey !== state.prevKey) {
      return { error: null, prevKey: props.resetKey };
    }
    return null;
  }

  override componentDidCatch(error: Error, info: ErrorInfo): void {
    console.error("[StudioRoute] isolated route error:", error, info.componentStack);
  }

  override render(): ReactNode {
    if (this.state.error !== null) {
      return (
        <div
          className="flex h-full min-h-[50vh] w-full flex-col items-center justify-center gap-3 bg-canvas px-6 py-16 text-center"
          data-testid="studio-route-error-card"
        >
          <h2 className="max-w-md text-balance text-[18px] font-semibold leading-7 text-ink-primary">
            Cette vue a rencontré une erreur inattendue.
          </h2>
          <p className="font-data max-w-lg break-all text-[12px] leading-4 text-ink-secondary">
            {this.state.error.message}
          </p>
          <p className="max-w-md text-[13px] leading-5 text-ink-secondary">
            La barre d&apos;outils et votre projet enregistré en local (IndexedDB) restent intacts.
          </p>
          <div className="mt-2 flex flex-wrap items-center justify-center gap-2">
            <Button
              type="button"
              variant="primary"
              size="sm"
              onClick={() => {
                void import("@/state/projectStore").then(({ rehydrateProject }) =>
                  rehydrateProject(),
                );
                this.setState({ error: null });
              }}
            >
              Réessayer cette vue
            </Button>
            <Button type="button" variant="secondary" size="sm" onClick={this.props.onReportBug}>
              Signaler avec replay (.rdm-bug.json)
            </Button>
          </div>
        </div>
      );
    }
    return this.props.children;
  }
}

function StudioLayout() {
  const pathname = useLocation().pathname;
  const matches = useMatches();
  const { t } = useLingui();
  const steps = getStudioSteps();
  const translateStepShort = (raw: string): string => {
    switch (raw) {
      case "Géométrie":
        return t`Géométrie`;
      case "Liaisons":
        return t`Liaisons`;
      case "Charges":
        return t`Charges`;
      case "Résultats":
        return t`Résultats`;
      case "Rapport":
        return t`Rapport`;
      default:
        return raw;
    }
  };
  const translateStepFull = (raw: string): string => {
    switch (raw) {
      case "Géométrie & Profilés":
        return t`Géométrie & Profilés`;
      case "Liaisons (RDM 7)":
        return t`Liaisons (RDM 7)`;
      case "Charges & Combinaisons":
        return t`Charges & Combinaisons`;
      case "Calcul 3D & Eurocode 3":
        return t`Calcul 3D & Eurocode 3`;
      case "Rapport":
        return t`Rapport`;
      default:
        return raw;
    }
  };
  const project = useProjectStore((s) => s.project);
  const [galleryOpen, setGalleryOpen] = useState(false);
  const [hoveredStep, setHoveredStep] = useState<string | null>(null);
  const nodeCount = project.structure.nodes.length;
  const beamCount = project.structure.beams.length;
  const isMobile = useMediaQuery("(max-width: 767px)");
  const [validationOpen, setValidationOpen] = useState(false);
  // M13.1/M13.3: the Nouveautés + 2D FEM studio modals live at the shell
  // level so the header trigger and the ⌘K palette reach them anywhere.
  const [whatsNewOpen, setWhatsNewOpen] = useState(false);
  const [fem2dOpen, setFem2dOpen] = useState(false);
  const [climaticOpen, setClimaticOpen] = useState(false);
  // M16.15–M16.45: the new analysis/review/share modals live at the shell
  // level too (⌘K palette + header triggers reach them from every step).
  const [dynamicsOpen, setDynamicsOpen] = useState(false);
  const [footingOpen, setFootingOpen] = useState(false);
  const [foundationOpen, setFoundationOpen] = useState(false);
  const [reviewOpen, setReviewOpen] = useState(false);
  const [shareOpen, setShareOpen] = useState(false);
  const [feedbackOpen, setFeedbackOpen] = useState(false);
  useEffect(() => {
    startSessionRecorder();
    startFlightRecorder();
    startBetaTelemetryRelay();
    void clearCrashGuard();
  }, []);
  // M24: the « Retour BET » badge lights up once a solver fault or console
  // error landed in the flight-recorder timeline (2 s poll, no re-render
  // of the stage).
  const [betFaultSeen, setBetFaultSeen] = useState(false);
  useEffect(() => {
    const poll = setInterval(() => {
      setBetFaultSeen(hasSessionFault());
    }, 2000);
    return () => clearInterval(poll);
  }, []);
  const prevPathRef = useRef<string | null>(null);
  const dwellStartRef = useRef<number>(0);
  useEffect(() => {
    void trackProductEvent("studio_opened");
    dwellStartRef.current = Date.now();
    prevPathRef.current = window.location.pathname;
  }, []);
  useEffect(() => {
    const step = steps.find((s) => s.path === pathname);
    if (step === undefined || prevPathRef.current === null) return;
    const dwellMs = Date.now() - dwellStartRef.current;
    void trackProductEvent("step_dwell", { step: step.stepOrder, dwell_ms: dwellMs });
    dwellStartRef.current = Date.now();
    prevPathRef.current = pathname;
  }, [pathname]);
  // v2.1.1: the ⌘K palette opens the Validation modal and the project
  // gallery through window events (the header owns both modals).
  useEffect(() => {
    const openValidation = () => setValidationOpen(true);
    const openGallery = () => setGalleryOpen(true);
    const openWhatsNew = () => setWhatsNewOpen(true);
    const openFem2d = () => setFem2dOpen(true);
    const openClimatic = () => setClimaticOpen(true);
    const openDynamics = () => setDynamicsOpen(true);
    const openFooting = () => setFootingOpen(true);
    const openFoundation = () => setFoundationOpen(true);
    const openReview = () => setReviewOpen(true);
    const openShare = () => setShareOpen(true);
    const openFeedback = () => setFeedbackOpen(true);
    window.addEventListener("rdm-open-validation", openValidation);
    window.addEventListener("rdm-open-gallery", openGallery);
    window.addEventListener("rdm-open-whats-new", openWhatsNew);
    window.addEventListener("rdm-open-fem2d-studio", openFem2d);
    window.addEventListener("rdm-open-climatic-loads", openClimatic);
    window.addEventListener("rdm-open-dynamics", openDynamics);
    window.addEventListener("rdm-open-footing-studio", openFooting);
    window.addEventListener("rdm-open-foundation-table", openFoundation);
    window.addEventListener("rdm-open-review", openReview);
    window.addEventListener("rdm-open-share", openShare);
    window.addEventListener("rdm-open-feedback", openFeedback);
    return () => {
      window.removeEventListener("rdm-open-validation", openValidation);
      window.removeEventListener("rdm-open-gallery", openGallery);
      window.removeEventListener("rdm-open-whats-new", openWhatsNew);
      window.removeEventListener("rdm-open-fem2d-studio", openFem2d);
      window.removeEventListener("rdm-open-climatic-loads", openClimatic);
      window.removeEventListener("rdm-open-dynamics", openDynamics);
      window.removeEventListener("rdm-open-footing-studio", openFooting);
      window.removeEventListener("rdm-open-foundation-table", openFoundation);
      window.removeEventListener("rdm-open-review", openReview);
      window.removeEventListener("rdm-open-share", openShare);
      window.removeEventListener("rdm-open-feedback", openFeedback);
    };
  }, []);
  // M16: Alt-based openers (the centralized `useAppHotkeys` layer is not
  // extended here on purpose — these five live with their shell modals).
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!event.altKey || event.ctrlKey || event.metaKey) return;
      const map: Record<string, () => void> = {
        d: () => setDynamicsOpen(true),
        f: () => setFootingOpen(true),
        b: () => setFoundationOpen(true),
        m: () => setReviewOpen(true),
        l: () => setShareOpen(true),
      };
      const open = map[event.key.toLowerCase()];
      if (open !== undefined) {
        event.preventDefault();
        open();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  // The stage renders only while the active leaf route declares
  // `stageVisible` in its staticData (report → false).
  const stageVisible = matches.at(-1)?.staticData.stageVisible === true;
  void stageVisible;
  const isTauriDesktop = isTauri();

  return (
    <div className="flex h-[100dvh] flex-col overflow-hidden">
      {/* v2.1.2 — the redesigned 48px header: no `overflow-hidden` on the
          header itself (the portal Settings popover can never clip); every
          zone shrinks via min-w-0 / truncate, and the uniform h-7 (28px)
          controls sit between grouped vertical hairlines. Zero overflow
          verified at 1440×900, 860×900 and 390×844. */}
      <header
        data-tauri-drag-region={isTauriDesktop ? "" : undefined}
        className={`relative z-40 flex h-12 shrink-0 items-center justify-between gap-2 border-b border-hairline bg-panel/95 backdrop-blur-xs pr-2 sm:gap-3 sm:pr-3 ${isTauriDesktop ? "pl-[78px] sm:pl-[82px]" : "pl-3 sm:pl-4"}`}
      >
        {/* Left zone: brand + inline project pill + live model telemetry. */}
        <div className="flex min-w-0 shrink items-center gap-1.5">
          <Link
            to="/geometry"
            id="rdm-logo"
            className="flex shrink-0 items-center gap-1.5 rounded-md px-1 py-0.5 text-accent transition-opacity hover:opacity-90"
          >
            <BrandMark size="sm" wordmarkClassName="hidden xl:inline" />
          </Link>
          {/* The gallery trigger stays a DIRECT sibling of #rdm-logo (the
              `#rdm-logo ~ button` selector contract). */}
          <Tooltip label={<Trans>Galerie de projets</Trans>} side="bottom">
            <button
              type="button"
              aria-label="Galerie de projets"
              title="Galerie de projets"
              className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md border border-transparent text-ink-muted transition-colors hover:border-hairline hover:bg-canvas hover:text-accent"
              onClick={() => setGalleryOpen(true)}
            >
              <ChevronDown size={14} strokeWidth={1.6} aria-hidden />
            </button>
          </Tooltip>
          <div className="flex min-w-0 items-center gap-1.5 rounded-md border border-hairline bg-canvas/70 px-1.5 py-0.5">
            <ProjectTitle name={project.name} />
            <span className="font-data hidden shrink-0 rounded bg-panel px-1.5 py-0.5 text-[10px] text-ink-muted ring-1 ring-hairline 2xl:inline">
              {nodeCount}N · {beamCount}B
            </span>
          </div>
        </div>
        {/* Center zone: refined Swiss Metrology workflow rail with kinetic hover SVGs & floating cobalt hairline. */}
        <nav
          id="rdm-steps"
          className="mx-auto hidden h-full min-w-0 shrink items-stretch gap-1 lg:gap-2 xl:gap-3 md:flex"
          aria-label="workflow"
        >
          <WorkflowStepLinks
            steps={steps}
            pathname={pathname}
            engagedStep={hoveredStep}
            onEngageStep={setHoveredStep}
            translateShort={translateStepShort}
            translateFull={translateStepFull}
            variant="header"
          />
        </nav>
        {/* Right zone: uniform h-7 action groups separated by vertical hairlines. */}
        <div className="relative z-10 ml-auto flex shrink-0 items-center gap-1 bg-panel/95 pl-1.5 md:ml-0">
          <OfflinePill />
          <SettingsPopover />
          <HeaderActionsDropdown
            betFaultSeen={betFaultSeen}
            onOpenWhatsNew={() => setWhatsNewOpen(true)}
            onOpenValidation={() => setValidationOpen(true)}
            onOpenFeedback={() => setFeedbackOpen(true)}
          />
          <div className="hidden items-center gap-1 xl:flex">
            <button
              type="button"
              id="rdm-cmdk"
              className="font-data relative flex h-7 shrink-0 items-center gap-1 rounded-md border border-hairline bg-canvas/75 px-2 text-[11px] font-medium text-ink-secondary transition-colors hover:border-hairline-strong hover:bg-panel hover:text-ink-primary"
              onClick={() => window.dispatchEvent(new Event("rdm-open-palette"))}
            >
              ⌘K
              <KeycapHint label="⌘K" />
            </button>
            <WhatsNewTrigger onOpen={() => setWhatsNewOpen(true)} />
            <span className="h-5 w-px bg-hairline" aria-hidden />
            <button
              type="button"
              onClick={() => setValidationOpen(true)}
              aria-label="Validation — 49 benchmarks analytiques"
              title="Validation — 49 benchmarks analytiques"
              className="flex h-7 shrink-0 items-center justify-center gap-1.5 rounded-md border border-pass-border/80 bg-pass-bg/60 px-2 text-[11.5px] font-medium text-pass-text transition-colors hover:bg-pass-bg"
            >
              <BadgeCheck size={14} strokeWidth={1.6} className="text-pass-text" aria-hidden />
              <span className="hidden 2xl:inline font-data">49 / 49</span>
            </button>
            <Tooltip
              label={<Trans>Signaler un bug, un écart RDM7 ou une idée</Trans>}
              side="bottom"
            >
              <button
                type="button"
                data-testid={TEST_IDS.feedbackBetTrigger}
                aria-label={t`Retour`}
                className="flex h-7 shrink-0 items-center gap-1.5 rounded-sm border border-hairline bg-panel px-2 text-[12px] font-medium text-ink-secondary transition-colors hover:bg-panel-subtle hover:text-ink-primary"
                onClick={() => setFeedbackOpen(true)}
              >
                <MessageSquarePlus size={14} strokeWidth={1.5} aria-hidden />
                <span>
                  <Trans>Retour</Trans>
                </span>
                {betFaultSeen ? (
                  <span className="size-1.5 rounded-full bg-amber-500" aria-hidden />
                ) : null}
              </button>
            </Tooltip>
            <Tooltip label={<Trans>Visite guidée illustrée</Trans>} side="bottom">
              <button
                type="button"
                aria-label="Visite guidée illustrée"
                className="flex h-7 w-7 shrink-0 items-center justify-center rounded-sm border border-hairline bg-panel text-ink-secondary hover:bg-panel-subtle hover:text-ink-primary"
                onClick={() => window.dispatchEvent(new Event("rdm-start-tour"))}
              >
                <Compass size={14} strokeWidth={1.6} aria-hidden />
              </button>
            </Tooltip>
          </div>
        </div>
      </header>
      <BetaFeedbackBar />
      {validationOpen ? <ValidationModal onClose={() => setValidationOpen(false)} /> : null}
      {feedbackOpen ? (
        <FeedbackModal open={feedbackOpen} onClose={() => setFeedbackOpen(false)} />
      ) : null}
      {whatsNewOpen ? <WhatsNewModal onClose={() => setWhatsNewOpen(false)} /> : null}
      {fem2dOpen ? (
        <Suspense fallback={null}>
          <Fem2dStudioModal onClose={() => setFem2dOpen(false)} />
        </Suspense>
      ) : null}
      {climaticOpen ? (
        <Suspense fallback={null}>
          <ClimaticLoadsModal onClose={() => setClimaticOpen(false)} />
        </Suspense>
      ) : null}
      {dynamicsOpen ? (
        <Suspense fallback={null}>
          <DynamicsLensModal open onClose={() => setDynamicsOpen(false)} />
        </Suspense>
      ) : null}
      {footingOpen ? (
        <Suspense fallback={null}>
          <FootingStudioModal open onClose={() => setFootingOpen(false)} />
        </Suspense>
      ) : null}
      {foundationOpen ? (
        <Suspense fallback={null}>
          <FoundationTablePanel open onClose={() => setFoundationOpen(false)} />
        </Suspense>
      ) : null}
      {reviewOpen ? (
        <Suspense fallback={null}>
          <ReviewPanel open onClose={() => setReviewOpen(false)} />
        </Suspense>
      ) : null}
      {shareOpen ? (
        <Suspense fallback={null}>
          <ShareSnapshotModal open onClose={() => setShareOpen(false)} />
        </Suspense>
      ) : null}
      {/* Locked workstation shell — on md+ the main region NEVER page-
          scrolls (each route manages its own panes); on phones the stacked
          routes may scroll under the fixed tab bar. */}
      <main className="min-h-0 flex-1 overflow-hidden pb-14 md:pb-0">
        <StudioOutletErrorBoundary
          resetKey={location.pathname}
          onReportBug={() => setFeedbackOpen(true)}
        >
          <Outlet />
        </StudioOutletErrorBoundary>
      </main>
      {/* The ONE persistent 3D stage: mounted once per studio session, it
          overlays the active route's registered slot pane on Steps 1–4 and
          never remounts — orbit/zoom/pan survive navigation. */}
      <PersistentStage />
      {/* Thumb-friendly bottom tab bar, phones only (< 768 px). */}
      {isMobile ? (
        <nav
          className="fixed inset-x-0 bottom-0 z-40 flex h-14 items-stretch border-t border-hairline bg-panel"
          aria-label="workflow mobile"
        >
          <WorkflowStepLinks
            steps={steps}
            pathname={pathname}
            engagedStep={hoveredStep}
            onEngageStep={setHoveredStep}
            translateShort={translateStepShort}
            translateFull={translateStepFull}
            variant="mobile"
          />
        </nav>
      ) : null}
      <OnboardingTour />
      <ProjectGalleryModal
        open={galleryOpen}
        onClose={() => setGalleryOpen(false)}
        // The gallery importer shares the ONE unified file path, so
        // .dxf / .step / .igs imports behave exactly like drag-and-drop.
        onImportFile={(file) => {
          void openProjectOrCadFile(file);
        }}
      />
    </div>
  );
}
