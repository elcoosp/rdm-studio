import { useEffect, useMemo, useState } from "react";
import type { ReactElement } from "react";
import { Trans } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import { CopyButton, StatusBadge } from "@rdm-studio/ui/interior";
import { DialogContent, DialogHeader, DialogRoot, DialogTitle } from "@/components/ui/dialog";
import { useProjectStore } from "@/state/projectStore";
import { useLastReport, feaClient } from "@/wasmBridge/workerClient";
import type { FootingDesignDto } from "@/wasmBridge/workerClient";
import { trackProductEvent } from "@/lib/productTelemetry";
import { recordFootingSession } from "@/export/footingReportChapter";

/**
 * M16.34 — Tableau des fondations ("descente de charges"): per-support
 * reactions table + ONE-CLICK batch design of every footing through the
 * same `design_footing` wrapper as the single studio (M16.33), with a
 * volume / steel / utilisation summary.
 *
 * Sizing heuristic (documented): each pad is pre-sized from the peak
 * characteristic vertical reaction `B = L = √(N_max / 250 kPa)` clamped to
 * [1.0, 4.0] m, h = 0.5 m, C25/30 on a single φ' = 25° soil layer — the
 * engine re-checks everything (bearing, flexure, punching, SLS) per
 * footing, so the heuristic only provides the starting geometry.
 */

const fr = (v: number, digits = 2): string => v.toFixed(digits).replace(".", ",");

interface SupportRow {
  nodeId: number;
  /** Peak characteristic vertical (kN) and per-case actions. */
  nG: number | null;
  nQ: number | null;
  vx: number | null;
  vy: number | null;
  my: number | null;
  mz: number | null;
}

interface BatchResult {
  nodeId: number;
  design: FootingDesignDto | null;
  error: string | null;
}

/** Extracts the per-support reaction table from the last solve. */
function extractRows(
  supports: { node_id: number }[],
  cases: { code: string; reactions: number[] }[],
): SupportRow[] {
  return supports.map((support, slot) => {
    const row: SupportRow = {
      nodeId: support.node_id,
      nG: null,
      nQ: null,
      vx: null,
      vy: null,
      my: null,
      mz: null,
    };
    for (const c of cases) {
      const base = slot * 6;
      const fz = (c.reactions[base + 2] ?? 0) / 1000;
      const fx = -(c.reactions[base] ?? 0) / 1000;
      const fy = -(c.reactions[base + 1] ?? 0) / 1000;
      const my = -(c.reactions[base + 4] ?? 0) / 1000;
      const mz = -(c.reactions[base + 5] ?? 0) / 1000;
      const code = c.code.toUpperCase();
      if (code === "G") row.nG = fz;
      else if (code === "Q") row.nQ = fz;
      row.vx = Math.max(row.vx ?? 0, Math.abs(fx));
      row.vy = Math.max(row.vy ?? 0, Math.abs(fy));
      row.my = Math.max(row.my ?? 0, Math.abs(my));
      row.mz = Math.max(row.mz ?? 0, Math.abs(mz));
    }
    return row;
  });
}

export function FoundationTablePanel({ open, onClose }: { open: boolean; onClose: () => void }) {
  const project = useProjectStore((s) => s.project);
  const lastReport = useLastReport();
  const [batch, setBatch] = useState<BatchResult[]>([]);
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState(0);

  const rows = useMemo(
    () => (lastReport !== null ? extractRows(project.structure.supports, lastReport.cases) : []),
    [lastReport, project.structure.supports],
  );

  useEffect(() => {
    if (!open) {
      setBatch([]);
      setProgress(0);
    }
  }, [open]);

  const runBatch = async (): Promise<void> => {
    if (lastReport === null || rows.length === 0) return;
    setRunning(true);
    const results: BatchResult[] = [];
    for (let i = 0; i < rows.length; i++) {
      const row = rows[i]!;
      setProgress(Math.round((i / rows.length) * 100));
      const nMax = Math.max(Math.abs(row.nG ?? 0) + Math.abs(row.nQ ?? 0), 50);
      // Documented pre-sizing heuristic (see module doc).
      const side = Math.min(4, Math.max(1, Math.sqrt(nMax / 250)));
      const cases = lastReport.cases;
      const base = project.structure.supports.findIndex((s) => s.node_id === row.nodeId) * 6;
      const reactionRows = cases.map((c) => ({
        name: c.code,
        kind: c.code.toUpperCase() === "G" ? "Permanent" : "Variable",
        n_kn: (c.reactions[base + 2] ?? 0) / 1000,
        vx_kn: -(c.reactions[base] ?? 0) / 1000,
        vy_kn: -(c.reactions[base + 1] ?? 0) / 1000,
        my_knm: -(c.reactions[base + 4] ?? 0) / 1000,
        mz_knm: -(c.reactions[base + 5] ?? 0) / 1000,
      }));
      const options = {
        name: `S-${row.nodeId}`,
        kind: { Pad: { b: side, l: side } },
        footing_height_m: 0.5,
        column_b_m: 0.4,
        column_l_m: 0.4,
        concrete: "C25_30",
        fyk_mpa: 500,
        exposure: "Xc2",
        soil: {
          layers: [
            {
              name: "couche 1",
              thickness_m: 6,
              gamma_kn_m3: 18,
              gamma_sat_kn_m3: 20,
              phi_prime_deg: 25,
              c_prime_kpa: 1,
              cu_kpa: null,
            },
          ],
          ground_water_depth_m: 4,
          es_mpa: 20,
          nu: 0.3,
        },
        foundation_depth_m: 1.5,
        psi2: 0.3,
      };
      try {
        const design = await feaClient.designFooting(reactionRows, options);
        results.push({ nodeId: row.nodeId, design, error: null });
      } catch (e) {
        results.push({ nodeId: row.nodeId, design: null, error: String(e) });
      }
    }
    setBatch(results);
    setProgress(100);
    setRunning(false);
    const ok = results.filter((r) => r.design !== null);
    if (ok.length > 0) {
      void trackProductEvent("footing_designed", { supports: ok.length, kind: "batch" });
      // Feed the M16.35 report chapter (registered in routes/_studio/report.tsx).
      recordFootingSession({
        label: t`Semelles — ${ok.length} appuis`,
        designs: (ok as { nodeId: number; design: FootingDesignDto }[]).map((r) => ({
          ...r.design,
        })),
      });
    }
  };

  const summary = useMemo(() => {
    const ok = batch.filter((r) => r.design !== null) as {
      nodeId: number;
      design: FootingDesignDto;
    }[];
    const volume = ok.reduce((s, r) => s + r.design.volume_m3, 0);
    const steel = ok.reduce((s, r) => s + r.design.steel_mass_kg, 0);
    const eta = ok.reduce((m, r) => Math.max(m, ...r.design.utilisations.map((u) => u.ratio)), 0);
    return { count: ok.length, failed: batch.length - ok.length, volume, steel, eta };
  }, [batch]);

  const tsv = useMemo(() => {
    const lines = [
      [
        "Appui",
        "NG (kN)",
        "NQ (kN)",
        "Vx (kN)",
        "Vy (kN)",
        "My (kN·m)",
        "Mz (kN·m)",
        "η",
        "Volume (m³)",
        "Acier (kg)",
        "Statut",
      ].join("\t"),
      ...rows.map((row) => {
        const b = batch.find((x) => x.nodeId === row.nodeId);
        return [
          `N${row.nodeId}`,
          row.nG !== null ? fr(row.nG, 1) : "—",
          row.nQ !== null ? fr(row.nQ, 1) : "—",
          row.vx !== null ? fr(row.vx, 1) : "—",
          row.vy !== null ? fr(row.vy, 1) : "—",
          row.my !== null ? fr(row.my, 1) : "—",
          row.mz !== null ? fr(row.mz, 1) : "—",
          b?.design !== null && b !== undefined
            ? fr(Math.max(...b.design.utilisations.map((u) => u.ratio), 0), 2)
            : "—",
          b?.design !== null && b !== undefined ? fr(b.design.volume_m3, 2) : "—",
          b?.design !== null && b !== undefined ? fr(b.design.steel_mass_kg, 1) : "—",
          b?.error ?? (b?.design != null ? "OK" : "—"),
        ].join("\t");
      }),
    ];
    return lines.join("\n");
  }, [rows, batch]);

  if (!open) return <></>;

  return (
    <DialogRoot open={open} onOpenChange={(next) => (next ? undefined : onClose())}>
      <DialogContent className="flex max-h-[92dvh] w-[min(980px,94vw)] max-w-none flex-col gap-0 overflow-hidden p-0">
        <DialogHeader className="shrink-0 border-b border-hairline px-4 py-3">
          <DialogTitle className="text-[15px] font-semibold">
            <Trans>Tableau des fondations — descente de charges</Trans>
            <span className="font-data ml-2 text-[12px] text-ink-muted">M16.34</span>
          </DialogTitle>
        </DialogHeader>
        <div className="flex min-h-0 flex-1 flex-col overflow-y-auto p-4">
          <div className="mb-2 flex flex-wrap items-center gap-2">
            <button
              type="button"
              className="rounded-[4px] bg-accent px-3 py-1.5 text-xs font-semibold text-white hover:bg-accent/90 disabled:opacity-50"
              data-testid="foundation-batch-design"
              disabled={running || rows.length === 0}
              onClick={() => void runBatch()}
            >
              {running
                ? t`Calcul en lot… (${progress} %)`
                : t`Dimensionner toutes les semelles (${rows.length})`}
            </button>
            {batch.length > 0 ? <CopyButton value={tsv} label={t`Copier TSV`} /> : null}
            {lastReport === null ? (
              <span className="text-[12px] text-ink-muted">
                <Trans>Aucun résultat — lancez un calcul sur l'étape 4.</Trans>
              </span>
            ) : null}
          </div>
          <div className="overflow-x-auto">
            <table className="w-full font-mono text-[11px]">
              <thead className="sticky top-0 z-10 border-b border-hairline bg-panel text-left text-ink-muted">
                <tr>
                  <th className="py-1 pr-2">
                    <Trans>Appui</Trans>
                  </th>
                  <th className="py-1 pr-2">N_G (kN)</th>
                  <th className="py-1 pr-2">N_Q (kN)</th>
                  <th className="py-1 pr-2">Vx (kN)</th>
                  <th className="py-1 pr-2">Vy (kN)</th>
                  <th className="py-1 pr-2">My (kN·m)</th>
                  <th className="py-1 pr-2">Mz (kN·m)</th>
                  <th className="py-1 pr-2">η</th>
                  <th className="py-1 pr-2">
                    <Trans>Volume</Trans>
                  </th>
                  <th className="py-1 pr-2">
                    <Trans>Acier</Trans>
                  </th>
                  <th className="py-1 pr-2">
                    <Trans>Statut</Trans>
                  </th>
                </tr>
              </thead>
              <tbody data-testid="foundation-table-body">
                {rows.map((row) => {
                  const b = batch.find((x) => x.nodeId === row.nodeId);
                  const eta =
                    b?.design !== null && b !== undefined
                      ? Math.max(...b.design.utilisations.map((u) => u.ratio), 0)
                      : null;
                  return (
                    <tr key={row.nodeId} className="border-t border-hairline">
                      <td className="py-1 pr-2">N{row.nodeId}</td>
                      <td className="py-1 pr-2">{row.nG !== null ? fr(row.nG, 1) : "—"}</td>
                      <td className="py-1 pr-2">{row.nQ !== null ? fr(row.nQ, 1) : "—"}</td>
                      <td className="py-1 pr-2">{row.vx !== null ? fr(row.vx, 1) : "—"}</td>
                      <td className="py-1 pr-2">{row.vy !== null ? fr(row.vy, 1) : "—"}</td>
                      <td className="py-1 pr-2">{row.my !== null ? fr(row.my, 1) : "—"}</td>
                      <td className="py-1 pr-2">{row.mz !== null ? fr(row.mz, 1) : "—"}</td>
                      <td
                        className={`py-1 pr-2 font-semibold ${
                          eta === null ? "" : eta > 1 ? "text-red-600" : "text-pass-text"
                        }`}
                      >
                        {eta !== null ? fr(eta, 2) : "—"}
                      </td>
                      <td className="py-1 pr-2">
                        {b?.design !== null && b !== undefined
                          ? `${fr(b.design.volume_m3, 2)} m³`
                          : "—"}
                      </td>
                      <td className="py-1 pr-2">
                        {b?.design !== null && b !== undefined
                          ? `${fr(b.design.steel_mass_kg, 1)} kg`
                          : "—"}
                      </td>
                      <td className="py-1 pr-2">
                        {b === undefined ? (
                          "—"
                        ) : b.error !== null ? (
                          <span className="text-red-600">{b.error.slice(0, 40)}</span>
                        ) : (
                          <span className="text-pass-text">OK</span>
                        )}
                      </td>
                    </tr>
                  );
                })}
                {rows.length === 0 ? (
                  <tr className="border-t border-hairline">
                    <td colSpan={11} className="py-2 text-ink-muted">
                      <Trans>Aucun appui dans le modèle courant.</Trans>
                    </td>
                  </tr>
                ) : null}
              </tbody>
            </table>
          </div>
          {batch.length > 0 ? (
            <div
              className="font-data mt-3 flex flex-wrap gap-4 rounded-[8px] border border-hairline p-2 text-[11px]"
              data-testid="foundation-summary"
            >
              <span>
                <Trans>Semelles calculées</Trans>: {summary.count}
                {summary.failed > 0 ? ` (${summary.failed} échec(s))` : ""}
              </span>
              <span>
                <Trans>Volume total</Trans>: {fr(summary.volume, 2)} m³
              </span>
              <span>
                <Trans>Acier total</Trans>: {fr(summary.steel, 1)} kg
              </span>
              <StatusBadge tone={summary.eta <= 1 ? "pass" : "fail"} mono>
                {`η_max = ${fr(summary.eta, 2)}`}
              </StatusBadge>
            </div>
          ) : null}
          <p className="mt-2 text-[10px] text-ink-muted">
            <Trans>
              Pré-dimensionnement documenté : B = L = √(N_max / 250 kPa) borné à [1 ; 4] m, h = 0,5
              m, C25/30, sol φ' = 25° — le moteur revérifie tout (portance, flexion, poinçonnement,
              ELS).
            </Trans>
          </p>
        </div>
      </DialogContent>
    </DialogRoot>
  );
}

/** Header trigger (house pattern). */
export function FoundationTableTrigger({ onOpen }: { onOpen: () => void }): ReactElement {
  return (
    <button
      type="button"
      data-testid="foundation-table-open"
      className="flex h-7 shrink-0 items-center rounded-[4px] border border-hairline bg-panel px-2 text-[12px] font-medium text-ink-secondary hover:bg-panel-subtle hover:text-ink-primary"
      onClick={onOpen}
    >
      <Trans>Tableau fondations</Trans>
    </button>
  );
}
