/**
 * M13.1 — `Nouveautés` modal (Swiss Metrology daylight dialog) + `driver.js`
 * spotlight tours. The release metadata comes from the GENERATED
 * `releaseMeta.generated.ts` (brand-studio sync) and the copy from the
 * Lingui-native `userChangelog.ts`; the pulsing cobalt dot follows the
 * `localStorage["rdm-whats-new-seen"] !== APP_VERSION` contract.
 */
import { useEffect, useMemo, useState } from "react";
import { driver } from "driver.js";
import "driver.js/dist/driver.css";
import { useNavigate } from "@tanstack/react-router";
import { Trans } from "@lingui/react/macro";
import { useLingui } from "@lingui/react";
import { t } from "@lingui/core/macro";
import { ArrowUpRight, Search, Sparkles, X } from "lucide-react";
import { DialogContent, DialogHeader, DialogRoot, DialogTitle } from "@rdm-studio/ui/primitives";
import { IconFrame, IconLoad, IconPlay, IconReport, IconResults, IconSupport } from "./icons";
import { trackProductEvent } from "@/lib/productTelemetry";
import {
  APP_VERSION,
  RELEASE_ORDER,
  USER_CHANGELOG,
  releaseMetaFor,
  type ReleaseVersion,
  type UserFeatureCard,
} from "../releases/userChangelog";

const SEEN_KEY = "rdm-whats-new-seen";

const ICONS = {
  frame: IconFrame,
  support: IconSupport,
  load: IconLoad,
  results: IconResults,
  report: IconReport,
  play: IconPlay,
} as const;

/** True while a fresh release has not been acknowledged in this browser. */
export function hasUnseenRelease(): boolean {
  return window.localStorage.getItem(SEEN_KEY) !== APP_VERSION;
}

/** Marks the current workspace version as seen (pulse dot off). */
export function markReleaseSeen(): void {
  window.localStorage.setItem(SEEN_KEY, APP_VERSION);
}

/** Waits until `selector` mounts in the DOM (studio routes render async). */
function waitForSelector(selector: string, timeoutMs = 1_800): Promise<Element | null> {
  return new Promise((resolve) => {
    const started = Date.now();
    const tick = () => {
      const found = document.querySelector(selector);
      if (found !== null) {
        resolve(found);
        return;
      }
      if (Date.now() - started > timeoutMs) {
        resolve(null);
        return;
      }
      window.requestAnimationFrame(tick);
    };
    tick();
  });
}

function FeatureCard({
  card,
  onOpen,
}: {
  card: UserFeatureCard;
  onOpen: (card: UserFeatureCard) => void;
}) {
  const { i18n } = useLingui();
  void i18n.locale;
  const Icon = ICONS[card.icon];
  return (
    <div
      data-testid="whats-new-card"
      className="relative flex flex-col gap-2 rounded-lg border border-hairline bg-panel p-3"
    >
      <div className="flex items-center gap-2">
        <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-sm border border-hairline bg-canvas text-accent">
          <Icon size={16} />
        </span>
        <span className="rounded-sm bg-accent-tint px-1.5 py-0.5 font-data text-[10px] font-medium text-accent">
          {i18n.t(card.step)}
        </span>
        <span className="ml-auto rounded-sm border border-hairline bg-canvas px-1.5 py-0.5 font-data text-[10px] text-ink-secondary">
          {card.standard}
        </span>
      </div>
      <h3 className="text-[13px] font-semibold text-ink-primary">{i18n.t(card.title)}</h3>
      <p className="line-clamp-2 text-[11.5px] leading-snug text-ink-secondary">
        {i18n.t(card.summary)}
      </p>
      <button
        type="button"
        data-testid="whats-new-cta"
        className="mt-auto inline-flex w-fit items-center gap-1 text-[12px] font-medium text-accent hover:underline"
        onClick={() => onOpen(card)}
      >
        <Trans>Voir dans l'interface →</Trans>
      </button>
    </div>
  );
}

export function WhatsNewModal({ onClose }: { onClose: () => void }) {
  const navigate = useNavigate();
  const { i18n } = useLingui();
  void i18n.locale;
  const [active, setActive] = useState<ReleaseVersion>(
    (RELEASE_ORDER[0] ?? "v2.6.0") as ReleaseVersion,
  );
  const [query, setQuery] = useState("");
  const hits = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return null;
    const out: Array<{ v: ReleaseVersion; c: UserFeatureCard }> = [];
    for (const v of RELEASE_ORDER)
      for (const c of USER_CHANGELOG[v].cards)
        if (
          [v, c.standard, i18n.t(c.step), i18n.t(c.title), i18n.t(c.summary)].some((x) =>
            x.toLowerCase().includes(q),
          )
        )
          out.push({ v, c });
    return out;
  }, [query, i18n]);
  const entry = USER_CHANGELOG[active];
  const meta = releaseMetaFor(active);
  const currentVersion = `v${APP_VERSION}`;

  useEffect(() => {
    markReleaseSeen();
    void trackProductEvent("whats_new_opened", { version: active });
  }, [active]);

  const openInInterface = (card: UserFeatureCard) => {
    onClose();
    void trackProductEvent("whats_new_cta", { version: active, route: card.stop.route });
    const runTour = async () => {
      await navigate({
        to: card.stop.route,
        search: (prev: Record<string, unknown>) => ({
          ...prev,
          ...card.stop.search,
        }),
      });
      if (card.stop.event !== undefined) {
        await new Promise((r) => window.requestAnimationFrame(r));
        window.dispatchEvent(new Event(card.stop.event));
      }
      if (card.stop.clickSelector !== undefined) {
        const triggerEl = await waitForSelector(card.stop.clickSelector, 2500);
        if (triggerEl instanceof HTMLElement) triggerEl.click();
      }
      const step1El = await waitForSelector(card.stop.selector, 3000);
      if (step1El === null) return;
      const step2El = await waitForSelector(card.stop.selector2, 1200);
      const [t1, t2] = card.tour;
      const steps = [
        {
          element: step1El,
          popover: { title: i18n.t(t1.title), description: i18n.t(t1.text) },
        },
        ...(step2El !== null
          ? [
              {
                element: step2El,
                popover: { title: i18n.t(t2.title), description: i18n.t(t2.text) },
              },
            ]
          : []),
      ];
      const resetLockedScroll = (): void => {
        if (window.scrollX !== 0 || window.scrollY !== 0) {
          window.scrollTo(0, 0);
        }
        if (document.documentElement.scrollTop !== 0) {
          document.documentElement.scrollTop = 0;
        }
        if (document.body.scrollTop !== 0) {
          document.body.scrollTop = 0;
        }
        for (const el of document.querySelectorAll<HTMLElement>("*")) {
          if (el.scrollTop !== 0 || el.scrollLeft !== 0) {
            const style = getComputedStyle(el);
            if (style.overflowY === "hidden" || style.overflowY === "clip") {
              el.scrollTop = 0;
            }
            if (style.overflowX === "hidden" || style.overflowX === "clip") {
              el.scrollLeft = 0;
            }
          }
        }
      };
      const onCaptureScroll = (ev: Event): void => {
        const target = ev.target;
        if (target === document || target === document.documentElement || target === document.body) {
          resetLockedScroll();
          return;
        }
        if (target instanceof HTMLElement) {
          const style = getComputedStyle(target);
          if (style.overflowY === "hidden" || style.overflowY === "clip") {
            target.scrollTop = 0;
          }
          if (style.overflowX === "hidden" || style.overflowX === "clip") {
            target.scrollLeft = 0;
          }
        }
      };
      document.addEventListener("scroll", onCaptureScroll, true);

      const driverInstance = driver({
        popoverClass: "driver-popover-rdm",
        showProgress: true,
        allowClose: true,
        smoothScroll: false,
        overlayOpacity: 0.55,
        nextBtnText: t`Suivant →`,
        prevBtnText: t`Précédent`,
        doneBtnText: t`Terminer`,
        progressText: `Étape {{current}} / {{total}}`,
        steps,
        onHighlightStarted: () => {
          requestAnimationFrame(resetLockedScroll);
        },
        onHighlighted: () => {
          resetLockedScroll();
        },
        onDestroyed: () => {
          document.removeEventListener("scroll", onCaptureScroll, true);
          resetLockedScroll();
        },
      });
      driverInstance.drive();
    };
    void runTour();
  };

  return (
    <DialogRoot open onOpenChange={(next) => (next ? undefined : onClose())}>
      <DialogContent
        className="flex max-h-[92dvh] w-[min(880px,95vw)] max-w-none flex-col gap-0 overflow-hidden rounded-lg border-hairline bg-panel p-0"
        data-testid="whats-new-modal"
      >
        <DialogHeader className="hidden">
          <DialogTitle>
            <Trans>Nouveautés</Trans>
          </DialogTitle>
        </DialogHeader>
        <div className="flex min-h-0 flex-1 flex-col overflow-y-auto md:h-[560px] md:max-h-[80dvh] md:flex-row md:overflow-hidden">
          {/* Left sidebar: version timeline + GitHub notes footer. */}
          <aside
            data-testid="whats-new-timeline"
            className="flex w-full flex-col border-b border-hairline bg-canvas/60 md:w-[210px] md:shrink-0 md:border-b-0 md:border-r"
          >
            <div className="flex items-center gap-2 px-4 pb-2 pt-4">
              <Sparkles size={16} strokeWidth={1.5} className="text-accent" aria-hidden />
              <span className="text-[13px] font-semibold text-ink-primary">
                <Trans>Nouveautés</Trans>
              </span>
            </div>
            <div className="px-3 pb-2">
              <div className="flex items-center gap-1.5 rounded-md border border-hairline bg-panel px-2 py-1 focus-within:border-accent">
                <Search size={12} className="shrink-0 text-ink-muted" />
                <input
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder={t`Rechercher…`}
                  className="min-w-0 flex-1 bg-transparent text-[11px] text-ink-primary placeholder:text-ink-muted focus:outline-none"
                />
              </div>
            </div>
            <div className="relative min-h-0 flex-1 overflow-y-auto px-2 py-1">
              {RELEASE_ORDER.map((version, index) => {
                const isActive = version === active;
                const meta = releaseMetaFor(version);
                const isCurrent = version === currentVersion;
                return (
                  <button
                    key={version}
                    type="button"
                    data-testid={`whats-new-version-${version}`}
                    className={`relative flex w-full flex-col items-start gap-0.5 rounded-md px-3 py-2 text-left transition-colors ${
                      isActive
                        ? "bg-accent-tint text-accent"
                        : "text-ink-secondary hover:bg-panel-subtle hover:text-ink-primary"
                    }`}
                    onClick={() => setActive(version)}
                  >
                    {index < RELEASE_ORDER.length - 1 ? (
                      <span
                        className="absolute left-[15px] top-6 h-[calc(100%-8px)] w-px bg-border-subtle"
                        aria-hidden
                      />
                    ) : null}
                    <span className="flex items-center gap-1.5 font-data text-[12px] font-medium">
                      <span
                        className={`h-1.5 w-1.5 rounded-full ${isActive ? "bg-accent" : "bg-ink-muted"}`}
                        aria-hidden
                      />
                      {version}
                      {isCurrent ? (
                        <span className="rounded-sm bg-accent px-1 py-px text-[9px] font-semibold text-white">
                          Actuelle
                        </span>
                      ) : null}
                    </span>
                    {meta !== null ? (
                      <span className="pl-3 font-data text-[10px] text-ink-muted">{meta.date}</span>
                    ) : null}
                  </button>
                );
              })}
            </div>
            <a
              href="https://github.com/elcoosp/rdm-studio/releases"
              target="_blank"
              rel="noreferrer"
              data-testid="whats-new-github"
              className="flex items-center gap-1.5 border-t border-hairline px-4 py-3 text-[12px] text-ink-secondary hover:text-accent"
            >
              <Trans>Notes GitHub ↗</Trans>
            </a>
          </aside>
          {/* Right pane: version hero + 2×2 feature cards. */}
          <div className="relative min-w-0 flex-1 overflow-y-auto">
            {meta?.illustrationPath !== null && meta?.illustrationPath !== undefined ? (
              <img
                src={meta.illustrationPath}
                alt=""
                aria-hidden
                data-testid="whats-new-illustration"
                className="pointer-events-none absolute bottom-2 right-3 z-0 h-36 w-44 object-contain opacity-30"
              />
            ) : null}
            <div className="flex items-start justify-between gap-2 px-5 pb-1 pt-4">
              <div className="min-w-0">
                <h2 className="truncate text-[15px] font-semibold text-ink-primary">
                  {i18n.t(entry.title)}
                </h2>
                {meta !== null ? (
                  <a
                    href={meta.githubReleaseUrl}
                    target="_blank"
                    rel="noreferrer"
                    data-testid="whats-new-release-pill"
                    className="font-data mt-1 inline-flex w-fit items-center gap-1 rounded-sm border border-hairline bg-canvas px-2 py-0.5 text-[11px] text-ink-secondary hover:border-accent-ring hover:text-accent"
                  >
                    {meta.version} · {meta.sha}
                    <ArrowUpRight size={12} strokeWidth={1.5} aria-hidden />
                  </a>
                ) : null}
              </div>
              <button
                type="button"
                aria-label={t`Fermer`}
                data-testid="whats-new-close"
                className="flex h-7 w-7 shrink-0 items-center justify-center rounded-sm text-ink-secondary hover:bg-panel-subtle hover:text-ink-primary"
                onClick={onClose}
              >
                <X size={16} strokeWidth={1.5} aria-hidden />
              </button>
            </div>
            <div className="grid grid-cols-1 gap-3 px-4 pb-5 pt-2 sm:grid-cols-2 sm:px-5">
              {(hits !== null ? hits.map((h) => h.c) : entry.cards).map((card) => (
                <FeatureCard key={card.standard} card={card} onOpen={openInInterface} />
              ))}
            </div>
          </div>
        </div>
      </DialogContent>
    </DialogRoot>
  );
}

/** Header trigger button (`data-testid="whats-new-trigger"`) with the
 * pulsing 6px Deep Cobalt dot while a release is unseen. */
export function WhatsNewTrigger({ onOpen }: { onOpen: () => void }) {
  const [unseen, setUnseen] = useState(hasUnseenRelease());
  useEffect(() => {
    const check = () => setUnseen(hasUnseenRelease());
    window.addEventListener("rdm-whats-new-seen-changed", check);
    return () => window.removeEventListener("rdm-whats-new-seen-changed", check);
  }, []);
  return (
    <button
      type="button"
      data-testid="whats-new-trigger"
      aria-label={t`Nouveautés de l'atelier`}
      title={t`Nouveautés de l'atelier`}
      className="relative flex h-7 w-7 shrink-0 items-center justify-center rounded-sm border border-hairline bg-panel text-ink-secondary hover:bg-panel-subtle hover:text-accent"
      onClick={onOpen}
    >
      <Sparkles size={14} strokeWidth={1.5} aria-hidden />
      {unseen ? (
        <span
          data-testid="whats-new-dot"
          className="absolute -right-0.5 -top-0.5 h-1.5 w-1.5 animate-pulse rounded-full bg-accent"
          aria-hidden
        />
      ) : null}
    </button>
  );
}
