import { useEffect, useMemo, useState } from "react";
import type { ReactElement } from "react";
import { Trans } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import { CopyButton, SegmentedControl, StatusBadge, StudioModal } from "@rdm-studio/ui/interior";
import {
  NumberFieldInput,
  NumberFieldRoot,
  SelectContent,
  SelectItem,
  SelectRoot,
  SelectTrigger,
  SelectValue,
} from "@rdm-studio/ui/primitives";
import { useProjectStore } from "@/state/projectStore";
import { useSelectedIds } from "@/hooks/useStudioQuery";
import { useLastReport, feaClient } from "@/wasmBridge/workerClient";
import type { FootingDesignDto } from "@/wasmBridge/workerClient";
import { trackProductEvent } from "@/lib/productTelemetry";

/**
 * M16.33 — Studio semelles (footing studio): a Swiss-Metrology two-column
 * dialog pairing a dimensioned PLAN + SECTION SVG with rebar (left) and
 * the EN 1997-1 / EC2 inputs + clause-by-clause readout (right).
 *
 * Data path: the reactions of the SELECTED support are extracted from the
 * last solve (one characteristic row per elementary case) and pushed
 * through the `design_footing` WASM facade — thin wrapper
 * `feaClient.designFooting(rows, options)`; the column mapping N→v, Vx→hx,
 * Vy→hy, My→mx, Mz→my is documented in `bindings/rdm-wasm/src/footings.rs`.
 * Sign convention: the vertical reaction Rz (positive up on the structure)
 * transmits N = +Rz downward onto the footing; horizontal shears and
 * moments flip (action on the footing = −reaction on the structure).
 *
 * Keyboard path: every input is a native control (Tab traverses the whole
 * dialog), `Escape` closes, the support picker is a plain select.
 * Mobile: the dialog stacks to a single column (bottom-sheet-like layout
 * per the house responsive pattern).
 */

const CONCRETES = ["C20_25", "C25_30", "C30_37", "C35_45", "C40_50", "C45_55", "C50_60"] as const;
const EXPOSURES = ["X0", "Xc1", "Xc2", "Xc3", "Xc4", "Xd1", "Xd2"] as const;

/** French decimal comma formatting (house display convention). */
const fr = (v: number | undefined | null, digits = 2): string =>
  typeof v === "number" && Number.isFinite(v) ? v.toFixed(digits).replace(".", ",") : "—";

/** One dimensioned arrow line (SVG markers defined once per drawing). */
function DimLine({
  x1,
  y1,
  x2,
  y2,
  label,
  labelDx = 6,
  labelDy = -4,
}: {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  label: string;
  labelDx?: number;
  labelDy?: number;
}) {
  return (
    <g>
      <line
        x1={x1}
        y1={y1}
        x2={x2}
        y2={y2}
        stroke="var(--color-ink-secondary)"
        strokeWidth={1}
        markerStart="url(#footDimDot)"
        markerEnd="url(#footDimDot)"
      />
      <text
        x={(x1 + x2) / 2 + labelDx}
        y={(y1 + y2) / 2 + labelDy}
        className="font-data"
        fontSize={10}
        fill="var(--color-ink-secondary)"
      >
        {label}
      </text>
    </g>
  );
}

export function FootingStudioModal({ open, onClose }: { open: boolean; onClose: () => void }) {
  const project = useProjectStore((s) => s.project);
  const { nodeId } = useSelectedIds();
  const lastReport = useLastReport();

  const supportIds = useMemo(
    () => project.structure.supports.map((s) => s.node_id),
    [project.structure.supports],
  );
  const [supportId, setSupportId] = useState<number | null>(null);
  const selected = supportId ?? nodeId ?? supportIds[0] ?? null;

  // ── design inputs (display layer: m / kN readouts, strict SI inside) ───
  const [kind, setKind] = useState<"Pad" | "Strip">("Pad");
  const [bM, setBM] = useState(2.5);
  const [lM, setLM] = useState(2.5);
  const [hM, setHM] = useState(0.55);
  const [colB, setColB] = useState(0.4);
  const [colL, setColL] = useState(0.4);
  const [concrete, setConcrete] = useState<(typeof CONCRETES)[number]>("C30_37");
  const [fyk, setFyk] = useState(500);
  const [exposure, setExposure] = useState<(typeof EXPOSURES)[number]>("Xc2");
  const [foundationDepth, setFoundationDepth] = useState(1.5);
  const [psi2, setPsi2] = useState(0.3);
  const [soilPhi, setSoilPhi] = useState(25);
  const [soilGamma, setSoilGamma] = useState(18);
  const [soilGammaSat, setSoilGammaSat] = useState(20);
  const [soilC, setSoilC] = useState(1);
  const [soilThickness, setSoilThickness] = useState(6);
  const [waterDepth, setWaterDepth] = useState(4);
  const [es, setEs] = useState(20);

  const [design, setDesign] = useState<FootingDesignDto | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open) return;
    const rows = [];
    const supportOrder = project.structure.supports
      .map((s, i) => ({ id: s.node_id, i }))
      .filter((s) => s.id === selected);
    if (lastReport === null || supportOrder.length === 0 || selected === null) {
      setDesign(null);
      setError(
        lastReport === null
          ? t`Aucun résultat — lancez un calcul sur l'étape 4.`
          : t`Aucun appui sous ce nœud — choisissez un appui existant.`,
      );
      return;
    }
    const slot = supportOrder[0]!.i;
    // One CHARACTERISTIC row per elementary case (the facade applies the
    // EN 1990 factor sets itself). reactions layout: [6 per support].
    for (const c of lastReport.cases) {
      const base = slot * 6;
      const fx = -(c.reactions[base] ?? 0) / 1000;
      const fy = -(c.reactions[base + 1] ?? 0) / 1000;
      const fz = (c.reactions[base + 2] ?? 0) / 1000;
      const my = -(c.reactions[base + 4] ?? 0) / 1000;
      const mz = -(c.reactions[base + 5] ?? 0) / 1000;
      rows.push({
        name: c.code,
        kind: c.code === "G" ? "Permanent" : "Variable",
        n_kn: fz,
        vx_kn: fx,
        vy_kn: fy,
        my_knm: my,
        mz_knm: mz,
      });
    }
    const options = {
      name: `S-${selected}`,
      kind: kind === "Pad" ? { Pad: { b: bM, l: lM } } : { Strip: { width_b: bM } },
      footing_height_m: hM,
      column_b_m: colB,
      column_l_m: colL,
      concrete,
      fyk_mpa: fyk,
      exposure,
      soil: {
        layers: [
          {
            name: "couche 1",
            thickness_m: soilThickness,
            gamma_kn_m3: soilGamma,
            gamma_sat_kn_m3: waterDepth < soilThickness ? soilGammaSat : null,
            phi_prime_deg: soilPhi > 0 ? soilPhi : null,
            c_prime_kpa: soilC > 0 ? soilC : null,
            cu_kpa: null,
          },
        ],
        ground_water_depth_m: waterDepth > 0 ? waterDepth : null,
        es_mpa: es > 0 ? es : null,
        nu: 0.3,
      },
      foundation_depth_m: foundationDepth,
      psi2,
    };
    setBusy(true);
    setError(null);
    feaClient
      .designFooting(rows, options)
      .then((d) => {
        setDesign(d);
        void trackProductEvent("footing_designed", { supports: 1, kind: d.kind });
      })
      .catch((e: unknown) => {
        setDesign(null);
        setError(String(e));
      })
      .finally(() => setBusy(false));
  }, [
    open,
    lastReport,
    project.structure.supports,
    selected,
    kind,
    bM,
    lM,
    hM,
    colB,
    colL,
    concrete,
    fyk,
    exposure,
    foundationDepth,
    psi2,
    soilPhi,
    soilGamma,
    soilGammaSat,
    soilC,
    soilThickness,
    waterDepth,
    es,
  ]);

  // ── drawing geometry (mm canvas 420×300, scaled like the joint studio) ─
  const drawing = useMemo(() => {
    const dims = design?.dims_m ?? [bM, lM, hM];
    const [b, l, h] = dims;
    const planScale = Math.min(280 / Math.max(b, 0.2), 180 / Math.max(l, 0.2));
    return { b, l, h, planScale };
  }, [design, bM, lM, hM]);

  const pills = design?.utilisations ?? [];
  const pillTone = (ratio: number): "pass" | "warn" | "fail" =>
    ratio > 1 ? "fail" : ratio > 0.8 ? "warn" : "pass";

  const tsv = useMemo(() => {
    if (design === null) return "";
    const lines = [
      ["Vérification", "Demande", "Capacité", "η (%)", "Clause"].join("\t"),
      ...design.utilisations.map((u) =>
        [
          u.check.replace(/\t/g, " "),
          fr(u.value, 2),
          fr(u.limit, 2),
          fr(u.ratio * 100, 1),
          u.clause,
        ].join("\t"),
      ),
      [
        "",
        "",
        "Utilisation max",
        fr(Math.max(...design.utilisations.map((u) => u.ratio), 0) * 100, 1),
        "",
      ].join("\t"),
      ["Volume (m³)", fr(design.volume_m3, 2), "Acier (kg)", fr(design.steel_mass_kg, 1), ""].join(
        "\t",
      ),
    ];
    return lines.join("\n");
  }, [design]);

  if (!open) return <></>;

  return (
    <StudioModal
      open={open}
      onOpenChange={(next) => (next ? undefined : onClose())}
      title={t`Studio Semelles — EN 1997-1 / EC2`}
      size="xl"
      headerExtra={
        selected !== null ? (
          <span className="font-data ml-2 text-[12px] text-ink-secondary">
            {t`Appui`} N{selected}
          </span>
        ) : undefined
      }
    >
      <div className="grid min-h-0 flex-1 grid-cols-1 overflow-y-auto lg:grid-cols-[1.1fr_1fr] lg:overflow-hidden">
          {/* LEFT — dimensioned plan + section with rebar. */}
          <section className="border-b border-hairline p-4 lg:border-r lg:border-b-0">
            <div
              data-testid="footing-plan-svg"
              className="rounded-panel border border-hairline bg-canvas p-2"
            >
              <svg
                viewBox="0 0 420 260"
                className="h-auto w-full"
                role="img"
                aria-label={t`Plan de la semelle`}
              >
                {(() => {
                  const w = drawing.b * drawing.planScale;
                  const h = drawing.l * drawing.planScale;
                  const x0 = 210 - w / 2;
                  const y0 = 130 - h / 2;
                  const cb = Math.min(colB * drawing.planScale, w * 0.9);
                  const cl = Math.min(colL * drawing.planScale, h * 0.9);
                  const flexB = design?.flexure.find((f) => f.direction.startsWith("B"));
                  const flexL = design?.flexure.find(
                    (f) => f.direction.startsWith("L") || f.direction.includes("transverse"),
                  );
                  const spacingL = flexL?.bars.spacing_mm ?? 150;
                  const spacingB = flexB?.bars.spacing_mm ?? 150;
                  const barsAlongL: number[] = [];
                  for (
                    let y = y0 + 8;
                    y < y0 + h - 4;
                    y += Math.max(6, (spacingL / 1000) * drawing.planScale)
                  ) {
                    barsAlongL.push(y);
                  }
                  const barsAlongB: number[] = [];
                  for (
                    let x = x0 + 8;
                    x < x0 + w - 4;
                    x += Math.max(6, (spacingB / 1000) * drawing.planScale)
                  ) {
                    barsAlongB.push(x);
                  }
                  return (
                    <>
                      {/* Footing outline. */}
                      <rect
                        x={x0}
                        y={y0}
                        width={w}
                        height={h}
                        fill="var(--color-accent-tint)"
                        stroke="var(--color-ink-primary)"
                        strokeWidth={1.5}
                      />
                      {/* Bottom rebar mesh (two layers of ticks). */}
                      {barsAlongL.map((y, i) => (
                        <line
                          key={`rl${i}`}
                          x1={x0 + 3}
                          y1={y}
                          x2={x0 + w - 3}
                          y2={y}
                          stroke="var(--color-accent)"
                          strokeWidth={0.9}
                          opacity={0.85}
                        />
                      ))}
                      {barsAlongB.map((x, i) => (
                        <line
                          key={`rb${i}`}
                          x1={x}
                          y1={y0 + 3}
                          x2={x}
                          y2={y0 + h - 3}
                          stroke="var(--color-svg-danger)"
                          strokeWidth={0.9}
                          opacity={0.7}
                        />
                      ))}
                      {/* Column footprint (dashed). */}
                      <rect
                        x={210 - cb / 2}
                        y={130 - cl / 2}
                        width={cb}
                        height={cl}
                        fill="var(--color-panel)"
                        stroke="var(--color-ink-primary)"
                        strokeWidth={1.2}
                        strokeDasharray="4 2"
                      />
                      {/* Dimension lines. */}
                      <DimLine
                        x1={x0}
                        y1={y0 - 14}
                        x2={x0 + w}
                        y2={y0 - 14}
                        label={`B = ${fr(drawing.b, 2)} m`}
                        labelDx={-14}
                        labelDy={-4}
                      />
                      <DimLine
                        x1={x0 + w + 14}
                        y1={y0}
                        x2={x0 + w + 14}
                        y2={y0 + h}
                        label={`L = ${fr(drawing.l, 2)} m`}
                        labelDx={4}
                        labelDy={18}
                      />
                      <text
                        x={x0 + 4}
                        y={y0 + h - 4}
                        className="font-data"
                        fontSize={9}
                        fill="var(--color-accent)"
                      >
                        {design !== null
                          ? `${flexL?.bars.name ?? "HA"} · e ≈ ${fr(spacingL, 0)} mm`
                          : t`Maillage inférieur — lancez le calcul`}
                      </text>
                      <defs>
                        <marker
                          id="footDimDot"
                          markerWidth="5"
                          markerHeight="5"
                          refX="2.5"
                          refY="2.5"
                        >
                          <circle cx="2.5" cy="2.5" r="1.2" fill="var(--color-ink-secondary)" />
                        </marker>
                      </defs>
                    </>
                  );
                })()}
              </svg>
            </div>
            <div
              data-testid="footing-section-svg"
              className="mt-3 rounded-panel border border-hairline bg-canvas p-2"
            >
              <svg
                viewBox="0 0 420 220"
                className="h-auto w-full"
                role="img"
                aria-label={t`Coupe de la semelle`}
              >
                {(() => {
                  const scale = Math.min(
                    300 / Math.max(drawing.b, 0.2),
                    90 / Math.max(drawing.h, 0.1),
                  );
                  const w = drawing.b * scale;
                  const h = drawing.h * scale;
                  const x0 = 210 - w / 2;
                  const y0 = 150 - h / 2;
                  const cb = Math.min(colB * scale, w * 0.9);
                  const cover = ((design?.cnom_mm ?? 40) / 1000) * scale;
                  const phi = ((design?.flexure[0]?.bars.diameter_mm ?? 12) / 1000) * scale;
                  const spacing = ((design?.flexure[0]?.bars.spacing_mm ?? 150) / 1000) * scale;
                  const barsX: number[] = [];
                  for (
                    let x = x0 + cover + phi;
                    x < x0 + w - cover - phi / 2;
                    x += Math.max(7, spacing)
                  ) {
                    barsX.push(x);
                  }
                  return (
                    <>
                      {/* Soil hatch under the footing. */}
                      {Array.from({ length: 16 }, (_, i) => (
                        <line
                          key={`h${i}`}
                          x1={x0 - 24 + i * 22}
                          y1={y0 + h + 22}
                          x2={x0 - 24 + i * 22 - 10}
                          y2={y0 + h + 34}
                          stroke="#94A3B8"
                          strokeWidth={0.8}
                        />
                      ))}
                      <line
                        x1={x0 - 30}
                        y1={y0 + h + 28}
                        x2={x0 + w + 30}
                        y2={y0 + h + 28}
                        stroke="#94A3B8"
                        strokeWidth={1}
                      />
                      {/* Footing slab. */}
                      <rect
                        x={x0}
                        y={y0}
                        width={w}
                        height={h}
                        fill="var(--color-accent-tint)"
                        stroke="var(--color-ink-primary)"
                        strokeWidth={1.5}
                      />
                      {/* Column stub. */}
                      <rect
                        x={210 - cb / 2}
                        y={y0 - 40}
                        width={cb}
                        height={40}
                        fill="var(--color-panel)"
                        stroke="var(--color-ink-secondary)"
                        strokeWidth={1.2}
                      />
                      {/* Bottom bars. */}
                      {barsX.map((x, i) => (
                        <circle
                          key={`b${i}`}
                          cx={x}
                          cy={y0 + h - cover - phi}
                          r={Math.max(1.6, phi)}
                          fill="var(--color-accent)"
                          stroke="none"
                        />
                      ))}
                      <line
                        x1={x0 + cover}
                        y1={y0 + h - cover - phi}
                        x2={x0 + w - cover}
                        y2={y0 + h - cover - phi}
                        stroke="var(--color-accent)"
                        strokeWidth={1}
                        opacity={0.6}
                      />
                      {/* Dimensions. */}
                      <DimLine
                        x1={x0}
                        y1={y0 - 50}
                        x2={x0 + w}
                        y2={y0 - 50}
                        label={`B = ${fr(drawing.b, 2)} m`}
                        labelDx={-14}
                        labelDy={-4}
                      />
                      <DimLine
                        x1={x0 + w + 16}
                        y1={y0}
                        x2={x0 + w + 16}
                        y2={y0 + h}
                        label={`h = ${fr(drawing.h * 100, 0)} cm`}
                        labelDx={4}
                        labelDy={12}
                      />
                      <text x={x0 + 4} y={y0 - 6} className="font-data" fontSize={9} fill="var(--color-ink-secondary)">
                        {design !== null
                          ? `${design.flexure[0]?.bars.name ?? "HA"} · cnom = ${fr(design.cnom_mm, 0)} mm`
                          : t`Armatures — lancez le calcul`}
                      </text>
                    </>
                  );
                })()}
              </svg>
            </div>
            {design !== null ? (
              <div className="font-data mt-3 grid grid-cols-4 gap-2 text-[11px] [font-variant-numeric:tabular-nums]">
                <div className="rounded-panel border border-hairline bg-panel px-2 py-1.5">
                  <p className="text-[10px] text-ink-muted">B × L × h</p>
                  <p className="text-ink-primary">
                    {fr(design.dims_m[0], 2)} × {fr(design.dims_m[1], 2)} ×{" "}
                    {fr(design.dims_m[2], 2)} m
                  </p>
                </div>
                <div className="rounded-panel border border-hairline bg-panel px-2 py-1.5">
                  <p className="text-[10px] text-ink-muted">
                    <Trans>Volume</Trans>
                  </p>
                  <p className="text-ink-primary">{fr(design.volume_m3, 2)} m³</p>
                </div>
                <div className="rounded-panel border border-hairline bg-panel px-2 py-1.5">
                  <p className="text-[10px] text-ink-muted">
                    <Trans>Acier</Trans>
                  </p>
                  <p className="text-ink-primary">{fr(design.steel_mass_kg, 1)} kg</p>
                </div>
                <div className="rounded-panel border border-hairline bg-panel px-2 py-1.5">
                  <p className="text-[10px] text-ink-muted">
                    <Trans>Tassement</Trans>
                  </p>
                  <p className="text-ink-primary">
                    {design.sls.settlement_mm !== null
                      ? `${fr(design.sls.settlement_mm, 1)} mm`
                      : "—"}
                  </p>
                </div>
              </div>
            ) : null}
          </section>

          {/* RIGHT — support picker + inputs + clause readout + pills. */}
          <section className="flex min-h-0 flex-col overflow-y-auto p-4">
            <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
              <span>
                <Trans>Appui (nœud)</Trans>
              </span>
              <SelectRoot
                value={selected !== null ? String(selected) : ""}
                onValueChange={(next) => {
                  if (next !== null) setSupportId(Number(next));
                }}
              >
                <SelectTrigger
                  className="font-data h-7 w-24 text-[12px]"
                  data-testid="footing-support-select"
                  aria-label={t`Appui (nœud)`}
                >
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {supportIds.map((id) => (
                    <SelectItem key={id} value={String(id)}>
                      N{id}
                    </SelectItem>
                  ))}
                </SelectContent>
              </SelectRoot>
            </label>
            <div className="mt-2 grid grid-cols-2 gap-2">
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>B (m)</span>
                <NumberFieldRoot
                  value={bM}
                  min={0.5}
                  step={0.1}
                  onValueChange={(v) => {
                    if (v !== null) setBM(Math.max(0.5, v));
                  }}
                >
                  <NumberFieldInput aria-label="B (m)" className="h-7 w-20 px-1 text-right" />
                </NumberFieldRoot>
              </label>
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>L (m)</span>
                <NumberFieldRoot
                  value={lM}
                  min={0.5}
                  step={0.1}
                  disabled={kind === "Strip"}
                  onValueChange={(v) => {
                    if (v !== null) setLM(Math.max(0.5, v));
                  }}
                >
                  <NumberFieldInput aria-label="L (m)" className="h-7 w-20 px-1 text-right" />
                </NumberFieldRoot>
              </label>
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>h (m)</span>
                <NumberFieldRoot
                  value={hM}
                  min={0.2}
                  step={0.05}
                  onValueChange={(v) => {
                    if (v !== null) setHM(Math.max(0.2, v));
                  }}
                >
                  <NumberFieldInput aria-label="h (m)" className="h-7 w-20 px-1 text-right" />
                </NumberFieldRoot>
              </label>
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>
                  <Trans>Type</Trans>
                </span>
                <SegmentedControl
                  className="w-full"
                  label={t`Type`}
                  value={kind}
                  onValueChange={(next) => setKind(next === "Strip" ? "Strip" : "Pad")}
                  options={[
                    { value: "Pad", label: t`Isolée`, testId: "footing-kind-pad" },
                    { value: "Strip", label: t`Filante`, testId: "footing-kind-strip" },
                  ]}
                />
              </label>
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>
                  <Trans>Poteau B</Trans>
                </span>
                <NumberFieldRoot
                  value={colB}
                  min={0.15}
                  step={0.05}
                  onValueChange={(v) => {
                    if (v !== null) setColB(Math.max(0.15, v));
                  }}
                >
                  <NumberFieldInput aria-label="Poteau B" className="h-7 w-20 px-1 text-right" />
                </NumberFieldRoot>
              </label>
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>
                  <Trans>Poteau L</Trans>
                </span>
                <NumberFieldRoot
                  value={colL}
                  min={0.15}
                  step={0.05}
                  onValueChange={(v) => {
                    if (v !== null) setColL(Math.max(0.15, v));
                  }}
                >
                  <NumberFieldInput aria-label="Poteau L" className="h-7 w-20 px-1 text-right" />
                </NumberFieldRoot>
              </label>
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>
                  <Trans>Béton</Trans>
                </span>
                <SelectRoot
                  value={concrete}
                  onValueChange={(next) => {
                    if (next !== null) setConcrete(next as (typeof CONCRETES)[number]);
                  }}
                >
                  <SelectTrigger className="h-7 w-24 text-[12px]" aria-label={t`Béton`}>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {CONCRETES.map((c) => (
                      <SelectItem key={c} value={c}>
                        {c.replace("_", "/")}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </SelectRoot>
              </label>
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>fyk (MPa)</span>
                <NumberFieldRoot
                  value={fyk}
                  min={400}
                  max={600}
                  step={50}
                  onValueChange={(v) => {
                    if (v !== null) setFyk(Math.max(400, v));
                  }}
                >
                  <NumberFieldInput aria-label="fyk (MPa)" className="h-7 w-20 px-1 text-right" />
                </NumberFieldRoot>
              </label>
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>
                  <Trans>Exposition</Trans>
                </span>
                <SelectRoot
                  value={exposure}
                  onValueChange={(next) => {
                    if (next !== null) setExposure(next as (typeof EXPOSURES)[number]);
                  }}
                >
                  <SelectTrigger className="h-7 w-20 text-[12px]" aria-label={t`Exposition`}>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {EXPOSURES.map((x) => (
                      <SelectItem key={x} value={x}>
                        {x.replace("Xc", "XC").replace("Xd", "XD")}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </SelectRoot>
              </label>
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>ψ₂</span>
                <NumberFieldRoot
                  value={psi2}
                  min={0}
                  max={1}
                  step={0.1}
                  onValueChange={(v) => {
                    if (v !== null) setPsi2(Math.max(0, Math.min(1, v)));
                  }}
                >
                  <NumberFieldInput aria-label="ψ₂" className="h-7 w-20 px-1 text-right" />
                </NumberFieldRoot>
              </label>
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>D (m)</span>
                <NumberFieldRoot
                  value={foundationDepth}
                  min={0.5}
                  step={0.1}
                  onValueChange={(v) => {
                    if (v !== null) setFoundationDepth(Math.max(0.5, v));
                  }}
                >
                  <NumberFieldInput aria-label="D (m)" className="h-7 w-20 px-1 text-right" />
                </NumberFieldRoot>
              </label>
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>φ' (°)</span>
                <NumberFieldRoot
                  value={soilPhi}
                  min={0}
                  step={1}
                  onValueChange={(v) => {
                    if (v !== null) setSoilPhi(Math.max(0, v));
                  }}
                >
                  <NumberFieldInput aria-label="φ' (°)" className="h-7 w-20 px-1 text-right" />
                </NumberFieldRoot>
              </label>
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>γ (kN/m³)</span>
                <NumberFieldRoot
                  value={soilGamma}
                  min={10}
                  step={0.5}
                  onValueChange={(v) => {
                    if (v !== null) setSoilGamma(Math.max(10, v));
                  }}
                >
                  <NumberFieldInput aria-label="γ (kN/m³)" className="h-7 w-20 px-1 text-right" />
                </NumberFieldRoot>
              </label>
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>γ_sat (kN/m³)</span>
                <NumberFieldRoot
                  value={soilGammaSat}
                  min={10}
                  step={0.5}
                  onValueChange={(v) => {
                    if (v !== null) setSoilGammaSat(Math.max(10, v));
                  }}
                >
                  <NumberFieldInput aria-label="γ_sat (kN/m³)" className="h-7 w-20 px-1 text-right" />
                </NumberFieldRoot>
              </label>
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>c' (kPa)</span>
                <NumberFieldRoot
                  value={soilC}
                  min={0}
                  step={1}
                  onValueChange={(v) => {
                    if (v !== null) setSoilC(Math.max(0, v));
                  }}
                >
                  <NumberFieldInput aria-label="c' (kPa)" className="h-7 w-20 px-1 text-right" />
                </NumberFieldRoot>
              </label>
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>
                  <Trans>Épaisseur couche (m)</Trans>
                </span>
                <NumberFieldRoot
                  value={soilThickness}
                  min={1}
                  step={0.5}
                  onValueChange={(v) => {
                    if (v !== null) setSoilThickness(Math.max(1, v));
                  }}
                >
                  <NumberFieldInput aria-label="Épaisseur couche (m)" className="h-7 w-20 px-1 text-right" />
                </NumberFieldRoot>
              </label>
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>
                  <Trans>Nappe (m)</Trans>
                </span>
                <NumberFieldRoot
                  value={waterDepth}
                  min={0}
                  step={0.5}
                  onValueChange={(v) => {
                    if (v !== null) setWaterDepth(Math.max(0, v));
                  }}
                >
                  <NumberFieldInput aria-label="Nappe (m)" className="h-7 w-20 px-1 text-right" />
                </NumberFieldRoot>
              </label>
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>Es (MPa)</span>
                <NumberFieldRoot
                  value={es}
                  min={1}
                  step={1}
                  onValueChange={(v) => {
                    if (v !== null) setEs(Math.max(1, v));
                  }}
                >
                  <NumberFieldInput aria-label="Es (MPa)" className="h-7 w-20 px-1 text-right" />
                </NumberFieldRoot>
              </label>
            </div>

            {error !== null ? <p className="mt-3 text-[12px] text-red-600">{error}</p> : null}
            {busy && design === null ? (
              <p className="mt-3 text-[12px] text-ink-muted">
                <Trans>Dimensionnement en cours…</Trans>
              </p>
            ) : null}

            {design !== null ? (
              <div className="mt-4 min-h-0" data-testid="footing-clause-readout">
                <div className="flex items-center justify-between">
                  <h3 className="text-[13px] font-semibold text-ink-secondary">
                    <Trans>Vérification par clause</Trans>
                  </h3>
                  <CopyButton value={tsv} label={t`Copier TSV`} testId="footing-copy-tsv" />
                </div>
                {/* Utilisation pills. */}
                <div className="mt-2 flex flex-wrap gap-1.5" data-testid="footing-pills">
                  {pills.map((u) => (
                    <span
                      key={u.check}
                      data-testid="footing-utilisation-pill"
                      title={`${u.clause} — ${u.trace}`}
                      className={`rounded-xs border px-1.5 py-0.5 font-data text-[11px] ${
                        pillTone(u.ratio) === "fail"
                          ? "border-red-600/50 bg-red-600/10 text-red-700"
                          : pillTone(u.ratio) === "warn"
                            ? "border-amber-500/50 bg-amber-500/10 text-amber-700"
                            : "border-pass/40 bg-pass/10 text-pass-text"
                      }`}
                    >
                      {u.check} · {fr(u.ratio * 100, 0)} %
                    </span>
                  ))}
                </div>
                <dl className="mt-2 grid gap-x-4 gap-y-1">
                  {pills.map((u) => (
                    <div key={u.check} className="flex items-center gap-2">
                      <dt className="w-56 shrink-0 text-[11px] text-ink-secondary">
                        <span className="font-data block truncate text-[10px] text-ink-muted">
                          {u.clause}
                        </span>
                        {u.check}
                      </dt>
                      <div className="h-1.5 flex-1 rounded bg-panel-subtle" role="presentation">
                        <div
                          className="h-1.5 rounded"
                          style={{
                            width: `${Math.min(100, u.ratio * 100).toFixed(0)}%`,
                            background:
                              u.ratio > 1 ? "var(--color-svg-danger)" : u.ratio > 0.8 ? "var(--color-svg-warn)" : "var(--color-svg-ok)",
                          }}
                        />
                      </div>
                      <dd className="font-data w-16 shrink-0 text-right text-[11px] text-ink-primary">
                        {fr(u.ratio * 100, 1)} %
                      </dd>
                    </div>
                  ))}
                </dl>
                {design.punching !== null ? (
                  <p className="font-data mt-2 text-[10px] text-ink-muted">
                    Poinçonnement: β = {fr(design.punching.beta, 2)} · v_Ed ={" "}
                    {fr(design.punching.v_ed_mpa, 3)} MPa · u₁ = {fr(design.punching.u1_mm, 0)} mm
                  </p>
                ) : null}
                {design.flexure.map((f) => (
                  <p key={f.direction} className="font-data mt-1 text-[10px] text-ink-muted">
                    {f.direction}: M_Ed = {fr(f.m_ed_knm_m, 1)} kN·m/m · {f.bars.name} (
                    {fr(f.bars.as_prov_mm2, 0)} mm²/m) · MRd = {fr(f.m_rd_knm_m, 1)} kN·m/m
                  </p>
                ))}
                <div className="mt-2">
                  <StatusBadge
                    tone={
                      Math.max(...design.utilisations.map((u) => u.ratio), 0) <= 1 ? "pass" : "fail"
                    }
                    mono
                    testId="footing-max-utilisation"
                  >
                    {`η_max = ${fr(
                      Math.max(...design.utilisations.map((u) => u.ratio), 0),
                      2,
                    )} · ${design.concrete} · ${design.kind}`}
                  </StatusBadge>
                </div>
              </div>
            ) : null}
          </section>
        </div>
    </StudioModal>
  );
}

/** Header trigger (house pattern): the testid doubles as the Playwright opener. */
export function FootingStudioTrigger({ onOpen }: { onOpen: () => void }): ReactElement {
  return (
    <button
      type="button"
      data-testid="footing-studio-open"
      className="flex h-7 shrink-0 items-center rounded-sm border border-hairline bg-panel px-2 text-[12px] font-medium text-ink-secondary hover:bg-panel-subtle hover:text-ink-primary"
      onClick={onOpen}
    >
      <Trans>Studio semelles</Trans>
    </button>
  );
}
