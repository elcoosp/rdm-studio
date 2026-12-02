import { useEffect, useState, type ReactElement } from "react";
import { Trans } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import {
  Area,
  AreaChart,
  CartesianGrid,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import { useProjectStore } from "../state/projectStore";
import {
  feaClient,
  type BucklingReportDto,
  type ModalReport,
  type SeismicCombineReport,
} from "../wasmBridge/workerClient";
import { NumberFieldRoot, NumberFieldInput } from "@rdm-studio/ui/primitives";
import { formatNumber } from "@rdm-studio/ui";
import { SegmentedControl } from "@rdm-studio/ui/interior";
import {
  SelectContent,
  SelectItem,
  SelectRoot,
  SelectTrigger,
  SelectValue,
} from "@rdm-studio/ui/primitives";
import {
  ConcreteBeamIcon,
  SteelJointIcon,
  ThermalLoadIcon,
  TimberBeamIcon,
  MassWeightIcon,
} from "@rdm-studio/ui/icons";
import { trackProductEvent } from "@/lib/productTelemetry";

/**
 * Step 4 advanced-analysis tabs (v2.0.0): Global Buckling (λcr modes
 * 1..4), EN 1998-1 seismic spectrum (ag, ground A..E, CQC/SRSS) and the
 * multi-material / joint / fire checks (EC2 / EC5 / EC3-1-8 / EC3-1-2 /
 * EC9) — all fed by the wasm bridge.
 */

type Tab = "buckling" | "seismic" | "materials";

const GROUNDS = ["A", "B", "C", "D", "E"] as const;
const GROUND_TYPES = GROUNDS as readonly string[];

/** Icon + label for the multi-material verification trigger (per kind). */
const MATERIAL_CHECK_LABELS: Record<string, string> = {
  ec2_beam: "EC2 béton — flexure + effort tranchant",
  ec5_timber: "EC5 bois GL24h — flexion kmod",
  ec3_joint: "EC3-1-8 assemblage — boulons + soudure",
  ec3_fire: "EC3-1-2 feu — θa,cr / R60",
  ec9_aluminium: "EC9 aluminium 6082-T6",
};

function MaterialCheckIcon({ kind }: { kind: string }): ReactElement {
  if (kind === "ec2_beam") return <ConcreteBeamIcon size={16} />;
  if (kind === "ec5_timber") return <TimberBeamIcon size={16} />;
  if (kind === "ec3_fire") return <ThermalLoadIcon size={16} />;
  return <SteelJointIcon size={16} />;
}

export function AdvancedPanels(): ReactElement {
  const project = useProjectStore((st) => st.project);
  const [tab, setTab] = useState<Tab>("buckling");

  const setAdvancedTab = (next: Tab) => {
    setTab(next);
    void trackProductEvent("advanced_panel_used", { panel: next });
  };
  const [buckling, setBuckling] = useState<BucklingReportDto | null>(null);
  // M10.1: real modal effective mass ratios (Debard RDM6 §5.5 / EN 1998-1
  // §4.3.3.3) — fetched with the eigen report on every model change.
  const [modal, setModal] = useState<ModalReport | null>(null);
  const [agG, setAgG] = useState(0.35);
  const [ground, setGround] = useState<(typeof GROUNDS)[number]>("B");
  const [spectrumType, setSpectrumType] = useState<"Type1" | "Type2">("Type1");
  // M14.0: SRSS | CQC modal combination (Der Kiureghian ρij) over the
  // active model, with an explicit excitation direction.
  const [combineMethod, setCombineMethod] = useState<"srss" | "cqc">("srss");
  const [seismicDirection, setSeismicDirection] = useState<"X" | "Y" | "Z">("X");
  const [seismic, setSeismic] = useState<SeismicCombineReport | null>(null);
  const [seValues, setSeValues] = useState<number[] | null>(null);
  const [materialKind, setMaterialKind] = useState("ec2_beam");
  const [materialTrace, setMaterialTrace] = useState<
    | {
        clause: string;
        title: string;
        value: number;
        limit: number;
        unit: string;
        passed: boolean;
      }[]
    | null
  >(null);

  useEffect(() => {
    void feaClient
      .engineCall("buckling_analysis_json", project, 4)
      .then((payload) => setBuckling(payload as BucklingReportDto))
      .catch(() => setBuckling(null));
    return undefined;
  }, [project]);

  useEffect(() => {
    void feaClient
      .modalAnalysis(project, 6)
      .then((report) => setModal(report))
      .catch(() => setModal(null));
    return undefined;
  }, [project]);

  useEffect(() => {
    const periods = Array.from({ length: 21 }, (_, i) => formatNumber(i * 0.1, 2));
    void feaClient
      .engineCall("seismic_spectrum_json", agG, ground, spectrumType, periods.map(Number))
      .then((payload) => setSeValues(payload as number[]))
      .catch(() => setSeValues(null));
    return undefined;
  }, [agG, ground, spectrumType]);

  // M14.0: the combined SRSS / CQC response follows the modal report and
  // every spectrum parameter; a failure degrades to `null` silently.
  useEffect(() => {
    void feaClient
      .seismicModalCombine(project, {
        agG,
        ground,
        spectrum: spectrumType,
        method: combineMethod,
        direction: seismicDirection,
      })
      .then((report) => setSeismic(report))
      .catch(() => setSeismic(null));
    return undefined;
  }, [project, agG, ground, spectrumType, combineMethod, seismicDirection]);

  useEffect(() => {
    const params: Record<string, unknown> =
      materialKind === "ec2_beam"
        ? { class: "C30", m_ed: 120e3, v_ed: 90e3 }
        : materialKind === "ec5_timber"
          ? { product: "GL24h", m_ed: 20e3, service_class: 1 }
          : materialKind === "ec3_joint"
            ? { n_bolts: 4, v_ed: 100e3 }
            : materialKind === "ec3_fire"
              ? { utilization_mu0: 0.55, rating_minutes: 60 }
              : { alloy: "6082-T6", n_ed: 50e3 };
    void feaClient
      .engineCall("multi_material_check_json", materialKind, params)
      .then((payload) => setMaterialTrace(payload as typeof materialTrace))
      .catch(() => setMaterialTrace(null));
    return undefined;
  }, [materialKind]);

  return (
    <section
      aria-label={t`Analyses avancées`}
      className="rounded-xl border border-hairline bg-panel/95 p-4  "
    >
      <div className="mb-3 flex gap-1" role="tablist" aria-label={t`Analyses avancées`}>
        {(
          [
            ["buckling", t`Flambement global λcr`],
            ["seismic", t`Sismique EN 1998-1`],
            ["materials", t`Multimatière / joints / feu`],
          ] as const
        ).map(([key, label]) => (
          <button
            key={key}
            role="tab"
            type="button"
            aria-selected={tab === key}
            onClick={() => setAdvancedTab(key)}
            className={`rounded px-3 py-1 text-xs font-semibold ${
              tab === key ? "bg-accent text-white" : "bg-panel-subtle"
            }`}
          >
            {label}
          </button>
        ))}
      </div>

      {tab === "buckling" ? (
        <div className="text-sm" aria-live="polite">
          {buckling === null ? (
            <p className="text-xs text-ink-muted">
              <Trans>Résoudre le modèle pour obtenir les modes de flambement.</Trans>
            </p>
          ) : (
            <ul className="space-y-1">
              {(Array.isArray(buckling.modes) ? buckling.modes : []).map((mode) => (
                <li key={mode.mode_index} className="flex justify-between font-mono text-xs">
                  <span>{t`Mode ${mode.mode_index}`}</span>
                  <span className={mode.lambda_cr < 1 ? "text-rose-600" : "text-emerald-600"}>
                    λcr = {formatNumber(mode.lambda_cr, 2)}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </div>
      ) : null}

      {tab === "seismic" ? (
        <div className="text-sm">
          {/* M10.1: modal participation — effective modal mass ratios per
              direction and their cumulative sum (EN 1998-1 §4.3.3.3). */}
          {modal !== null && (modal.modes ?? []).length > 0 ? (
            <div
              className="mb-3 rounded-lg border border-hairline p-2"
              data-testid="modal-effective-masses"
            >
              <p className="mb-1.5 text-xs font-semibold">
                <Trans>Masses modales effectives (EN 1998-1 §4.3.3.3)</Trans>
              </p>
              <table className="w-full font-mono text-[11px]">
                <thead className="sticky top-0 z-10 border-b border-hairline bg-panel text-left text-ink-muted">
                  <tr>
                    <th className="py-0.5 pr-2">{t`Mode`}</th>
                    <th className="py-0.5 pr-2">{t`f (Hz)`}</th>
                    <th className="py-0.5 pr-2">Mx %</th>
                    <th className="py-0.5 pr-2">My %</th>
                    <th className="py-0.5 pr-2">Mz %</th>
                  </tr>
                </thead>
                <tbody>
                  {(modal.modes ?? []).map((m) => (
                    <tr key={m.mode_index} className="border-t border-hairline">
                      <td className="py-0.5 pr-2">{m.mode_index}</td>
                      <td className="py-0.5 pr-2">{formatNumber(m.frequency_hz, 2)}</td>
                      {(m.effective_mass_ratios ?? [0, 0, 0]).map((ratio, d) => (
                        <td key={d} className="py-0.5 pr-2">
                          {formatNumber(ratio * 100, 1).replace(".", ",")}
                        </td>
                      ))}
                    </tr>
                  ))}
                  <tr className="border-t border-hairline font-semibold">
                    <td className="py-0.5 pr-2">{t`Cumul`}</td>
                    <td className="py-0.5 pr-2">—</td>
                    {[0, 1, 2].map((d) => (
                      <td key={d} className="py-0.5 pr-2">
                        {formatNumber(
                          (modal.modes ?? []).reduce(
                            (sum, m) => sum + (m.effective_mass_ratios?.[d] ?? 0),
                            0,
                          ) * 100,
                          1,
                        ).replace(".", ",")}
                      </td>
                    ))}
                  </tr>
                </tbody>
              </table>
            </div>
          ) : null}
          <div className="mb-2 flex flex-wrap items-center gap-2 text-xs">
            <label className="flex items-center gap-1">
              ag/g:
              <NumberFieldRoot
                value={agG}
                min={0.02}
                max={0.8}
                step={0.05}
                onValueChange={(v) => {
                  if (v !== null) setAgG(v);
                }}
              >
                <NumberFieldInput
                  aria-label="ag/g"
                  className="font-data h-7 w-16 px-1 text-[12px]"
                />
              </NumberFieldRoot>
            </label>
            {/* v2.1.2: ground profile A..E as a Base UI Select. */}
            <label className="flex items-center gap-1">
              Sol:
              <SelectRoot
                value={ground}
                onValueChange={(next) => setGround(next as (typeof GROUNDS)[number])}
              >
                <SelectTrigger aria-label={t`Sol`} className="h-7 w-auto gap-1 text-[12px]">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {GROUND_TYPES.map((g) => (
                    <SelectItem key={g} value={g}>
                      {g}
                    </SelectItem>
                  ))}
                </SelectContent>
              </SelectRoot>
            </label>
            <button
              type="button"
              onClick={() => setSpectrumType(spectrumType === "Type1" ? "Type2" : "Type1")}
              className="rounded bg-panel-subtle px-2 py-0.5 "
            >
              {spectrumType}
            </button>
            <span className="font-data">
              {seValues !== null && seValues.length > 0
                ? `Se(0.3s) = ${formatNumber(seValues[3] ?? 0, 2).replace(".", ",")} g`
                : "…"}
            </span>
          </div>
          {/* M14.0: SRSS | CQC combination + excitation direction over the
              active model (Der Kiureghian ρij for the CQC rule). */}
          <div
            className="mb-2 flex flex-wrap items-center gap-2"
            data-testid="seismic-combine-controls"
          >
            <SegmentedControl
              size="sm"
              label={t`Combinaison modale`}
              value={combineMethod}
              onValueChange={(next) => setCombineMethod(next === "cqc" ? "cqc" : "srss")}
              options={[
                { value: "srss", label: "SRSS", testId: "combine-srss" },
                { value: "cqc", label: "CQC", testId: "combine-cqc" },
              ]}
            />
            <SegmentedControl
              size="sm"
              label={t`Direction`}
              value={seismicDirection}
              onValueChange={(next) =>
                setSeismicDirection(next === "Y" ? "Y" : next === "Z" ? "Z" : "X")
              }
              options={[
                { value: "X", label: "X", testId: "seismic-dir-x" },
                { value: "Y", label: "Y", testId: "seismic-dir-y" },
                { value: "Z", label: "Z", testId: "seismic-dir-z" },
              ]}
            />
          </div>
          {seismic !== null ? (
            <div
              className="rounded-lg border border-hairline p-2"
              data-testid="seismic-combined-report"
            >
              <div className="mb-1.5 flex items-center justify-between gap-2">
                <p className="text-xs font-semibold">
                  <Trans>
                    Réponse combinée ({(seismic.method ?? combineMethod).toUpperCase()})
                  </Trans>
                </p>
                <span
                  className={`font-data rounded-xs border px-1.5 py-0.5 text-[11px] ${
                    (seismic.combined_g ?? 0) > 0
                      ? "border-hairline bg-panel-subtle text-ink-primary"
                      : "border-hairline text-ink-muted"
                  }`}
                  data-testid="seismic-combined-value"
                >
                  {formatNumber((seismic.combined_g ?? 0) * 9.81, 3).replace(".", ",")} m/s² ·{" "}
                  {formatNumber(seismic.combined_g ?? 0, 3).replace(".", ",")} g
                </span>
              </div>
              <table className="w-full font-mono text-[11px]">
                <thead className="sticky top-0 z-10 border-b border-hairline bg-panel text-left text-ink-muted">
                  <tr>
                    <th className="py-0.5 pr-2">{t`Mode`}</th>
                    <th className="py-0.5 pr-2">T (s)</th>
                    <th className="py-0.5 pr-2">Se (g)</th>
                    <th className="py-0.5 pr-2">m·%</th>
                  </tr>
                </thead>
                <tbody>
                  {(seismic.modes ?? []).map((m) => (
                    <tr key={m.mode_index} className="border-t border-hairline">
                      <td className="py-0.5 pr-2">{m.mode_index}</td>
                      <td className="py-0.5 pr-2">{formatNumber(m.period_s, 3)}</td>
                      <td className="py-0.5 pr-2">{formatNumber(m.spectral_g, 3)}</td>
                      <td className="py-0.5 pr-2">
                        {formatNumber(m.mass_ratio * 100, 1).replace(".", ",")}
                      </td>
                    </tr>
                  ))}
                  <tr className="border-t border-hairline font-semibold">
                    <td className="py-0.5 pr-2" colSpan={3}>
                      {t`Cumul masse modale (${seismic.direction})`}
                    </td>
                    <td className="py-0.5 pr-2" data-testid="seismic-cumulative-mass">
                      {formatNumber(seismic.cumulative_mass_ratio * 100, 1).replace(".", ",")}
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
          ) : null}
          {seValues !== null && seValues.length > 0
            ? (() => {
                const spectrum = seValues.map((se, i) => ({
                  t: Number(formatNumber(i * 0.1, 2, "en-US")),
                  se: Number(formatNumber(se, 4, "en-US")),
                }));
                return (
                  // v2.0.1: real recharts AreaChart for the EN 1998-1 elastic
                  // spectrum Se(T) — replaces the raw <svg> bar strip.
                  <div
                    style={{ width: "100%", height: 200 }}
                    data-testid="seismic-spectrum-chart"
                    role="img"
                    aria-label={t`Spectre élastique`}
                  >
                    <ResponsiveContainer width="100%" height="100%">
                      <AreaChart
                        data={spectrum}
                        margin={{ top: 8, right: 12, bottom: 16, left: 0 }}
                      >
                        <CartesianGrid strokeDasharray="3 3" stroke="#E2E8F0" />
                        <XAxis
                          dataKey="t"
                          tick={{ fontSize: 11 }}
                          tickFormatter={(value: number) => formatNumber(value, 1)}
                          label={{
                            value: "T (s)",
                            position: "insideBottom",
                            offset: -8,
                            fontSize: 11,
                          }}
                        />
                        <YAxis
                          tick={{ fontSize: 11 }}
                          width={40}
                          label={{
                            value: "Se (g)",
                            angle: -90,
                            position: "insideLeft",
                            style: { textAnchor: "middle", fontSize: 11 },
                          }}
                        />
                        <Tooltip
                          formatter={(value) => [`Se = ${String(value)} g`, "EN 1998-1"]}
                          labelFormatter={(label) => `T = ${formatNumber(Number(label), 2)} s`}
                        />
                        <Area
                          type="monotone"
                          dataKey="se"
                          stroke="#1D4ED8"
                          strokeWidth={1.5}
                          fill="#1D4ED8"
                          fillOpacity={0.18}
                          isAnimationActive={false}
                        />
                      </AreaChart>
                    </ResponsiveContainer>
                  </div>
                );
              })()
            : null}
        </div>
      ) : null}

      {tab === "materials" ? (
        <div className="text-sm">
          {/* v2.1.2: verification type as a Base UI Select with the
              engineering iconography (béton / bois / joint / feu / alu). */}
          <SelectRoot
            value={materialKind}
            onValueChange={(next) => {
              if (next !== null) setMaterialKind(next);
            }}
          >
            <SelectTrigger
              aria-label={t`Type de vérification`}
              className="mb-2 h-8 w-full gap-1.5 text-xs"
              data-testid="material-check-select"
            >
              <span className="flex min-w-0 items-center gap-1.5">
                <MaterialCheckIcon kind={materialKind} />
                <span className="min-w-0 truncate">
                  {MATERIAL_CHECK_LABELS[materialKind] ?? materialKind}
                </span>
              </span>
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="ec2_beam">
                <span className="flex items-center gap-1.5">
                  <ConcreteBeamIcon size={16} />
                  EC2 béton — flexure + effort tranchant
                </span>
              </SelectItem>
              <SelectItem value="ec5_timber">
                <span className="flex items-center gap-1.5">
                  <TimberBeamIcon size={16} />
                  EC5 bois GL24h — flexion kmod
                </span>
              </SelectItem>
              <SelectItem value="ec3_joint">
                <span className="flex items-center gap-1.5">
                  <SteelJointIcon size={16} />
                  EC3-1-8 assemblage — boulons + soudure
                </span>
              </SelectItem>
              <SelectItem value="ec3_fire">
                <span className="flex items-center gap-1.5">
                  <ThermalLoadIcon size={16} />
                  EC3-1-2 feu — θa,cr / R60
                </span>
              </SelectItem>
              <SelectItem value="ec9_aluminium">
                <span className="flex items-center gap-1.5">
                  <MassWeightIcon size={16} />
                  EC9 aluminium 6082-T6
                </span>
              </SelectItem>
            </SelectContent>
          </SelectRoot>
          <ul className="space-y-1.5">
            {materialTrace?.map((node, i) => {
              const fmtEng = (val: number, unit: string): { num: string; unitOut: string } => {
                if (!Number.isFinite(val)) return { num: "∞", unitOut: "" };
                if (unit === "N" && Math.max(Math.abs(node.value), Math.abs(node.limit)) >= 1000) {
                  return { num: formatNumber(val / 1000, 2).replace(".", ","), unitOut: "kN" };
                }
                if (unit === "m²") {
                  return { num: formatNumber(val * 1e4, 2).replace(".", ","), unitOut: "cm²" };
                }
                return { num: formatNumber(val, 2).replace(".", ","), unitOut: unit };
              };
              const vFmt = fmtEng(node.value, node.unit);
              const lFmt = fmtEng(node.limit, node.unit);
              const unitLabel = lFmt.unitOut || vFmt.unitOut;
              return (
                <li
                  key={i}
                  className={`rounded-md border px-2.5 py-1.5 ${
                    node.passed
                      ? "border-hairline bg-canvas/55"
                      : "border-fail-border bg-fail-bg/30"
                  }`}
                >
                  <div className="flex items-start justify-between gap-2">
                    <span className="text-[11.5px] font-medium leading-snug text-ink-primary">
                      {node.title}
                    </span>
                    <span
                      className={`shrink-0 rounded-sm px-1.5 py-0.5 text-[10px] font-semibold ${
                        node.passed ? "bg-pass-bg text-pass-text" : "bg-fail-bg text-fail-text"
                      }`}
                    >
                      {node.passed ? "OK" : "Échec"}
                    </span>
                  </div>
                  <div className="font-data mt-1 flex items-center justify-between text-[11px] [font-variant-numeric:tabular-nums]">
                    <span className="text-ink-muted">
                      {Number.isFinite(node.limit) ? "Ed / Rd" : "Valeur requise"}
                    </span>
                    <span
                      className={
                        node.passed ? "font-medium text-pass-text" : "font-semibold text-fail-text"
                      }
                    >
                      {Number.isFinite(node.limit)
                        ? `${vFmt.num} / ${lFmt.num}${unitLabel ? " " + unitLabel : ""}`
                        : `${vFmt.num}${unitLabel ? " " + unitLabel : ""}`}
                    </span>
                  </div>
                </li>
              );
            }) ?? <li className="text-xs text-ink-muted">…</li>}
          </ul>
        </div>
      ) : null}
    </section>
  );
}
