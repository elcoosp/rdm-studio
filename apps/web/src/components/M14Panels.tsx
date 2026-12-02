/**
 * M14.2 + M14.3 — Step 4 advanced rail additions: the EN 1993-1-1 §5.2.2
 * auto-buckling action (`αcr`, sway badge, 1-click `(ky, kz)` assignment)
 * and the EN 1998-1 plastic-hinge pushover sub-panel (uPlot capacity
 * curve + hinge formation table). Strict SI across the worker boundary;
 * display conversions (kN, cm) stay here.
 */
import { useEffect, useMemo, useRef, useState } from "react";
import { formatNumber } from "@rdm-studio/ui";
import type { ReactElement } from "react";
import { Trans } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import uPlot from "uplot";
import "uplot/dist/uPlot.min.css";
import { useProjectStore } from "@/state/projectStore";
import { feaClient, type AutoBucklingReport, type PushoverReport } from "@/wasmBridge/workerClient";
import { toast } from "sonner";

const fmt = (v: number, digits = 2): string => formatNumber(v, digits).replace(".", ",");

/** EN 1993-1-1 §5.2.2 auto-buckling card. */
export function AutoBucklingCard(): ReactElement {
  const project = useProjectStore((st) => st.project);
  const loadProject = useProjectStore((st) => st.loadProject);
  const [report, setReport] = useState<AutoBucklingReport | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let cancelled = false;
    void feaClient
      .autoBucklingLengths(project)
      .then((r) => {
        if (!cancelled) setReport(r);
      })
      .catch(() => {
        if (!cancelled) setReport(null);
      });
    return () => {
      cancelled = true;
    };
  }, [project]);

  const applyFactors = (): void => {
    if (report === null) return;
    const beams = project.structure.beams.map((beam) => {
      const match = report.columns.find((c) => c.beam_id === beam.id);
      if (match === undefined || match.k_y === 0) return beam;
      return { ...beam, k_buckling_y: match.k_y, k_buckling_z: match.k_z };
    });
    loadProject({ ...project, structure: { ...project.structure, beams } });
    void toast.success("Facteurs de longueur de flambement appliqués", {
      description: "EN 1993-1-1 §5.2.2 — (ky, kz) des poteaux",
    });
  };

  return (
    <div className="rounded-lg border border-hairline p-2" data-testid="auto-buckling-card">
      <div className="mb-1.5 flex items-center justify-between gap-2">
        <p className="text-xs font-semibold">
          <Trans>Auto-flambement EC3 (α_cr)</Trans>
        </p>
        {report !== null ? (
          <span
            className={`rounded-xs border px-1.5 py-0.5 text-[11px] font-semibold ${
              report.sway
                ? "border-fea-warn/50 bg-fea-warn/10 text-ink-primary"
                : "border-pass/40 bg-pass/10 text-pass-text"
            }`}
            data-testid="sway-badge"
          >
            {report.sway ? t`Voilement de portique (αcr < 10)` : t`Non-sway (αcr ≥ 10)`}
          </span>
        ) : null}
      </div>
      {report !== null ? (
        <>
          <p className="font-data mb-1.5 text-[11px] text-ink-secondary">
            α<sub>cr</sub> = <span data-testid="alpha-cr-value">{fmt(report.alpha_cr)}</span>
          </p>
          <table className="w-full font-mono text-[11px]">
            <thead className="sticky top-0 z-10 border-b border-hairline bg-panel text-left text-ink-muted">
              <tr>
                <th className="py-0.5 pr-2">
                  <Trans>Poteau</Trans>
                </th>
                <th className="py-0.5 pr-2">NEd</th>
                <th className="py-0.5 pr-2">ky</th>
                <th className="py-0.5 pr-2">kz</th>
                <th className="py-0.5 pr-2">η1</th>
                <th className="py-0.5 pr-2">η2</th>
              </tr>
            </thead>
            <tbody data-testid="auto-buckling-columns">
              {report.columns.map((c) => (
                <tr key={c.beam_id} className="border-t border-hairline">
                  <td className="py-0.5 pr-2">P{c.beam_id}</td>
                  <td className="py-0.5 pr-2">{fmt(c.n_ed / 1000, 1)} kN</td>
                  <td className="py-0.5 pr-2">{c.k_y === 0 ? "—" : fmt(c.k_y)}</td>
                  <td className="py-0.5 pr-2">{c.k_z === 0 ? "—" : fmt(c.k_z)}</td>
                  <td className="py-0.5 pr-2">{fmt(c.eta1)}</td>
                  <td className="py-0.5 pr-2">{fmt(c.eta2)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <button
            type="button"
            className="mt-2 w-full rounded-sm bg-accent px-3 py-1.5 text-xs font-semibold text-white hover:bg-accent/90"
            data-testid="auto-buckling-btn"
            disabled={busy}
            onClick={() => {
              setBusy(true);
              applyFactors();
              setBusy(false);
            }}
          >
            <Trans>Appliquer (ky, kz) aux poteaux (1 clic)</Trans>
          </button>
        </>
      ) : (
        <p className="text-[11px] text-ink-muted">
          <Trans>Modèle indisponible — vérifiez les appuis.</Trans>
        </p>
      )}
    </div>
  );
}

/** EN 1998-1 plastic-hinge pushover sub-panel with a uPlot capacity curve. */
export function PushoverPanel(): ReactElement {
  const project = useProjectStore((st) => st.project);
  const [report, setReport] = useState<PushoverReport | null>(null);
  const hostRef = useRef<HTMLDivElement | null>(null);
  const plotRef = useRef<uPlot | null>(null);

  useEffect(() => {
    let cancelled = false;
    void feaClient
      .pushoverAnalysis(project, {})
      .then((r) => {
        if (!cancelled) setReport(r);
      })
      .catch(() => {
        if (!cancelled) setReport(null);
      });
    return () => {
      cancelled = true;
    };
  }, [project]);

  useEffect(() => {
    const host = hostRef.current;
    if (host === null || report === null || report.points.length < 2) {
      return;
    }
    const width = Math.max(220, host.clientWidth);
    const opts: uPlot.Options = {
      width,
      height: 168,
      scales: { x: { time: false } },
      legend: { show: false },
      axes: [
        {
          label: "δ (cm)",
          font: "11px Inter, sans-serif",
          labelFont: "11px Inter, sans-serif",
          values: (_u: uPlot, ticks: number[]) => ticks.map((v) => formatNumber(v, 1)),
        },
        {
          label: "Vb (kN)",
          size: 56,
          font: "11px Inter, sans-serif",
          labelFont: "11px Inter, sans-serif",
          values: (_u: uPlot, ticks: number[]) => ticks.map((v) => formatNumber(v, 0)),
        },
      ],
      series: [
        { label: "δ (cm)" },
        {
          label: t`Vb (kN)`,
          stroke: "#1D4ED8",
          fill: "rgba(29,78,216,0.12)",
          width: 1.75,
          points: { show: true, size: 4 },
        },
      ],
    };
    const points = [...report.points].sort((a, b) => a.displacement_m - b.displacement_m);
    const data: [Float64Array, Float64Array] = [
      Float64Array.from(points.map((pt) => pt.displacement_m * 100)),
      Float64Array.from(points.map((pt) => pt.base_shear_n / 1000)),
    ];
    const plot = new uPlot(opts, data, host);
    plotRef.current = plot;
    return () => {
      plot.destroy();
      plotRef.current = null;
    };
  }, [report]);

  const collapseLabel: string | null = useMemo(
    () => (report !== null && report.collapse_lambda !== null ? fmt(report.collapse_lambda) : null),
    [report],
  );

  return (
    <div className="rounded-lg border border-hairline p-2" data-testid="pushover-panel">
      <div className="mb-1.5 flex items-center justify-between gap-2">
        <p className="text-xs font-semibold">
          <Trans>Pushover plastique (EN 1998-1)</Trans>
        </p>
        {collapseLabel !== null ? (
          <span
            className="rounded-xs border border-fea-warn/50 bg-fea-warn/10 px-1.5 py-0.5 text-[11px]"
            data-testid="pushover-collapse"
          >
            <Trans> Mécanisme à λ = {collapseLabel}</Trans>
          </span>
        ) : null}
      </div>
      {report === null ? (
        <p className="text-[11px] text-ink-muted">
          <Trans>Analyse en cours…</Trans>
        </p>
      ) : (
        <>
          {/* The uPlot canvas mounts only for a real capacity curve
              (points ≥ 2); below that the host keeps a visible canvas
              fallback so the panel never renders an empty plot box. */}
          <div ref={hostRef} data-testid="pushover-plot" className="mb-2 w-full overflow-hidden">
            {report.points.length < 2 ? (
              <canvas
                data-testid="pushover-plot-canvas"
                width={240}
                height={168}
                className="h-[168px] w-full"
              />
            ) : null}
          </div>
          <div className="overflow-x-auto">
            <table className="w-full font-mono text-[11px]">
              <thead className="sticky top-0 z-10 border-b border-hairline bg-panel text-left text-ink-muted">
                <tr>
                  <th className="py-0.5 pr-2">#</th>
                  <th className="py-0.5 pr-2">λ</th>
                  <th className="py-0.5 pr-2">
                    <Trans>Membre</Trans>
                  </th>
                  <th className="py-0.5 pr-2">
                    <Trans>Nœud</Trans>
                  </th>
                  <th className="py-0.5 pr-2">My/Mpl</th>
                  <th className="py-0.5 pr-2">Mz/Mpl</th>
                  <th className="py-0.5 pr-2">(N/Npl)²</th>
                </tr>
              </thead>
              <tbody data-testid="pushover-hinges">
                {report.hinges.map((h, i) => (
                  <tr key={`${h.beam_id}:${h.end}:${i}`} className="border-t border-hairline">
                    <td className="py-0.5 pr-2">{i + 1}</td>
                    <td className="py-0.5 pr-2">{fmt(h.lambda)}</td>
                    <td className="py-0.5 pr-2">P{h.beam_id}</td>
                    <td className="py-0.5 pr-2">N{h.node_id}</td>
                    <td className="py-0.5 pr-2">{fmt(h.demand_my)}</td>
                    <td className="py-0.5 pr-2">{fmt(h.demand_mz)}</td>
                    <td className="py-0.5 pr-2">{fmt(h.demand_n)}</td>
                  </tr>
                ))}
                {report.hinges.length === 0 ? (
                  <tr className="border-t border-hairline">
                    <td colSpan={7} className="py-1 text-ink-muted">
                      <Trans>Aucune rotule plastique avant λmax — capacité élastique.</Trans>
                    </td>
                  </tr>
                ) : null}
              </tbody>
            </table>
          </div>
        </>
      )}
    </div>
  );
}
