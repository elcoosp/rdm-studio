import { useEffect, useState } from "react";
import { Trans } from "@lingui/react/macro";
import { StatusBadge } from "@rdm-studio/ui/interior";
import type { DocxBlock, DocxTable } from "@/export/docxExport";

/**
 * M16.35 — «Semelles / Fondations» report chapter (HTML/PDF sheet +
 * .docx payload), fed by a session registry (the M12.5 pattern of
 * `sessionChecks.ts`): the footing studio (M16.33) and the foundation
 * table batch design (M16.34) call `recordFootingSession` with the
 * designs they produced; the chapter renders "whenever present" and
 * re-renders on every new record.
 *
 * The design payload is the serde JSON shape of
 * `rdm-foundation::design::FootingDesign` as returned by the WASM
 * `design_footing` binding (snake_case fields: `dims_m`, `volume_m3`,
 * `steel_mass_kg`, `utilisations[]` with clause traces…). Field names
 * match `crates/rdm-foundation/src/design.rs`; unknown/missing optional
 * fields degrade to "—" instead of throwing.
 */

/** One utilisation pill of `FootingDesign.utilisations`. */
export interface FootingUtilisation {
  check: string;
  value: number;
  limit: number;
  ratio: number;
  clause: string;
  trace: string;
}

/** Subset of `FootingDesign` the chapter renders (serde field names). */
export interface FootingDesignSummary {
  name: string;
  kind: string;
  dims_m: [number, number, number];
  concrete: string;
  volume_m3: number;
  steel_mass_kg: number;
  utilisations: FootingUtilisation[];
  sls?: {
    q_char_kpa: number;
    settlement_mm: number | null;
  };
}

/** One footing session (single studio design or a batch of supports). */
export interface FootingSessionRecord {
  /** Support set label (e.g. `Portique simple — appuis 1, 4`). */
  label: string;
  designs: FootingDesignSummary[];
}

const FOOTING_SESSION_KEY = "rdm-footing-session";
let footingSession: FootingSessionRecord | null = (() => {
  try {
    const raw =
      typeof sessionStorage !== "undefined" ? sessionStorage.getItem(FOOTING_SESSION_KEY) : null;
    return raw ? (JSON.parse(raw) as FootingSessionRecord) : null;
  } catch {
    return null;
  }
})();
const footingListeners = new Set<() => void>();

/** Called by the footing studio / foundation-table batch design. */
export function recordFootingSession(value: FootingSessionRecord): void {
  footingSession = value;
  try {
    if (typeof sessionStorage !== "undefined") {
      sessionStorage.setItem(FOOTING_SESSION_KEY, JSON.stringify(value));
    }
  } catch {
    /* ignore quota/private-mode errors */
  }
  for (const listener of footingListeners) {
    listener();
  }
}

export function getFootingSession(): FootingSessionRecord | null {
  return footingSession;
}

/** Subscribe to footing-session updates (report chapter). */
export function subscribeFootingSession(listener: () => void): () => void {
  footingListeners.add(listener);
  return () => {
    footingListeners.delete(listener);
  };
}

/** French decimal comma, house `fr3` style (module-local). */
function fr(value: number | null | undefined, digits: number): string {
  if (value === null || value === undefined || !Number.isFinite(value)) {
    return "—";
  }
  return value.toFixed(digits).replace(".", ",");
}

/** Re-render on every recorded session (module singleton + listeners). */
function useFootingSession(): FootingSessionRecord | null {
  const [, bump] = useState(0);
  useEffect(() => {
    const notify = (): void => bump((v) => v + 1);
    return subscribeFootingSession(notify);
  }, []);
  return getFootingSession();
}

/** Dimensioned plan drawing of one footing (B×L, column, rebar mesh). */
function FootingPlanSvg({ design }: { design: FootingDesignSummary }): React.ReactElement {
  const [b, l] = design.dims_m;
  const pad = 12;
  const scale = 320 / Math.max(b, l);
  const w = Math.max(b * scale, 48);
  const h = Math.max(l * scale, 48);
  const vbW = w + pad * 2;
  const vbH = h + pad * 2;
  const bars = Math.max(4, Math.round(b / 0.15));
  const barsL = Math.max(4, Math.round(l / 0.15));
  return (
    <svg
      viewBox={`0 0 ${vbW} ${vbH}`}
      className="h-36 w-full bg-canvas"
      role="img"
      aria-label={design.name}
    >
      <g stroke="#1D4ED8" fill="#EFF6FF" strokeWidth="1.2">
        <rect x={pad} y={pad} width={w} height={h} />
      </g>
      {/* Column stub centered on the pad. */}
      <rect
        x={pad + w / 2 - Math.max(w * 0.12, 6)}
        y={pad + h / 2 - Math.max(h * 0.12, 6)}
        width={Math.max(w * 0.24, 12)}
        height={Math.max(h * 0.24, 12)}
        fill="#0F172A"
        opacity="0.85"
        stroke="#0F172A"
      />
      {/* Bottom rebar mesh (dashed, both directions). */}
      <g stroke="#D97706" strokeWidth="0.8" strokeDasharray="4 3">
        {Array.from({ length: bars + 1 }, (_, i) => (
          <line
            key={`bx${i}`}
            x1={pad + 4}
            y1={pad + ((h - 8) * i) / bars}
            x2={pad + w - 4}
            y2={pad + ((h - 8) * i) / bars}
          />
        ))}
        {Array.from({ length: barsL + 1 }, (_, i) => (
          <line
            key={`by${i}`}
            x1={pad + ((w - 8) * i) / barsL}
            y1={pad + 4}
            x2={pad + ((w - 8) * i) / barsL}
            y2={pad + h - 4}
          />
        ))}
      </g>
      <text x={pad} y={vbH - 2} fontSize="8" fill="#64748B">
        {`${fr(b, 2)} × ${fr(l, 2)} m`}
      </text>
    </svg>
  );
}

/**
 * M16.35 chapter — per footing: plan SVG, utilisation table with the
 * normative clause and the factor trace, SLS line (sett labelled
 * "indicatif" per M16.25), volume / steel summary; the batch totals ride
 * the chapter lead-in (volume, steel, max utilisation).
 */
export function FootingReportChapter(): React.ReactElement | null {
  const session = useFootingSession();
  if (session === null || session.designs.length === 0) {
    return null;
  }
  const totalVolume = session.designs.reduce((acc, d) => acc + (d.volume_m3 ?? 0), 0);
  const totalSteel = session.designs.reduce((acc, d) => acc + (d.steel_mass_kg ?? 0), 0);
  const maxRatio = Math.max(
    0,
    ...session.designs.flatMap((d) => (d.utilisations ?? []).map((u) => u.ratio ?? 0)),
  );
  return (
    <section className="mt-4" data-testid="report-footing-chapter">
      <h3 className="text-[15px] font-semibold">
        <Trans>Semelles / Fondations</Trans>
      </h3>
      <p className="mt-0.5 text-[12px] text-ink-secondary">
        <Trans>
          Descente de charges et dimensionnement EC2/EC7 — {session.label}. Réactions issues du
          solveur; pressions de calcul EN 1997-1 Annexe D, flexion et poinçonnement EN 1992-1-1.
        </Trans>
      </p>
      <p className="font-data mt-1 text-[11px] text-ink-secondary">
        {`${session.designs.length} semelle(s) · V total = ${fr(totalVolume, 2)} m³ · acier ≈ ${fr(
          totalSteel,
          0,
        )} kg · η max = ${fr(maxRatio * 100, 1)} %`}
      </p>
      {session.designs.map((design) => {
        const designMax = Math.max(0, ...(design.utilisations ?? []).map((u) => u.ratio ?? 0));
        return (
          <figure
            key={design.name}
            className="mt-3 rounded-panel border border-hairline bg-panel-subtle p-3"
            data-testid={`report-footing-${design.name.replace(/[^\w-]+/g, "_")}`}
          >
            <figcaption className="font-data mb-1 flex flex-wrap items-center justify-between gap-2 text-[12px] font-medium text-ink-primary">
              <span>
                {design.name} — {design.kind} {fr(design.dims_m?.[0] ?? 0, 2)} ×{" "}
                {fr(design.dims_m?.[1] ?? 0, 2)} × {fr(design.dims_m?.[2] ?? 0, 2)} m ·{" "}
                {design.concrete}
              </span>
              <span className="flex gap-1.5">
                <StatusBadge tone={designMax <= 1 ? "pass" : "fail"} mono>
                  η {fr(designMax * 100, 0)} %
                </StatusBadge>
              </span>
            </figcaption>
            <FootingPlanSvg design={design} />
            <table className="font-data mt-2 w-full text-[11px] [font-variant-numeric:tabular-nums]">
              <thead className="sticky top-0 z-10 border-b border-hairline bg-panel">
                <tr className="text-left text-[10px] text-ink-muted">
                  <th className="py-1 font-medium">
                    <Trans>Clause</Trans>
                  </th>
                  <th className="py-1 font-medium">
                    <Trans>Vérification</Trans>
                  </th>
                  <th className="py-1 font-medium">
                    <Trans>Valeur</Trans>
                  </th>
                  <th className="py-1 font-medium">
                    <Trans>Capacité</Trans>
                  </th>
                  <th className="py-1 font-medium">η (%)</th>
                  <th className="py-1 font-medium">
                    <Trans>Statut</Trans>
                  </th>
                </tr>
              </thead>
              <tbody>
                {(design.utilisations ?? []).map((u, index) => (
                  <tr
                    key={`${u.check}-${index}`}
                    title={u.trace}
                    className="border-t border-hairline"
                  >
                    <td className="py-1 pr-2 text-ink-muted">{u.clause}</td>
                    <td className="py-1 pr-2 text-ink-primary">{u.check}</td>
                    <td className="py-1 pr-2">{fr(u.value, 1)}</td>
                    <td className="py-1 pr-2">{fr(u.limit, 1)}</td>
                    <td className="py-1 pr-2">{fr(u.ratio * 100, 1)}</td>
                    <td className="py-1">
                      <StatusBadge tone={u.ratio <= 1 ? "pass" : "fail"} mono>
                        {u.ratio <= 1 ? "Conforme" : "Dépassement"}
                      </StatusBadge>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            <p className="font-data mt-1 text-[11px] text-ink-secondary">
              {`V = ${fr(design.volume_m3, 2)} m³ · acier ≈ ${fr(design.steel_mass_kg, 0)} kg`}
              {design.sls != null
                ? ` · q_char = ${fr(design.sls.q_char_kpa, 1)} kPa · tassement (indicatif) = ${fr(
                    design.sls.settlement_mm,
                    1,
                  )} mm`
                : ""}
            </p>
          </figure>
        );
      })}
    </section>
  );
}

/** .docx payload blocks of the footing chapter (M11.3 table pattern). */
export function footingDocxBlocks(): (DocxBlock | DocxTable)[] {
  const session = getFootingSession();
  if (session === null || session.designs.length === 0) {
    return [];
  }
  const out: (DocxBlock | DocxTable)[] = [
    { kind: "heading", text: "Semelles / Fondations" },
    {
      kind: "paragraph",
      text: `Descente de charges et dimensionnement EC2/EC7 — ${session.label}. Réactions issues du solveur; pressions EN 1997-1 Annexe D, flexion et poinçonnement EN 1992-1-1.`,
    },
  ];
  for (const design of session.designs) {
    out.push({
      kind: "table",
      caption: `${design.name} — ${design.kind} ${fr(design.dims_m?.[0] ?? 0, 2)} × ${fr(
        design.dims_m?.[1] ?? 0,
        2,
      )} × ${fr(design.dims_m?.[2] ?? 0, 2)} m · ${design.concrete} · V = ${fr(
        design.volume_m3,
        2,
      )} m³ · acier ≈ ${fr(design.steel_mass_kg, 0)} kg`,
      header: ["Clause", "Vérification", "Valeur", "Capacité", "η (%)", "Statut"],
      rows: (design.utilisations ?? []).map((u) => [
        u.clause,
        u.check,
        fr(u.value, 1),
        fr(u.limit, 1),
        fr(u.ratio * 100, 1),
        u.ratio <= 1 ? "vérifié" : "NON VERIFIÉ",
      ]),
    });
  }
  return out;
}
