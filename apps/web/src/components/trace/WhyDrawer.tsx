import { Suspense, useEffect, useState, type ReactElement } from "react";
import { useLingui } from "@lingui/react/macro";
import { FileSearch } from "lucide-react";
import { StudioModal, StatusBadge } from "@rdm-studio/ui/interior";
import {
  feaClient,
  type GraphDto,
  type SourceRefDto,
  type TraceNodeDto,
} from "@/wasmBridge/workerClient";
import { useProjectStore } from "@/state/projectStore";

/**
 * M20.10 — the "Why?" explorer drawer (M20.11 formula rendering): clicking
 * any check ratio or result value opens the COMPLETE transitive chain of
 * that number — check → formula (KaTeX MathML from the shared AST
 * LaTeX) → substituted values → inputs → Eurocode clause → source pack
 * (draft badge) — all resolved by the ENGINE graph (`trace_why_chain`),
 * never recomputed in the web layer. Keyboard path: the ratio triggers are
 * focusable buttons (Tab + Enter); Escape closes the drawer.
 */

/** What the user clicked: the owning member (or null = global scope). */
export interface WhyTarget {
  /** Beam index in `structure.beams` (null = actions / global check). */
  beamIndex: number | null;
  /** Display id of the member (`P7`). */
  beamId: number | null;
  /** The check label exactly as rendered in the rail / table. */
  checkName: string;
  /** The clicked ratio (η) — used as the fallback matcher. */
  ratio: number;
}

/** Lazy-loaded KaTeX (the ~340 kB bundle loads on first drawer open). */
async function loadKatex(): Promise<typeof import("katex")> {
  const [module] = await Promise.all([import("katex"), import("katex/dist/katex.min.css")]);
  return module;
}

function DraftBadge({ source }: { source: SourceRefDto }): ReactElement {
  const { t } = useLingui();
  return (
    <span className="font-data inline-flex items-center gap-1 rounded-xs border border-hairline bg-panel-subtle px-1.5 py-0.5 text-[10px] text-ink-secondary">
      {source.pack} · {source.version}
      {source.draft ? (
        <span className="bg-warn-bg text-warn-text rounded-xs px-1 font-semibold">
          {t`brouillon`}
        </span>
      ) : null}
    </span>
  );
}

/** Formats an engine number for the drawer readouts (fr decimal comma). */
function fmt(value: number, digits = 3): string {
  return Number.isFinite(value) ? value.toFixed(digits).replace(".", ",") : "—";
}

function ChainNode({
  node,
  katex,
  isRoot,
}: {
  node: TraceNodeDto;
  katex: typeof import("katex") | null;
  isRoot: boolean;
}): ReactElement {
  const { t } = useLingui();
  return (
    <li
      className={`relative rounded-lg border p-3 ${
        isRoot ? "border-accent-ring bg-accent-tint/40" : "border-hairline bg-panel"
      }`}
      data-testid={`why-node-${node.kind}`}
    >
      <div className="flex items-center justify-between gap-2">
        <span className="font-data text-[10px] tracking-wide text-ink-muted uppercase">
          {node.kind === "check"
            ? t`Vérification`
            : node.kind === "formula"
              ? t`Formule`
              : node.kind === "value"
                ? t`Grandeur`
                : node.kind === "input"
                  ? t`Donnée d'entrée`
                  : t`Clause normative`}
        </span>
        {node.kind === "check" ? (
          <StatusBadge tone={node.passed ? "pass" : "fail"} mono>
            {`η = ${fmt(node.eta)} ${node.unit}`}
          </StatusBadge>
        ) : null}
      </div>
      {node.kind === "check" ? (
        <>
          <p className="mt-1 text-[13px] font-semibold text-ink-primary">{node.label}</p>
          <p className="font-data mt-0.5 text-[11px] text-ink-secondary">
            {`η = Ed / Rd ≤ ${fmt(node.limit)} — ${node.key}`}
          </p>
        </>
      ) : null}
      {node.kind === "formula" ? (
        <>
          {katex !== null ? (
            <div
              className="mt-1 overflow-x-auto overflow-y-hidden py-1"
              dangerouslySetInnerHTML={{
                __html: katex.renderToString(node.latex, {
                  throwOnError: false,
                  output: "mathml",
                  trust: false,
                  strict: false,
                }),
              }}
            />
          ) : (
            <code className="mt-1 block text-[12px]">{node.latex}</code>
          )}
          <p className="font-data mt-1 text-[11px] text-ink-secondary">{node.substituted}</p>
        </>
      ) : null}
      {node.kind === "value" || node.kind === "input" ? (
        <div className="mt-1 flex items-baseline justify-between gap-2">
          <p className="text-[12px] font-medium text-ink-primary">{node.label}</p>
          <p className="font-data text-[12px] [font-variant-numeric:tabular-nums]">
            {fmt(node.value, 4)} {node.unit !== "-" ? node.unit : ""}
          </p>
        </div>
      ) : null}
      {node.kind === "clause" ? (
        <>
          <p className="font-data mt-1 text-[12px] font-semibold text-accent">{node.reference}</p>
          <p className="text-[12px] text-ink-secondary">{node.title}</p>
          <div className="mt-1">
            <DraftBadge source={node.source} />
          </div>
        </>
      ) : null}
      {node.kind === "input" ? (
        <div className="mt-1">
          <DraftBadge source={node.source} />
        </div>
      ) : null}
    </li>
  );
}

/**
 * The drawer itself: mounts globally in the results + report routes;
 * `openWhy(target)` (window event `rdm-open-why`) or the local `target`
 * prop triggers a fetch of the member graph + the transitive chain.
 */
export function WhyDrawer({
  target,
  onClose,
}: {
  target: WhyTarget | null;
  onClose: () => void;
}): ReactElement {
  const { t } = useLingui();
  const project = useProjectStore((s) => s.project);
  const [katex, setKatex] = useState<typeof import("katex") | null>(null);
  const [graph, setGraph] = useState<GraphDto | null>(null);
  const [chain, setChain] = useState<TraceNodeDto[] | null>(null);
  const [fault, setFault] = useState<string | null>(null);

  useEffect(() => {
    if (target === null) return;
    let cancelled = false;
    setGraph(null);
    setChain(null);
    setFault(null);
    void loadKatex().then((module) => {
      if (!cancelled) setKatex(module);
    });
    void (async () => {
      try {
        const normalizeGraph = (raw: unknown): GraphDto => {
          const parsed = (typeof raw === "string" ? JSON.parse(raw) : raw) as GraphDto & {
            nodes: Record<string, TraceNodeDto> | Map<string, TraceNodeDto>;
          };
          const nodesRecord =
            parsed.nodes instanceof Map
              ? Object.fromEntries(parsed.nodes.entries())
              : parsed.nodes;
          return { ...parsed, nodes: nodesRecord };
        };
        let memberGraph = normalizeGraph(
          target.beamIndex !== null && target.beamIndex >= 0
            ? await feaClient.traceMemberGraph(project, target.beamIndex)
            : await feaClient.traceGraph(project),
        );
        if (memberGraph.roots.length === 0) {
          memberGraph = normalizeGraph(await feaClient.traceGraph(project));
        }
        if (cancelled) return;
        setGraph(memberGraph);
        // Resolve the clicked check: exact label match first, then η
        // proximity, else the first root (all ENGINE ids — no guessing).
        const roots = memberGraph.roots
          .map((id) => memberGraph.nodes[id])
          .filter((n): n is TraceNodeDto & { kind: "check" } => n?.kind === "check");
        const byLabel = roots.find((n) => n.label === target.checkName);
        const byEta = roots.find((n) => Math.abs(n.eta - target.ratio) < 1e-9);
        const chosen = byLabel ?? byEta ?? roots[0];
        if (chosen === undefined) {
          setFault(t`Aucune vérification tracée pour cette sélection.`);
          return;
        }
        const whyChain = await feaClient.traceWhyChain(JSON.stringify(memberGraph), chosen.id);
        if (!cancelled) setChain(whyChain);
      } catch (error) {
        if (!cancelled) setFault(String(error));
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [target, project, t]);

  // M20.10 keyboard path: Escape closes the drawer from anywhere.
  useEffect(() => {
    if (target === null) return undefined;
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [target, onClose]);

  return (
    <StudioModal
      open={target !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      title={
        target?.beamId !== null && target?.beamId !== undefined
          ? `Pourquoi ? — P${target.beamId}`
          : t`Pourquoi ?`
      }
      subtitle={t`Traçabilité complète du nombre cliqué (graphe de calcul)`}
      icon={<FileSearch size={16} strokeWidth={1.5} aria-hidden />}
      normBadge="EN 1993-1-1"
      size="sm"
      testId="why-drawer"
    >
      <Suspense fallback={null}>
        {fault !== null ? (
          <p className="rounded-md border border-warn-border bg-warn-bg/40 p-3 text-[12px] text-warn-text">
            {fault}
          </p>
        ) : null}
        {chain === null && fault === null ? (
          <p className="font-data p-3 text-[12px] text-ink-muted" data-testid="why-loading">
            {t`Résolution du graphe de calcul…`}
          </p>
        ) : null}
        {chain !== null && graph !== null ? (
          <div>
            <p className="font-data mb-2 text-[10.5px] text-ink-muted">
              {`SHA-256 ${graph.meta.model_hash.slice(0, 16)}… · ${chain.length} ${t`nœuds`}`}
            </p>
            <ol className="space-y-2" data-testid="why-chain">
              {chain.map((node, index) => (
                <ChainNode key={node.id} node={node} katex={katex} isRoot={index === 0} />
              ))}
            </ol>
          </div>
        ) : null}
      </Suspense>
    </StudioModal>
  );
}

/** Window-event opener shared by the results rail and the report sheet. */
export function openWhyDrawer(target: WhyTarget): void {
  window.dispatchEvent(new CustomEvent<WhyTarget>("rdm-open-why", { detail: target }));
}

/** Mounts the drawer and wires the global `rdm-open-why` event. */
export function WhyDrawerHost(): ReactElement {
  const [target, setTarget] = useState<WhyTarget | null>(null);
  useEffect(() => {
    const onOpen = (event: Event): void => {
      setTarget((event as CustomEvent<WhyTarget>).detail);
    };
    window.addEventListener("rdm-open-why", onOpen);
    return () => {
      window.removeEventListener("rdm-open-why", onOpen);
    };
  }, []);
  return <WhyDrawer target={target} onClose={() => setTarget(null)} />;
}
