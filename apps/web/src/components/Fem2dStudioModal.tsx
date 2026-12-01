/**
 * M13.3 — Visual 2D FEM studio (`Plaques & Élasticité 2D`): plane stress /
 * plane strain (CST) and DKT Kirchhoff plate bending over the constrained
 * Delaunay mesher, rendered as an interactive SVG fringe viewport with a
 * 5-tier thermal spectrum, wireframe + principal-stress-crosses toggles and
 * a tabular telemetry readout. Strict SI units cross the worker boundary;
 * display conversions (mm, MPa, kN) stay here.
 */
import { useEffect, useMemo, useState } from "react";
import { Trans } from "@lingui/react/macro";
import { useLingui } from "@lingui/react";
import { t } from "@lingui/core/macro";
import { X } from "lucide-react";
import { DialogContent, DialogHeader, DialogRoot, DialogTitle } from "@rdm-studio/ui/primitives";
import { SegmentedControl } from "@rdm-studio/ui/interior";
import { SelectRoot, SelectContent, SelectItem, SelectTrigger } from "@rdm-studio/ui/primitives";
import { Switch } from "@rdm-studio/ui/primitives";
import { Input } from "@rdm-studio/ui/primitives";
import { feaClient, type Fem2dResult } from "../wasmBridge/workerClient";

// --- domain model (UI units: mm / MPa / kN — spec crosses as SI) ------------

/** Edge restraints surfaced in the UI (mirrors the Rust EdgeRestraint). */
const EDGE_OPTIONS = [
  { value: "free", label: "Libre" },
  { value: "fixed", label: "Encastrement" },
  { value: "pinned", label: "Appui simple" },
  { value: "roller_x", label: "Rouleau X" },
  { value: "roller_y", label: "Rouleau Y" },
  { value: "pressure", label: "Pression de bord" },
] as const;

type EdgeKind = (typeof EDGE_OPTIONS)[number]["value"];

const MATERIAL_DEFAULT = { e: 210e9, nu: 0.3 };

const MATERIALS: Record<string, { e: number; nu: number }> = {
  S235: { e: 210e9, nu: 0.3 },
  S355: { e: 210e9, nu: 0.3 },
  "C25/30": { e: 31.5e9, nu: 0.2 },
  "6061-T6": { e: 68.9e9, nu: 0.33 },
};

/** The 5-tier thermal spectrum (cobalt → cyan → emerald → amber → crimson). */
const FRINGE_TIERS = ["#1D4ED8", "#0891B2", "#10B981", "#F59E0B", "#DC2626"];

interface PresetDef {
  id: string;
  label: string;
  /** Default geometry (m) + hole diameter (m, null = no hole). */
  dims: { a: number; b: number; hole: number | null };
  /** Default thickness (mm) + mesh step (mm) for the preset scale. */
  tMm: number;
  hMaxMm: number;
  /** Default theory + edge restraints (Sud, Est, Nord, Ouest). */
  theory: "plane_stress" | "plane_strain" | "plate_bending";
  edges: [EdgeKind, EdgeKind, EdgeKind, EdgeKind];
  /** Loads: area pressure q (Pa, plate), tip point load (N, plane) or
   * uniaxial edge traction (Pa, plane). */
  load: { q: number; fy: number; traction: number };
}

const PRESET_DEFAULT: PresetDef = {
  id: "kirsch",
  label: "Plaque trouée (Kt Kirsch)",
  dims: { a: 0.4, b: 0.4, hole: 0.1 },
  tMm: 5,
  hMaxMm: 10,
  theory: "plane_stress",
  edges: ["roller_y", "pressure", "roller_x", "pressure"],
  load: { q: 0, fy: 0, traction: -1.0e6 },
};

/** Typed preset lookup (strict-TS safe — never returns undefined). */
function presetById(id: string): PresetDef {
  return PRESETS.find((p) => p.id === id) ?? PRESET_DEFAULT;
}

/** Initial modal state derived from the default preset (Kirsch). */
const PRESET_DEFAULT_SEED: {
  dims: { aMm: number; bMm: number; holeMm: number };
  tMm: number;
  hMaxMm: number;
  edges: [EdgeKind, EdgeKind, EdgeKind, EdgeKind];
  loadKn: number;
} = {
  dims: {
    aMm: Math.round(PRESET_DEFAULT.dims.a * 1e3),
    bMm: Math.round(PRESET_DEFAULT.dims.b * 1e3),
    holeMm: Math.round((PRESET_DEFAULT.dims.hole ?? 0) * 1e3),
  },
  tMm: PRESET_DEFAULT.tMm,
  hMaxMm: PRESET_DEFAULT.hMaxMm,
  edges: PRESET_DEFAULT.edges,
  loadKn: Math.abs(PRESET_DEFAULT.load.traction) / 1e3,
};

const PRESETS: PresetDef[] = [
  {
    id: "kirsch",
    label: "Plaque trouée (Kt Kirsch)",
    dims: { a: 0.4, b: 0.4, hole: 0.1 },
    tMm: 5,
    hMaxMm: 10,
    theory: "plane_stress",
    edges: ["roller_y", "pressure", "roller_x", "pressure"],
    load: { q: 0, fy: 0, traction: -1.0e6 },
  },
  {
    id: "cantilever",
    label: "Console courte (Contrainte plane)",
    dims: { a: 0.5, b: 0.1, hole: null },
    tMm: 20,
    hMaxMm: 8,
    theory: "plane_stress",
    edges: ["fixed", "free", "free", "free"],
    load: { q: 0, fy: -10e3, traction: 0 },
  },
  {
    id: "slab",
    label: "Dalle rectangulaire appuyée (Flexion)",
    dims: { a: 2.0, b: 2.0, hole: null },
    tMm: 80,
    hMaxMm: 100,
    theory: "plate_bending",
    edges: ["pinned", "pinned", "pinned", "pinned"],
    load: { q: 10e3, fy: 0, traction: 0 },
  },
  {
    id: "baseplate",
    label: "Platine d'assise encastrée",
    dims: { a: 0.3, b: 0.2, hole: null },
    tMm: 20,
    hMaxMm: 12,
    theory: "plate_bending",
    edges: ["fixed", "free", "free", "free"],
    load: { q: 0, fy: -20e3, traction: 0 },
  },
];

const THEORY_OPTIONS = [
  { value: "plane_stress", label: "Contrainte plane" },
  { value: "plane_strain", label: "Déformation plane" },
  { value: "plate_bending", label: "Flexion de plaque" },
] as const;

type Theory = (typeof THEORY_OPTIONS)[number]["value"];

/** Fringe field selector per theory (label + slot in nodal_fields). */
function fieldsFor(theory: Theory): { value: string; label: string; slot: number }[] {
  if (theory === "plate_bending") {
    return [
      { value: "w", label: "Flèche w", slot: 0 },
      { value: "m_x", label: "Moment m_x", slot: 1 },
      { value: "m_y", label: "Moment m_y", slot: 2 },
      { value: "m_xy", label: "Moment m_xy", slot: 3 },
    ];
  }
  return [
    { value: "sigma_vm", label: "Von Mises σvM", slot: 0 },
    { value: "sigma_1", label: "Principale σ₁", slot: 1 },
    { value: "sigma_2", label: "Principale σ₂", slot: 2 },
  ];
}

/** Fringe tier color for a normalized value in [0, 1]. */
function tierColor(v: number): string {
  const clamped = Math.min(1, Math.max(0, v));
  return FRINGE_TIERS[Math.min(FRINGE_TIERS.length - 1, Math.floor(clamped * 5))] ?? "#10B981";
}

interface Fem2dSpecPayload {
  theory: string;
  element: string;
  outer: [number, number][];
  holes: [number, number][][];
  h_max: number;
  h_refine: number | null;
  thickness: number;
  material: { e: number; nu: number };
  edge_restraints: string[];
  edge_pressure: number;
  area_pressure: number;
  point_loads: { x: number; y: number; fx: number; fy: number; fz: number }[];
}

export function Fem2dStudioModal({ onClose }: { onClose: () => void }) {
  const { i18n } = useLingui();
  void i18n.locale;
  const [presetId, setPresetId] = useState("kirsch");
  const [theory, setTheory] = useState<Theory>("plane_stress");
  const preset = presetById(presetId);
  // Seeded from the default preset so the FIRST solve already carries the
  // preset geometry/loads (the re-seed effect only fires on preset change).
  const seed = PRESET_DEFAULT_SEED;
  const [dims, setDims] = useState(seed.dims);
  const [tMm, setTMm] = useState(seed.tMm);
  const [hMaxMm, setHMaxMm] = useState(seed.hMaxMm);
  const [material, setMaterial] = useState("S235");
  const [edges, setEdges] = useState<[EdgeKind, EdgeKind, EdgeKind, EdgeKind]>(seed.edges);
  const [loadKn, setLoadKn] = useState(seed.loadKn);
  const [field, setField] = useState("sigma_1");
  const [wireframe, setWireframe] = useState(true);
  const [crosses, setCrosses] = useState(false);
  const [result, setResult] = useState<Fem2dResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Preset switch: re-seed geometry, theory, restraints and loads.
  useEffect(() => {
    setDims({
      aMm: Math.round(preset.dims.a * 1e3),
      bMm: Math.round(preset.dims.b * 1e3),
      holeMm: preset.dims.hole === null ? 0 : Math.round(preset.dims.hole * 1e3),
    });
    setTheory(preset.theory);
    setTMm(preset.tMm);
    setHMaxMm(preset.hMaxMm);
    setEdges(preset.edges);
    setLoadKn(
      Math.abs(preset.load.q) > 0
        ? preset.load.q / 1e3
        : Math.abs(preset.load.traction) > 0
          ? Math.abs(preset.load.traction) / 1e3
          : Math.abs(preset.load.fy) / 1e3,
    );
    setField(preset.theory === "plate_bending" ? "w" : "sigma_1");
  }, [preset]);

  const spec = useMemo<Fem2dSpecPayload | null>(() => {
    const a = dims.aMm / 1e3;
    const b = dims.bMm / 1e3;
    const hole = dims.holeMm / 1e3;
    if (!(a > 0 && b > 0 && hMaxMm > 0 && tMm > 0)) {
      return null;
    }
    const outer: [number, number][] = [
      [-a / 2, -b / 2],
      [a / 2, -b / 2],
      [a / 2, b / 2],
      [-a / 2, b / 2],
    ];
    const holes: [number, number][][] = [];
    if (hole > 0 && hole < Math.min(a, b) / 2) {
      const ring: [number, number][] = [];
      for (let k = 0; k < 48; k += 1) {
        const th = (2 * Math.PI * k) / 48;
        ring.push([(hole / 2) * Math.cos(th), (hole / 2) * Math.sin(th)]);
      }
      holes.push(ring);
    }
    const mat = MATERIALS[material] ?? MATERIAL_DEFAULT;
    // Load routing per theory: plates take the area pressure q (or the
    // baseplate point load); plane models take the uniaxial edge traction
    // (negative = tension, pushing outward) or the tip point load.
    const isPlate = theory === "plate_bending";
    const areaPressure = isPlate && preset.id !== "baseplate" ? loadKn * 1e3 : 0;
    const tipLoad = preset.id === "cantilever" && !isPlate ? loadKn * 1e3 : 0;
    const edgePressure = !isPlate && edges.some((e) => e === "pressure") ? -loadKn * 1e3 : 0;
    return {
      theory,
      element: "cst",
      outer,
      holes,
      h_max: hMaxMm / 1e3,
      // Refinement band around the hole: half the coarse step, clamped to a
      // sane floor (h_max/10) so a tiny hole cannot explode the seed count.
      h_refine:
        holes.length > 0 ? Math.max(Math.min(hMaxMm / 1e3, hole) / 2, hMaxMm / 1e3 / 10) : null,
      thickness: tMm / 1e3,
      material: { e: mat.e, nu: mat.nu },
      edge_restraints: edges,
      edge_pressure: edgePressure,
      area_pressure: areaPressure,
      point_loads:
        tipLoad !== 0
          ? [{ x: a / 2, y: 0.0, fx: 0, fy: tipLoad, fz: 0 }]
          : isPlate && preset.id === "baseplate"
            ? [{ x: 0, y: b / 2, fx: 0, fy: 0, fz: -loadKn * 1e3 }]
            : [],
    };
  }, [dims, hMaxMm, tMm, material, edges, theory, loadKn, preset]);

  useEffect(() => {
    if (spec === null) {
      return;
    }
    let cancelled = false;
    setBusy(true);
    setError(null);
    feaClient
      .solveFem2d(spec as unknown as Record<string, unknown>)
      .then((r) => {
        if (!cancelled) {
          setResult(r);
        }
      })
      .catch(() => {
        if (!cancelled) {
          setError(t`Le calcul 2D a échoué : vérifiez la géométrie et les appuis.`);
          setResult(null);
        }
      })
      .finally(() => {
        if (!cancelled) {
          setBusy(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [spec]);

  const fields = fieldsFor(theory);
  const activeField = fields.find((f) => f.value === field) ?? fields[0];

  // Fringe normalization over the selected nodal field (abs for moments).
  const fringe = useMemo(() => {
    if (result === null || activeField === undefined) {
      return null;
    }
    const slot = activeField.slot;
    const values = result.nodal_fields.map((n) => Math.abs(n[slot] ?? 0));
    const max = Math.max(...values, 1e-12);
    return { slot, max };
  }, [result, activeField]);

  // Axis-aligned projection bounds (m → viewport px).
  const bounds = useMemo(() => {
    if (result === null) {
      return null;
    }
    const xs = result.vertices.map((v) => v[0]);
    const ys = result.vertices.map((v) => v[1]);
    const pad = 0.04;
    const dx = Math.max(...xs) - Math.min(...xs);
    const dy = Math.max(...ys) - Math.min(...ys);
    return {
      minX: Math.min(...xs) - dx * pad,
      maxX: Math.max(...xs) + dx * pad,
      minY: Math.min(...ys) - dy * pad,
      maxY: Math.max(...ys) + dy * pad,
    };
  }, [result]);

  const toSvg = (x: number, y: number): [number, number] | null => {
    if (bounds === null) {
      return null;
    }
    return [x - bounds.minX, bounds.maxY - y];
  };

  const displayValue = (raw: number): string => {
    if (theory === "plate_bending") {
      return field === "w" ? `${(raw * 1e3).toFixed(3)} mm` : `${raw.toFixed(2)} N·m/m`;
    }
    return `${(raw / 1e6).toFixed(2)} MPa`;
  };

  const fmtLen = (v: number): string =>
    Math.abs(v) < 1e-3 ? `${(v * 1e3).toFixed(3)} mm` : `${v.toFixed(4)} m`;

  return (
    <DialogRoot open onOpenChange={(next) => (next ? undefined : onClose())}>
      <DialogContent
        className="flex max-h-[92dvh] w-[min(1040px,95vw)] max-w-none flex-col gap-0 overflow-hidden rounded-lg border-hairline bg-panel p-0"
        data-testid="fem2d-studio"
      >
        <DialogHeader className="hidden">
          <DialogTitle>
            <Trans>Plaques & Élasticité 2D</Trans>
          </DialogTitle>
        </DialogHeader>
        <div className="flex items-center justify-between border-b border-hairline px-5 py-3">
          <div className="min-w-0">
            <h2 className="text-[15px] font-semibold text-ink-primary">
              <Trans>Plaques & Élasticité 2D</Trans>
            </h2>
            <p className="text-[11px] text-ink-secondary">
              {t`Contrainte plane · Déformation plane · Flexion DKT — maillage Delaunay contraint, calcul local WASM`}
            </p>
          </div>
          <button
            type="button"
            aria-label={t`Fermer`}
            data-testid="fem2d-close"
            className="flex h-7 w-7 items-center justify-center rounded-sm text-ink-secondary hover:bg-panel-subtle hover:text-ink-primary"
            onClick={onClose}
          >
            <X size={16} strokeWidth={1.5} aria-hidden />
          </button>
        </div>
        <div className="flex h-[600px] max-h-[78vh]">
          {/* Left column: presets, theory, geometry, material, edges, loads. */}
          <aside className="flex w-full flex-col gap-3 border-b border-hairline bg-canvas/60 px-4 py-3 md:w-[300px] md:shrink-0 md:overflow-y-auto md:border-b-0 md:border-r">
            <div className="flex flex-col gap-1">
              <span className="font-data text-[10px] font-semibold uppercase tracking-wider text-ink-muted">
                {t`Préconfigurations`}
              </span>
              <SelectRoot
                value={presetId}
                onValueChange={(v) => {
                  if (v !== null) {
                    setPresetId(v);
                  }
                }}
              >
                <SelectTrigger className="h-8 text-[12px]" data-testid="fem2d-preset">
                  <span className="min-w-0 truncate">
                    {PRESETS.find((p) => p.id === presetId)?.label ?? presetId}
                  </span>
                </SelectTrigger>
                <SelectContent>
                  {PRESETS.map((p) => (
                    <SelectItem key={p.id} value={p.id}>
                      {p.label}
                    </SelectItem>
                  ))}
                </SelectContent>
              </SelectRoot>
            </div>
            <SegmentedControl
              value={theory}
              onValueChange={(v) => setTheory(v as Theory)}
              options={THEORY_OPTIONS.map((o) => ({ value: o.value, label: o.label }))}
              data-testid="fem2d-theory"
            />
            <div className="grid grid-cols-2 gap-2">
              <label className="flex flex-col gap-1 text-[11px] text-ink-secondary">
                {t`Largeur a (mm)`}
                <Input
                  type="number"
                  className="h-8 text-[12px]"
                  value={dims.aMm}
                  min={20}
                  data-testid="fem2d-dim-a"
                  onChange={(e) => setDims((d) => ({ ...d, aMm: Number(e.target.value) }))}
                />
              </label>
              <label className="flex flex-col gap-1 text-[11px] text-ink-secondary">
                {t`Hauteur b (mm)`}
                <Input
                  type="number"
                  className="h-8 text-[12px]"
                  value={dims.bMm}
                  min={20}
                  data-testid="fem2d-dim-b"
                  onChange={(e) => setDims((d) => ({ ...d, bMm: Number(e.target.value) }))}
                />
              </label>
              <label className="flex flex-col gap-1 text-[11px] text-ink-secondary">
                {t`Ø trou (mm, 0 = sans)`}
                <Input
                  type="number"
                  className="h-8 text-[12px]"
                  value={dims.holeMm}
                  min={0}
                  data-testid="fem2d-dim-hole"
                  onChange={(e) => setDims((d) => ({ ...d, holeMm: Number(e.target.value) }))}
                />
              </label>
              <label className="flex flex-col gap-1 text-[11px] text-ink-secondary">
                {t`Épaisseur t (mm)`}
                <Input
                  type="number"
                  className="h-8 text-[12px]"
                  value={tMm}
                  min={1}
                  data-testid="fem2d-thickness"
                  onChange={(e) => setTMm(Number(e.target.value))}
                />
              </label>
              <label className="flex flex-col gap-1 text-[11px] text-ink-secondary">
                {t`Maillage h_max (mm)`}
                <Input
                  type="number"
                  className="h-8 text-[12px]"
                  value={hMaxMm}
                  min={1}
                  data-testid="fem2d-hmax"
                  onChange={(e) => setHMaxMm(Number(e.target.value))}
                />
              </label>
              <label className="flex flex-col gap-1 text-[11px] text-ink-secondary">
                {t`Matériau`}
                <SelectRoot
                  value={material}
                  onValueChange={(v) => {
                    if (v !== null) {
                      setMaterial(v);
                    }
                  }}
                >
                  <SelectTrigger className="h-8 text-[12px]" data-testid="fem2d-material">
                    <span className="min-w-0 truncate">{material}</span>
                  </SelectTrigger>
                  <SelectContent>
                    {Object.keys(MATERIALS).map((m) => (
                      <SelectItem key={m} value={m}>
                        {m}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </SelectRoot>
              </label>
            </div>
            <div className="flex flex-col gap-1">
              <span className="font-data text-[10px] font-semibold uppercase tracking-wider text-ink-muted">
                {t`Appuis de bord (Sud · Est · Nord · Ouest)`}
              </span>
              <div className="grid grid-cols-2 gap-2">
                {(["Sud", "Est", "Nord", "Ouest"] as const).map((side, idx) => (
                  <label key={side} className="flex flex-col gap-1 text-[10px] text-ink-secondary">
                    {side}
                    <SelectRoot
                      value={edges[idx]}
                      onValueChange={(v) => {
                        setEdges((prev) => {
                          const next = [...prev] as [EdgeKind, EdgeKind, EdgeKind, EdgeKind];
                          next[idx] = v as EdgeKind;
                          return next;
                        });
                      }}
                    >
                      <SelectTrigger className="h-7 text-[11px]" data-testid={`fem2d-edge-${idx}`}>
                        <span className="min-w-0 truncate">
                          {EDGE_OPTIONS.find((o) => o.value === edges[idx])?.label ?? edges[idx]}
                        </span>
                      </SelectTrigger>
                      <SelectContent>
                        {EDGE_OPTIONS.map((o) => (
                          <SelectItem key={o.value} value={o.value}>
                            {o.label}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </SelectRoot>
                  </label>
                ))}
              </div>
            </div>
            <label className="flex flex-col gap-1 text-[11px] text-ink-secondary">
              {theory === "plate_bending"
                ? preset.id === "baseplate"
                  ? t`Charge ponctuelle Fz (kN)`
                  : t`Pression répartie q (kPa)`
                : t`Champ de charge (kN ou MPa)`}
              <Input
                type="number"
                className="h-8 text-[12px]"
                value={loadKn}
                data-testid="fem2d-load"
                onChange={(e) => setLoadKn(Number(e.target.value))}
              />
            </label>
            <div className="mt-auto flex flex-col gap-2 border-t border-hairline pt-3">
              <label className="flex items-center justify-between text-[12px] text-ink-secondary">
                <Trans>Maillage (wireframe)</Trans>
                <Switch
                  checked={wireframe}
                  onCheckedChange={setWireframe}
                  data-testid="fem2d-wireframe"
                />
              </label>
              <label className="flex items-center justify-between text-[12px] text-ink-secondary">
                <Trans>Croix de contraintes principales</Trans>
                <Switch
                  checked={crosses}
                  onCheckedChange={setCrosses}
                  data-testid="fem2d-crosses"
                />
              </label>
            </div>
          </aside>
          {/* Right column: fringe viewport + legend + telemetry. */}
          <div className="relative flex min-w-0 flex-1 flex-col">
            <div className="flex items-center gap-2 border-b border-hairline px-4 py-2">
              <SelectRoot
                value={activeField?.value}
                onValueChange={(v) => {
                  if (v !== null) {
                    setField(v);
                  }
                }}
              >
                <SelectTrigger className="h-7 w-[220px] text-[12px]" data-testid="fem2d-field">
                  <span className="min-w-0 truncate">
                    {fields.find((f) => f.value === activeField?.value)?.label ??
                      activeField?.value}
                  </span>
                </SelectTrigger>
                <SelectContent>
                  {fields.map((f) => (
                    <SelectItem key={f.value} value={f.value}>
                      {f.label}
                    </SelectItem>
                  ))}
                </SelectContent>
              </SelectRoot>
              <span className="ml-auto font-data text-[11px] text-ink-muted">
                {busy
                  ? t`Calcul en cours…`
                  : `${result?.telemetry.n_nodes ?? 0} nœuds · ${result?.telemetry.n_elements ?? 0} triangles`}
              </span>
            </div>
            <div className="relative min-h-0 flex-1 bg-canvas" data-testid="fem2d-viewport">
              {result !== null && bounds !== null && fringe !== null ? (
                <svg
                  width="100%"
                  height="100%"
                  viewBox={`0 0 ${(bounds.maxX - bounds.minX) * 1e3} ${(bounds.maxY - bounds.minY) * 1e3}`}
                  preserveAspectRatio="xMidYMid meet"
                >
                  {result.triangles.map((tri, k) => {
                    const nodePx = (n: number): [number, number] => {
                      const v = result.vertices[n] ?? [0, 0];
                      const p = toSvg(v[0], v[1]) ?? [0, 0];
                      return [p[0] * 1e3, p[1] * 1e3];
                    };
                    const nodeField = (n: number): number => {
                      const row = result.nodal_fields[n] ?? [];
                      return Math.abs(row[fringe.slot] ?? 0);
                    };
                    const pts = tri
                      .map(nodePx)
                      .map(([x, y]) => `${x},${y}`)
                      .join(" ");
                    const avg = tri.reduce((acc, n) => acc + nodeField(n), 0) / 3;
                    const fill = tierColor(avg / fringe.max);
                    return (
                      <polygon
                        key={k}
                        points={pts}
                        fill={fill}
                        stroke={wireframe ? "rgba(255,255,255,0.55)" : "none"}
                        strokeWidth={wireframe ? 6 : 0}
                      />
                    );
                  })}
                  {crosses && theory !== "plate_bending"
                    ? result.vertices.map((v, n) => {
                        const row = result.nodal_fields[n] ?? [];
                        const s1 = row[1] ?? 0;
                        const theta = row[3] ?? 0;
                        const c = toSvg(v[0], v[1]);
                        if (c === null) {
                          return null;
                        }
                        const len = (Math.abs(s1) / Math.max(fringe.max, 1e-12)) * 0.018 * 1e3;
                        const dx = Math.cos(theta) * len;
                        const dy = -Math.sin(theta) * len;
                        return (
                          <g key={n} stroke="#0F172A" strokeWidth={5} opacity={0.7}>
                            <line
                              x1={c[0] * 1e3 - dx}
                              y1={c[1] * 1e3 - dy}
                              x2={c[0] * 1e3 + dx}
                              y2={c[1] * 1e3 + dy}
                            />
                            <line
                              x1={c[0] * 1e3 + dy}
                              y1={c[1] * 1e3 - dx}
                              x2={c[0] * 1e3 - dy}
                              y2={c[1] * 1e3 + dx}
                            />
                          </g>
                        );
                      })
                    : null}
                </svg>
              ) : (
                <div className="flex h-full items-center justify-center text-[12px] text-ink-muted">
                  {busy
                    ? t`Maillage & factorisation en cours…`
                    : (error ?? t`Configurez la géométrie pour lancer le calcul.`)}
                </div>
              )}
              {/* Legend colorbar (5-tier thermal spectrum). */}
              <div
                className="pointer-events-none absolute bottom-3 right-3 rounded-md border border-hairline bg-panel/95 p-2"
                data-testid="fem2d-legend"
              >
                <div
                  className="flex h-3 w-40 overflow-hidden rounded-sm"
                  data-testid="fem2d-legend-tiers"
                >
                  {FRINGE_TIERS.map((c) => (
                    <span key={c} className="flex-1" style={{ background: c }} />
                  ))}
                </div>
                <div className="font-data flex justify-between text-[9px] text-ink-secondary">
                  <span>0</span>
                  <span>
                    {fringe !== null
                      ? `${displayValue(fringe.max)} ${activeField?.label ?? ""}`
                      : ""}
                  </span>
                </div>
              </div>
            </div>
            {/* Tabular telemetry readout. */}
            <div className="border-t border-hairline px-4 py-2" data-testid="fem2d-telemetry">
              {result !== null ? (
                <table className="w-full text-[12px]">
                  <tbody>
                    <tr className="border-b border-hairline">
                      <td className="py-0.5 pr-3 text-ink-secondary">
                        <Trans>Déplacement crête u_max</Trans>
                      </td>
                      <td className="py-0.5 font-data font-medium">
                        {theory === "plate_bending"
                          ? fmtLen(result.telemetry.u_max)
                          : fmtLen(result.telemetry.u_max)}
                      </td>
                      <td className="py-0.5 pr-3 text-ink-secondary">
                        {theory === "plate_bending" ? (
                          <Trans>Moment crête m_max</Trans>
                        ) : (
                          <Trans>Von Mises crête σvM,max</Trans>
                        )}
                      </td>
                      <td className="py-0.5 font-data font-medium">
                        {theory === "plate_bending"
                          ? `${result.telemetry.m_max.toFixed(2)} N·m/m`
                          : `${(result.telemetry.sigma_vm_max / 1e6).toFixed(2)} MPa`}
                      </td>
                      <td className="py-0.5 pr-3 text-ink-secondary">
                        {/* serde_wasm_bindgen maps Option::None to undefined
                            — the guard must accept both null and undefined. */}
                        {result.telemetry.kt != null ? (
                          <Trans>Concentration Kt (Kirsch)</Trans>
                        ) : (
                          <Trans>Théorie</Trans>
                        )}
                      </td>
                      <td className="py-0.5 font-data font-medium">
                        {result.telemetry.kt != null
                          ? result.telemetry.kt.toFixed(3)
                          : result.theory === "plane_strain"
                            ? t`Déformation plane`
                            : t`Contrainte plane`}
                      </td>
                      <td className="py-0.5 pr-3 text-ink-secondary">
                        <Trans>Éléments</Trans>
                      </td>
                      <td className="py-0.5 font-data font-medium">
                        {result.telemetry.n_elements} ({result.element.toUpperCase()})
                      </td>
                    </tr>
                  </tbody>
                </table>
              ) : null}
            </div>
          </div>
        </div>
      </DialogContent>
    </DialogRoot>
  );
}
