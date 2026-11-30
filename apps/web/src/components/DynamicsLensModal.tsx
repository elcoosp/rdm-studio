import { useEffect, useMemo, useRef, useState } from "react";
import type { ReactElement } from "react";
import { Trans } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import { CopyButton, SegmentedControl, SliderDetents, StatusBadge } from "@rdm-studio/ui/interior";
import {
  SelectContent,
  SelectItem,
  SelectRoot,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Checkbox } from "@/components/ui/checkbox";
import { DialogContent, DialogHeader, DialogRoot, DialogTitle } from "@/components/ui/dialog";
import uPlot from "uplot";
import "uplot/dist/uPlot.min.css";
import { useProjectStore } from "@/state/projectStore";
import { useLastReport, feaClient } from "@/wasmBridge/workerClient";
import type {
  AcceptanceReportDto,
  DynamicsResultDto,
  ProcessedRecordDto,
  SynthRecordDto,
} from "@/wasmBridge/workerClient";
import type { StageRenderOptions } from "@/state/stageStore";
import { useStageStore } from "@/state/stageStore";
import { computeModelMassKg } from "@/lib/resultsMath";
import { trackProductEvent } from "@/lib/productTelemetry";
import { toast } from "sonner";

/**
 * M16.15 + M16.16 — Lentille temporelle (time-history dynamics lens).
 *
 * A Swiss-Metrology dialog that runs the chunked Newmark engine
 * (`DYN_TIME_HISTORY` → `DYN_PROGRESS` poll loop → cancel) on the CURRENT
 * model through a **modal-superposition** mapping:
 *
 * - the persisted eigen-report (`modal_analysis`, already shown on Step 4)
 *   supplies the first `nModes` shapes φ̂ᵢ and frequencies fᵢ;
 * - lumped nodal masses mₙ = M_model / n_nodes (catalog areas × 7850 kg/m³)
 *   give the generalized properties M̂ᵢ = φ̂ᵢᵀMφ̂ᵢ (translational DOFs of the
 *   chosen direction) and L̂ᵢ = φ̂ᵢᵀMr;
 * - each dyn DOF is one mode normalized to unit modal mass: m_i = 1,
 *   k_i = ωᵢ², incidence ιᵢ = L̂ᵢ/√M̂ᵢ — the worker integrates
 *   `p_eff = −M·ι·a_g(t)` exactly (rdm-dyn `newmark.rs`), i.e. the classical
 *   modal equation ÿᵢ + 2ζωẏᵢ + ω²yᵢ = −Lᵢ·a_g(t);
 * - the physical field is reconstructed as u(t) = Σᵢ (φ̂ᵢ/√M̂ᵢ)·qᵢ(t) and fed
 *   to the persistent 3D stage (`StageRenderOptions.displacements`), the
 *   same deformed-shape path the eigen-mode animation uses;
 * - M16.16 member checks on peaks: the Acceleration elementary case is the
 *   spatial pattern; its demand is scaled by s(t) = ⟨u(t), u_Acc⟩/⟨u_Acc,
 *   u_Acc⟩, the peak ratio s* (at instant t*) times the ULS `Acc`
 *   multiplier gives peak N/M/V per member, checked against the ULS row
 *   resistances (Npl,Rd, MRd, Vpl,Rd) — every manual-check value is
 *   displayed so the governing check can be recomputed by hand.
 *
 * GLUE NOTE (wasmBridge): the record utilities ride the generic
 * `ENGINE_CALL` lane (`dyn_import_record`, `dyn_process_record`,
 * `dyn_synthesize_record`) and the chunked solve uses the dedicated
 * `solveDynamicsTimeHistory` / `cancelDynamics` client methods — exactly
 * the `DYN_TIME_HISTORY` / `CANCEL_DYN` / `DYN_PROGRESS` / `DYN_RESULT` /
 * `DYN_FAULT` / `DYN_CANCELLED` worker contract of
 * `bindings/rdm-wasm/README.md`.
 */

const GROUND_TYPES = ["A", "B", "C", "D", "E"] as const;
const DIRECTIONS = ["X", "Y", "Z"] as const;
/** Roadmap §3 cap: 4 000 integration steps within the storage contract. */
const MAX_STEPS = 4000;

type ProbeKind = "displacement" | "velocity" | "acceleration" | "absolute";

interface LensRecord {
  id: string;
  label: string;
  dt: number;
  /** Ground acceleration samples (m/s²). */
  accel: number[];
  pga: number;
  arias: number;
  acceptance: AcceptanceReportDto | null;
}

/** French decimal comma formatting (house display convention). */
const fr = (v: number, digits = 2): string => v.toFixed(digits).replace(".", ",");

/** Physical unit scale of an rdm-dyn `RecordUnit` → m/s² multiplier. */
function unitScale(unit: string): number {
  switch (unit) {
    case "G":
      return 9.81;
    case "CmPerS2":
    case "Gal":
      return 0.01;
    default:
      return 1;
  }
}

export function DynamicsLensModal({ open, onClose }: { open: boolean; onClose: () => void }) {
  const project = useProjectStore((s) => s.project);
  const lastReport = useLastReport();

  // ── record picker state ────────────────────────────────────────────────
  const [records, setRecords] = useState<LensRecord[]>([]);
  const [activeRecordId, setActiveRecordId] = useState<string>("");
  const [ground, setGround] = useState<(typeof GROUND_TYPES)[number]>("C");
  const [ag, setAg] = useState(2.5); // m/s² (≈ 0.25 g)
  const [seed, setSeed] = useState(20260401);
  const [recordBusy, setRecordBusy] = useState(false);
  const [recordError, setRecordError] = useState<string | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  // ── solver settings ────────────────────────────────────────────────────
  const [direction, setDirection] = useState<(typeof DIRECTIONS)[number]>("X");
  const [nModes, setNModes] = useState(3);
  const [zeta, setZeta] = useState(5); // % damping
  const [solving, setSolving] = useState(false);
  const [progress, setProgress] = useState<{ step: number; total_steps: number } | null>(null);
  const [solveError, setSolveError] = useState<string | null>(null);
  const [result, setResult] = useState<DynamicsResultDto | null>(null);

  // ── playback / plots ───────────────────────────────────────────────────
  const [playStep, setPlayStep] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [showEnvelope, setShowEnvelope] = useState(true);
  const [probeKind, setProbeKind] = useState<ProbeKind>("displacement");
  const recordHostRef = useRef<HTMLDivElement | null>(null);
  const recordPlotRef = useRef<uPlot | null>(null);
  const probeHostRef = useRef<HTMLDivElement | null>(null);
  const probePlotRef = useRef<uPlot | null>(null);

  // ── eigen basis (modal superposition mapping) ──────────────────────────
  const [modes, setModes] = useState<{ f: number; shape: number[] }[]>([]);
  const [areas, setAreas] = useState<Map<string, number>>(new Map());

  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    void (async () => {
      const [catalog, modalReport] = await Promise.all([
        feaClient.fetchCatalog().catch(() => null),
        feaClient.modalAnalysis(project, 6).catch(() => null),
      ]);
      if (cancelled) return;
      if (catalog !== null) {
        setAreas(
          new Map(catalog.sectionDims.filter((d) => d.a > 0).map((d) => [d.designation, d.a])),
        );
      }
      if (modalReport !== null && Array.isArray(modalReport.modes)) {
        setModes(
          modalReport.modes.slice(0, 6).map((m) => ({ f: m.frequency_hz, shape: m.displacements })),
        );
      } else {
        setModes([]);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [open, project]);

  /** Generate the EN 1998-1 spectrum-matched synthetic record. */
  const generateSynthetic = (): void => {
    setRecordBusy(true);
    setRecordError(null);
    feaClient
      .synthesizeDynRecord({ ground, ag_m_s2: ag, xi: 0.05, seed, duration_s: 24, dt: 0.005 })
      .then((dto: SynthRecordDto) => {
        const record: LensRecord = {
          id: `synth-${seed}-${records.length}`,
          label: `${t`Synthétique EN 1998`} · ${ground} · ag=${fr(ag, 2)} m/s² (#${seed})`,
          dt: dto.record.dt,
          accel: dto.record.accelerations.map((a) => a * unitScale(dto.record.unit)),
          pga:
            Math.max(...dto.record.accelerations.map((a) => Math.abs(a))) *
            unitScale(dto.record.unit),
          arias: 0,
          acceptance: dto.acceptance,
        };
        setRecords((prev) => [...prev, record]);
        setActiveRecordId(record.id);
      })
      .catch((e: unknown) => setRecordError(String(e)))
      .finally(() => setRecordBusy(false));
  };

  /** Import + process an external acceleration record (csv / AT2 / esm). */
  const importRecordFile = (file: File): void => {
    setRecordBusy(true);
    setRecordError(null);
    const reader = new FileReader();
    reader.onload = () => {
      const text = String(reader.result ?? "");
      feaClient
        .processDynRecord(text, "", "")
        .then((processed: ProcessedRecordDto) => {
          const record: LensRecord = {
            id: `imp-${records.length}-${file.name}`,
            label: `${file.name} · PGA=${fr(processed.pga, 2)} m/s²`,
            dt: processed.dt,
            accel: processed.accelerations,
            pga: processed.pga,
            arias: processed.arias_intensity,
            acceptance: null,
          };
          setRecords((prev) => [...prev, record]);
          setActiveRecordId(record.id);
        })
        .catch((e: unknown) => setRecordError(String(e)))
        .finally(() => setRecordBusy(false));
    };
    reader.onerror = () => {
      setRecordBusy(false);
      setRecordError(t`Lecture du fichier impossible`);
    };
    reader.readAsText(file);
  };

  const activeRecord = records.find((r) => r.id === activeRecordId) ?? null;

  // ── modal-superposition basis (see module doc) ─────────────────────────
  const basis = useMemo(() => {
    const nNodes = project.structure.nodes.length;
    const axisIndex = DIRECTIONS.indexOf(direction);
    const usable = modes.slice(0, Math.max(1, Math.min(nModes, modes.length)));
    if (nNodes === 0 || usable.length === 0) return null;
    const massKg = Math.max(computeModelMassKg(project, areas), 1e-3);
    const mNode = massKg / nNodes;
    const omega: number[] = [];
    const incidence: number[] = [];
    const normShapes: number[][] = []; // per mode, flat φ̂/√M̂ over 6n DOFs
    for (const mode of usable) {
      const w = 2 * Math.PI * Math.max(mode.f, 1e-6);
      let mGen = 0;
      let lGen = 0;
      for (let n = 0; n < nNodes; n++) {
        const phi = mode.shape[n * 6 + axisIndex] ?? 0;
        mGen += phi * phi * mNode;
        lGen += phi * mNode;
      }
      if (!(mGen > 0) || !Number.isFinite(mGen)) return null;
      const scale = 1 / Math.sqrt(mGen);
      omega.push(w);
      incidence.push(lGen * scale);
      normShapes.push(mode.shape.map((v) => v * scale));
    }
    // Probe DOF = the node that moves the most along the direction (roof).
    let refDof = axisIndex;
    let best = -1;
    for (let n = 0; n < nNodes; n++) {
      let energy = 0;
      for (let i = 0; i < normShapes.length; i++) {
        const v = normShapes[i]![n * 6 + axisIndex] ?? 0;
        energy += v * v;
      }
      if (energy > best) {
        best = energy;
        refDof = n * 6 + axisIndex;
      }
    }
    return { omega, incidence, normShapes, refDof, nModesUsed: normShapes.length };
  }, [project, areas, direction, modes, nModes]);

  // ── solve ──────────────────────────────────────────────────────────────
  const solve = (): void => {
    if (activeRecord === null || basis === null) return;
    const nSteps = Math.min(MAX_STEPS, activeRecord.accel.length - 1);
    if (nSteps < 1) return;
    const m = basis.nModesUsed;
    // Rayleigh ζ(ω) = α/(2ω) + βω/2 pinned at ω₁ and ω_m (ζ₁ = ζ_m = ζ).
    const w1 = basis.omega[0]!;
    const w2 = basis.omega[m - 1]!;
    const z = zeta / 100;
    let alpha = 2 * z * w1;
    let beta = 0;
    if (m > 1 && w2 !== w1) {
      beta = (2 * z * (w2 - w1)) / (w2 * w2 - w1 * w1);
      alpha = 2 * z * w1 - beta * w1 * w1;
    }
    const request = {
      problem: {
        ndof: m,
        stiffness: basis.omega.map((w, i) => ({ row: i, col: i, val: w * w })),
        mass_diag: basis.omega.map(() => 1),
        damping: { alpha, beta },
        probe_dofs: basis.omega.map((_, i) => i),
        support_dofs: [],
        incidence: basis.incidence,
        n_steps: nSteps,
        dt: activeRecord.dt,
      },
      excitation: { kind: "base", ground_accel: activeRecord.accel.slice(0, nSteps + 1) },
      window_steps: 250,
    };
    setSolving(true);
    setSolveError(null);
    setProgress({ step: 0, total_steps: nSteps });
    void trackProductEvent("dynamics_solve_started", { n_modes: m, n_steps: nSteps });
    feaClient
      .solveDynamicsTimeHistory(JSON.stringify(request), (p) => setProgress({ ...p }))
      .then((r) => {
        setResult(r);
        setPlayStep(0);
        void toast.success(t`Solve temporel terminé`, {
          description: `${r.n_steps} pas · Δt = ${fr(r.dt * 1000, 1)} ms · ${m} modes`,
        });
      })
      .catch((f: { message?: string }) => {
        setResult(null);
        setSolveError(f.message ?? "time history fault");
      })
      .finally(() => {
        setSolving(false);
        setProgress(null);
      });
  };

  const cancelSolve = (): void => {
    feaClient.cancelDynamics();
  };

  // ── physical probe history (Σᵢ φ̂ᵢ,ref·qᵢ/√M̂ᵢ) + envelope band ─────────
  const probeHistories = useMemo(() => {
    if (result === null || basis === null) return null;
    const m = basis.nModesUsed;
    const rows = result.n_steps + 1;
    const axisIndex = DIRECTIONS.indexOf(direction);
    const refDof = basis.refDof;
    const pick = (kind: ProbeKind): number[] =>
      kind === "displacement"
        ? result.probe_displacement
        : kind === "velocity"
          ? result.probe_velocity
          : kind === "acceleration"
            ? result.probe_acceleration
            : result.probe_absolute_acceleration;
    const out: Record<ProbeKind, Float64Array> = {
      displacement: new Float64Array(rows),
      velocity: new Float64Array(rows),
      acceleration: new Float64Array(rows),
      absolute: new Float64Array(rows),
    };
    for (const kind of ["displacement", "velocity", "acceleration", "absolute"] as const) {
      const src = pick(kind);
      const dst = out[kind];
      for (let t = 0; t < rows; t++) {
        let v = 0;
        for (let i = 0; i < m; i++) {
          v += (basis.normShapes[i]![refDof] ?? 0) * (src[t * m + i] ?? 0);
        }
        dst[t] = v;
      }
    }
    // Static reference: the Acceleration elementary case at the probe DOF.
    const accCase = lastReport?.cases.find((c) => c.code.toLowerCase().startsWith("acc")) ?? null;
    const staticRef = accCase !== null ? (accCase.displacements[refDof] ?? 0) : null;
    // Envelope band of the PHYSICAL probe history (exact min/max).
    const disp = out.displacement;
    let envMin = 0;
    let envMax = 0;
    for (const v of disp) {
      if (v < envMin) envMin = v;
      if (v > envMax) envMax = v;
    }
    void axisIndex;
    return { histories: out, staticRef, envMin, envMax };
  }, [result, basis, direction, lastReport]);

  // ── full-field displacement at one step (3D playback) ──────────────────
  const fieldAt = useMemo(() => {
    if (result === null || basis === null) return null;
    const m = basis.nModesUsed;
    const ndof = basis.normShapes[0]?.length ?? 0;
    return (step: number): number[] => {
      const out = Array.from<number>({ length: ndof }).fill(0);
      for (let i = 0; i < m; i++) {
        const q = result.probe_displacement[step * m + i] ?? 0;
        const shape = basis.normShapes[i]!;
        for (let d = 0; d < ndof; d++) {
          out[d] = (out[d] ?? 0) + (shape[d] ?? 0) * q;
        }
      }
      return out;
    };
  }, [result, basis]);

  /** Fixed deform scale from the peak-motion instant (no pulsing zoom). */
  const deformScale = useMemo(() => {
    if (fieldAt === null || result === null) return null;
    const m = basis?.nModesUsed ?? 1;
    const rows = result.n_steps + 1;
    let peak = 0;
    let peakStep = 0;
    for (let t = 0; t < rows; t++) {
      let mag = 0;
      for (let i = 0; i < m; i++) {
        const q = result.probe_displacement[t * m + i] ?? 0;
        mag += q * q;
      }
      if (mag > peak) {
        peak = mag;
        peakStep = t;
      }
    }
    const disp = fieldAt(peakStep);
    let maxDefl = 1e-12;
    for (let d = 0; d < disp.length; d += 6) {
      maxDefl = Math.max(
        maxDefl,
        Math.abs(disp[d]!),
        Math.abs(disp[d + 1]!),
        Math.abs(disp[d + 2]!),
      );
    }
    const modelExtent = project.structure.nodes.reduce(
      (mx, n) => Math.max(mx, Math.abs(n.x), Math.abs(n.y), Math.abs(n.z)),
      1,
    );
    return { scale: (0.05 * modelExtent) / maxDefl, peakStep };
  }, [fieldAt, result, basis, project]);

  // ── 3D stage takeover (same options path as the eigen-mode animation) ──
  const savedOptionsRef = useRef<{ key: string; getter: () => StageRenderOptions } | null>(null);
  useEffect(() => {
    if (result === null || deformScale === null || fieldAt === null || !open) return;
    const store = useStageStore.getState();
    if (
      savedOptionsRef.current === null &&
      store.slotKey !== null &&
      store.optionsGetter !== null
    ) {
      savedOptionsRef.current = { key: store.slotKey, getter: store.optionsGetter };
    }
    const key = useStageStore.getState().slotKey;
    if (key === null) return;
    const colorRatios = new Map<number, number>(project.structure.beams.map((b) => [b.id, 0.5]));
    const opts: StageRenderOptions = {
      displacements: fieldAt(playStep),
      deformScale: deformScale.scale,
      colorRatios,
    };
    store.setOptions(key, () => opts);
  }, [result, deformScale, fieldAt, playStep, open, project]);

  // Restore the route's own stage options on close/unmount.
  useEffect(() => {
    return () => {
      const saved = savedOptionsRef.current;
      savedOptionsRef.current = null;
      if (saved === null) return;
      const store = useStageStore.getState();
      if (store.slotKey === saved.key) {
        store.setOptions(saved.key, saved.getter);
      }
    };
  }, [open]);

  // ── 60 fps playback (M16.15) ───────────────────────────────────────────
  useEffect(() => {
    if (!playing || result === null) return;
    let raf = 0;
    let last = performance.now();
    const tick = (now: number) => {
      const elapsed = now - last;
      if (elapsed >= result.dt * 1000) {
        last = now;
        setPlayStep((s) => (s + 1 > result.n_steps ? 0 : s + 1));
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [playing, result]);

  // ── keyboard path: Space play/pause, ←/→ scrub, S solve ────────────────
  useEffect(() => {
    if (!open) return;
    const onKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      if (target !== null && ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName)) return;
      if (event.code === "Space") {
        event.preventDefault();
        setPlaying((p) => !p);
      } else if (event.key === "ArrowRight" && result !== null) {
        event.preventDefault();
        setPlaying(false);
        setPlayStep((s) => Math.min(result.n_steps, s + 1));
      } else if (event.key === "ArrowLeft" && result !== null) {
        event.preventDefault();
        setPlaying(false);
        setPlayStep((s) => Math.max(0, s - 1));
      } else if (event.key.toLowerCase() === "s") {
        event.preventDefault();
        solve();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- solve() is stable per render inputs
  }, [open, result, activeRecord, basis, direction, nModes, zeta]);

  // ── record plot (house uPlot style) ────────────────────────────────────
  useEffect(() => {
    const host = recordHostRef.current;
    if (!open || host === null || activeRecord === null) return;
    const n = activeRecord.accel.length;
    const width = Math.max(220, host.clientWidth);
    const opts: uPlot.Options = {
      width,
      height: 120,
      scales: { x: { time: false } },
      legend: { show: false },
      axes: [
        { label: "t (s)", font: "10px Inter, sans-serif", labelFont: "10px Inter, sans-serif" },
        {
          label: "a_g (m/s²)",
          size: 44,
          font: "10px Inter, sans-serif",
          labelFont: "10px Inter, sans-serif",
        },
      ],
      series: [{ label: "t" }, { label: "a_g", stroke: "#DC2626", width: 1.25 }],
    };
    const data: [Float64Array, Float64Array] = [
      Float64Array.from({ length: n }, (_, i) => i * activeRecord.dt),
      Float64Array.from(activeRecord.accel),
    ];
    const plot = new uPlot(opts, data, host);
    recordPlotRef.current = plot;
    return () => {
      plot.destroy();
      recordPlotRef.current = null;
    };
  }, [open, activeRecord]);

  // ── probe plot + envelope overlay ──────────────────────────────────────
  useEffect(() => {
    const host = probeHostRef.current;
    if (!open || host === null || probeHistories === null) return;
    const rows = probeHistories.histories.displacement.length;
    const width = Math.max(220, host.clientWidth);
    const labels: Record<ProbeKind, string> = {
      displacement: "u (mm)",
      velocity: "v (mm/s)",
      acceleration: "a (m/s²)",
      absolute: "a_abs (m/s²)",
    };
    const gain: Record<ProbeKind, number> = {
      displacement: 1000,
      velocity: 1000,
      acceleration: 1,
      absolute: 1,
    };
    const hist = probeHistories.histories[
      probeKind === "absolute" ? "absolute" : probeKind
    ] as Float64Array;
    const series: uPlot.Options["series"] = [
      { label: "t" },
      { label: labels[probeKind], stroke: "#1D4ED8", width: 1.5 },
    ];
    const data: [Float64Array, Float64Array, ...Float64Array[]] = [
      Float64Array.from({ length: rows }, (_, i) => i * (result?.dt ?? 0)),
      Float64Array.from(hist, (v) => v * gain[probeKind]),
    ];
    if (showEnvelope) {
      series.push({ label: "max", stroke: "#F59E0B", width: 1, dash: [4, 3] });
      series.push({ label: "min", stroke: "#F59E0B", width: 1, dash: [4, 3] });
      data.push(Float64Array.from({ length: rows }, () => probeHistories.envMax * gain[probeKind]));
      data.push(Float64Array.from({ length: rows }, () => probeHistories.envMin * gain[probeKind]));
    }
    if (probeKind === "displacement" && probeHistories.staticRef !== null) {
      series.push({ label: "statique", stroke: "#10B981", width: 1, dash: [2, 3] });
      data.push(
        Float64Array.from({ length: rows }, () => probeHistories.staticRef! * gain[probeKind]),
      );
    }
    const opts: uPlot.Options = {
      width,
      height: 168,
      scales: { x: { time: false } },
      legend: { show: false },
      axes: [
        { label: "t (s)", font: "10px Inter, sans-serif", labelFont: "10px Inter, sans-serif" },
        {
          label: labels[probeKind],
          size: 44,
          font: "10px Inter, sans-serif",
          labelFont: "10px Inter, sans-serif",
        },
      ],
      series,
    };
    const plot = new uPlot(opts, data as never, host);
    // Scrubber sync: draw the playhead line on top of the plot.
    probePlotRef.current = plot;
    return () => {
      plot.destroy();
      probePlotRef.current = null;
    };
  }, [open, probeHistories, probeKind, showEnvelope, result]);

  // ── M16.16: member checks on peaks (see module doc) ────────────────────
  const peakChecks = useMemo(() => {
    if (result === null || basis === null || fieldAt === null || lastReport === null) return null;
    const accCase = lastReport.cases.find((c) => c.code.toLowerCase().startsWith("acc")) ?? null;
    const uls = lastReport.combinations.find((c) => c.kind === "ULS") ?? null;
    if (accCase === null || uls === null) return null;
    const nNodes = project.structure.nodes.length;
    const ndof = nNodes * 6;
    // Shape-pattern scaling s(t) = ⟨u(t), u_Acc⟩ / ⟨u_Acc, u_Acc⟩.
    let denom = 0;
    for (let d = 0; d < ndof; d++) {
      const v = accCase.displacements[d] ?? 0;
      denom += v * v;
    }
    if (denom <= 1e-20) return null;
    const rows = result.n_steps + 1;
    let sStar = 0;
    let tStar = 0;
    for (let t = 0; t < rows; t += 1) {
      const disp = fieldAt(t);
      let num = 0;
      for (let d = 0; d < ndof; d++) {
        num += disp[d]! * (accCase.displacements[d] ?? 0);
      }
      const s = Math.abs(num / denom);
      if (s > sStar) {
        sStar = s;
        tStar = t;
      }
    }
    const accKey = uls.multipliers.find(([code]) => code.toLowerCase().startsWith("acc"));
    const kAcc = accKey?.[1] ?? 1;
    const perBeam = uls.beams.map((row) => {
      const f = accCase.beam_end_forces.slice(row.beam_id * 12, row.beam_id * 12 + 12);
      const demand = (idx: number): number => sStar * kAcc * Math.abs(f[idx] ?? 0);
      const nPeak = Math.max(demand(0), demand(6));
      const mPeak = Math.max(demand(4), demand(10), demand(5), demand(11));
      const vPeak = Math.max(demand(2), demand(8), demand(1), demand(7));
      const nRatio = row.n_pl_rd > 0 ? nPeak / row.n_pl_rd : 0;
      const mRatio = row.m_rd > 0 ? mPeak / row.m_rd : 0;
      const vRatio = row.v_pl_rd > 0 ? vPeak / row.v_pl_rd : 0;
      const ratio = Math.max(nRatio, mRatio, vRatio);
      return { beamId: row.beam_id, nPeak, mPeak, vPeak, nRatio, mRatio, vRatio, ratio };
    });
    perBeam.sort((a, b) => b.ratio - a.ratio);
    const governing = perBeam[0] ?? null;
    return {
      sStar,
      tStar,
      tStarS: tStar * result.dt,
      kAcc,
      perBeam,
      governing,
      pass: governing !== null && governing.ratio <= 1,
    };
  }, [result, basis, fieldAt, lastReport, project]);

  const progressPct =
    progress !== null && progress.total_steps > 0
      ? Math.round((progress.step / progress.total_steps) * 100)
      : 0;

  const tsv = useMemo(() => {
    if (peakChecks === null) return "";
    const lines = [
      ["Barre", "N* (kN)", "M* (kNm)", "V* (kN)", "N*/Npl", "M*/MRd", "V*/Vpl", "η", "Statut"].join(
        "\t",
      ),
      ...peakChecks.perBeam
        .slice(0, 12)
        .map((b) =>
          [
            `B${b.beamId}`,
            fr(b.nPeak / 1000, 1),
            fr(b.mPeak / 1000, 1),
            fr(b.vPeak / 1000, 1),
            fr(b.nRatio, 2),
            fr(b.mRatio, 2),
            fr(b.vRatio, 2),
            fr(b.ratio, 2),
            b.ratio <= 1 ? "OK" : "Dépassement",
          ].join("\t"),
        ),
    ];
    return lines.join("\n");
  }, [peakChecks]);

  if (!open) return <></>;
  const canSolve = activeRecord !== null && basis !== null && !solving;

  return (
    <DialogRoot open={open} onOpenChange={(next) => (next ? undefined : onClose())}>
      <DialogContent className="flex max-h-[92dvh] w-[min(1100px,94vw)] max-w-none flex-col gap-0 overflow-hidden p-0">
        <DialogHeader className="shrink-0 border-b border-hairline px-4 py-3">
          <DialogTitle className="text-[15px] font-semibold">
            <Trans>Lentille temporelle — analyse transitoire (Newmark)</Trans>
            <span className="font-data ml-2 text-[12px] text-ink-muted">M16.15</span>
          </DialogTitle>
        </DialogHeader>
        <div className="grid min-h-0 flex-1 grid-cols-1 overflow-y-auto lg:grid-cols-2 lg:overflow-hidden">
          {/* LEFT — record picker + solve + playback controls. */}
          <section className="min-h-0 space-y-3 overflow-y-auto border-b border-hairline p-4 lg:border-r lg:border-b-0">
            <div className="grid grid-cols-2 gap-2">
              <SegmentedControl
                className="w-full"
                label={t`Sol (EN 1998)`}
                value={ground}
                onValueChange={(next) => setGround(next as (typeof GROUND_TYPES)[number])}
                options={GROUND_TYPES.map((g) => ({
                  value: g,
                  label: g,
                  testId: `dynamics-ground-${g}`,
                }))}
              />
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>ag (m/s²)</span>
                <input
                  type="number"
                  className="font-data h-7 w-20 rounded-[4px] border border-hairline bg-panel px-1 text-right text-[12px]"
                  value={ag}
                  min={0.1}
                  max={10}
                  step={0.05}
                  onChange={(e) => setAg(Number(e.target.value) || 1)}
                />
              </label>
              <label className="flex items-center justify-between gap-2 text-[12px] text-ink-secondary">
                <span>
                  <Trans>Graine</Trans>
                </span>
                <input
                  type="number"
                  className="font-data h-7 w-24 rounded-[4px] border border-hairline bg-panel px-1 text-right text-[12px]"
                  value={seed}
                  min={1}
                  step={1}
                  onChange={(e) => setSeed(Math.max(1, Math.round(Number(e.target.value) || 1)))}
                />
              </label>
            </div>
            <div className="flex gap-2">
              <button
                type="button"
                className="flex-1 rounded-[4px] border border-hairline bg-panel px-2 py-1.5 text-xs font-semibold text-ink-secondary hover:bg-panel-subtle hover:text-accent"
                disabled={recordBusy}
                onClick={generateSynthetic}
              >
                <Trans>Générer un signal synthétique</Trans>
              </button>
              <button
                type="button"
                className="flex-1 rounded-[4px] border border-hairline bg-panel px-2 py-1.5 text-xs font-semibold text-ink-secondary hover:bg-panel-subtle hover:text-accent"
                disabled={recordBusy}
                onClick={() => fileInputRef.current?.click()}
              >
                <Trans>Importer un accélérogramme…</Trans>
              </button>
              <input
                ref={fileInputRef}
                type="file"
                accept=".csv,.at2,.esm,.txt,text/*"
                className="hidden"
                onChange={(e) => {
                  const file = e.target.files?.[0];
                  if (file !== undefined) importRecordFile(file);
                  e.target.value = "";
                }}
              />
            </div>
            <p className="text-[12px] text-ink-secondary">
              <Trans>Accélérogramme</Trans>
            </p>
            {/* Base UI Select (house rule: zero raw native selects). */}
            <SelectRoot
              value={activeRecordId}
              onValueChange={(next) => {
                if (next !== null) setActiveRecordId(next);
              }}
            >
              <SelectTrigger
                className="font-data h-8 w-full text-[12px]"
                data-testid="dynamics-record-select"
                aria-label={t`Accélérogramme`}
              >
                <SelectValue placeholder="—" />
              </SelectTrigger>
              <SelectContent>
                {records.map((r) => (
                  <SelectItem key={r.id} value={r.id}>
                    {r.label}
                  </SelectItem>
                ))}
              </SelectContent>
            </SelectRoot>
            <div ref={recordHostRef} data-testid="dynamics-record-plot" className="w-full" />
            {recordError !== null ? (
              <p className="text-[11px] text-red-600">{recordError}</p>
            ) : null}
            {activeRecord !== null && activeRecord.acceptance !== null ? (
              <div
                className="rounded-[8px] border border-hairline p-2"
                data-testid="dynamics-acceptance"
              >
                <div className="mb-1 flex items-center justify-between">
                  <p className="text-xs font-semibold">
                    <Trans>Rapport d'acceptation EN 1998-1 §3.2.3.1.2</Trans>
                  </p>
                  <StatusBadge tone={activeRecord.acceptance.pass ? "pass" : "fail"} mono>
                    {activeRecord.acceptance.pass ? "PASS" : "FAIL"}
                  </StatusBadge>
                </div>
                <dl className="font-data grid grid-cols-2 gap-x-3 gap-y-0.5 text-[11px]">
                  <div className="flex justify-between">
                    <dt className="text-ink-muted">D5–75</dt>
                    <dd>{fr(activeRecord.acceptance.stationary_duration_s, 1)} s</dd>
                  </div>
                  <div className="flex justify-between">
                    <dt className="text-ink-muted">PGA / cible</dt>
                    <dd>{fr(activeRecord.acceptance.pga_ratio, 2)}</dd>
                  </div>
                  <div className="flex justify-between">
                    <dt className="text-ink-muted">min Sa/Sa,cible</dt>
                    <dd>{fr(activeRecord.acceptance.min_spectrum_ratio, 2)}</dd>
                  </div>
                </dl>
              </div>
            ) : null}

            {/* Solver settings. */}
            <div className="grid grid-cols-3 gap-2">
              <SegmentedControl
                className="w-full"
                label={t`Direction`}
                value={direction}
                onValueChange={(next) => setDirection(next as (typeof DIRECTIONS)[number])}
                options={DIRECTIONS.map((d) => ({
                  value: d,
                  label: d,
                  testId: `dynamics-dir-${d}`,
                }))}
              />
              <label className="flex items-center justify-between gap-1 text-[12px] text-ink-secondary">
                <span>
                  <Trans>Modes</Trans>
                </span>
                <input
                  type="number"
                  className="font-data h-7 w-12 rounded-[4px] border border-hairline bg-panel px-1 text-right text-[12px]"
                  value={nModes}
                  min={1}
                  max={6}
                  onChange={(e) =>
                    setNModes(Math.max(1, Math.min(6, Math.round(Number(e.target.value) || 1))))
                  }
                />
              </label>
              <label className="flex items-center justify-between gap-1 text-[12px] text-ink-secondary">
                <span>ζ (%)</span>
                <input
                  type="number"
                  className="font-data h-7 w-12 rounded-[4px] border border-hairline bg-panel px-1 text-right text-[12px]"
                  value={zeta}
                  min={0}
                  max={30}
                  step={0.5}
                  onChange={(e) => setZeta(Math.max(0, Math.min(30, Number(e.target.value) || 0)))}
                />
              </label>
            </div>
            {basis === null ? (
              <p className="text-[11px] text-ink-muted">
                <Trans>Base modale indisponible — lancez un calcul sur l'étape 4.</Trans>
              </p>
            ) : (
              <p className="font-data text-[11px] text-ink-muted">
                f₁ = {fr(basis.omega[0]! / (2 * Math.PI), 2)} Hz · ι₁ = {fr(basis.incidence[0]!, 1)}{" "}
                · {basis.nModesUsed} DOF modaux
              </p>
            )}

            {/* Solve trigger + progress + cancel. */}
            <div className="flex items-center gap-2">
              <button
                type="button"
                className="flex-1 rounded-[4px] bg-accent px-3 py-1.5 text-xs font-semibold text-white hover:bg-accent/90 disabled:opacity-50"
                data-testid="dynamics-solve-start"
                disabled={!canSolve}
                onClick={solve}
              >
                {solving ? (
                  <Trans>Intégration en cours…</Trans>
                ) : (
                  <Trans>Lancer le solve temporel</Trans>
                )}
              </button>
              {solving ? (
                <button
                  type="button"
                  className="rounded-[4px] border border-hairline bg-panel px-2 py-1.5 text-xs font-semibold text-ink-secondary hover:text-red-600"
                  onClick={cancelSolve}
                >
                  <Trans>Annuler</Trans>
                </button>
              ) : null}
            </div>
            {progress !== null ? (
              <div data-testid="dynamics-progress" className="space-y-1">
                <div className="h-1.5 w-full rounded bg-panel-subtle" role="presentation">
                  <div
                    className="h-1.5 rounded bg-accent transition-[width]"
                    style={{ width: `${progressPct}%` }}
                  />
                </div>
                <p className="font-data text-[11px] text-ink-muted">
                  {progress.step} / {progress.total_steps} pas · {progressPct} %
                </p>
              </div>
            ) : null}
            {solveError !== null ? <p className="text-[11px] text-red-600">{solveError}</p> : null}

            {/* Playback. */}
            {result !== null ? (
              <div className="space-y-2 rounded-[8px] border border-hairline p-2">
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    className="rounded-[4px] border border-hairline bg-panel px-2 py-1 text-xs font-semibold text-accent hover:bg-panel-subtle"
                    data-testid="dynamics-play"
                    onClick={() => setPlaying((p) => !p)}
                  >
                    {playing ? <Trans>Pause</Trans> : <Trans>Lecture</Trans>}
                  </button>
                  <div data-testid="dynamics-scrubber" className="min-w-0 flex-1">
                    <SliderDetents
                      label={t`Curseur temporel`}
                      value={playStep}
                      min={0}
                      max={result.n_steps}
                      step={1}
                      detents={[]}
                      formatValue={(v) => `${fr(v * result.dt, 2)} s`}
                      onValueChange={(v) => {
                        setPlaying(false);
                        setPlayStep(Math.round(v));
                      }}
                    />
                  </div>
                  <span className="font-data w-20 shrink-0 text-right text-[11px] text-ink-muted">
                    {fr(playStep * result.dt, 2)} / {fr(result.n_steps * result.dt, 2)} s
                  </span>
                </div>
                <label className="flex cursor-pointer items-center gap-2 text-[12px] text-ink-secondary">
                  <Checkbox
                    data-testid="dynamics-envelope-toggle"
                    checked={showEnvelope}
                    onCheckedChange={(checked) => setShowEnvelope(checked === true)}
                  />
                  <span>
                    <Trans>Superposer l'enveloppe + référence statique</Trans>
                  </span>
                </label>
                <SegmentedControl
                  className="w-full"
                  label={t`Grandeur sondée`}
                  value={probeKind}
                  onValueChange={(next) => setProbeKind(next as ProbeKind)}
                  options={[
                    { value: "displacement", label: t`u (mm)`, testId: "dynamics-probe-u" },
                    { value: "velocity", label: t`v (mm/s)`, testId: "dynamics-probe-v" },
                    { value: "acceleration", label: t`a (m/s²)`, testId: "dynamics-probe-a" },
                    { value: "absolute", label: t`a_abs`, testId: "dynamics-probe-abs" },
                  ]}
                />
                <div ref={probeHostRef} data-testid="dynamics-probe-plot" className="w-full" />
                <p className="font-data text-[10px] text-ink-muted">
                  <Trans>Déformation exagérée ×</Trans> {fr(deformScale?.scale ?? 1, 0)} ·{" "}
                  <Trans>surcouche 3D temps réel</Trans> · <Trans>Espace = lecture/pause</Trans>
                </p>
              </div>
            ) : null}
          </section>

          {/* RIGHT — acceptance report of the solve + peak member checks. */}
          <section className="min-h-0 space-y-3 overflow-y-auto p-4">
            <h3 className="text-[13px] font-semibold text-ink-secondary">
              <Trans>Vérifications des barres aux pics (EN 1993-1-1)</Trans>
            </h3>
            {peakChecks === null ? (
              <p className="text-[12px] text-ink-muted">
                <Trans>
                  Lancez un solve : le cas Accélération sert de motif spatial, mis à l'échelle par
                  le pic de la réponse transitoire.
                </Trans>
              </p>
            ) : (
              <>
                <div className="flex flex-wrap items-center gap-2">
                  <StatusBadge
                    tone={peakChecks.pass ? "pass" : "fail"}
                    mono
                    testId="dynamics-peak-status"
                  >
                    {`η_max = ${fr(peakChecks.governing?.ratio ?? 0, 2)} · ${
                      peakChecks.pass ? t`Conforme au pic` : t`Dépassement au pic`
                    }`}
                  </StatusBadge>
                  <span className="font-data text-[11px] text-ink-muted">
                    s* = {fr(peakChecks.sStar, 3)} · t* = {fr(peakChecks.tStarS, 2)} s · k_Acc ={" "}
                    {fr(peakChecks.kAcc, 2)}
                  </span>
                  <CopyButton value={tsv} label={t`Copier pour Excel`} />
                </div>
                <div className="overflow-x-auto">
                  <table className="w-full font-mono text-[11px]">
                    <thead className="sticky top-0 z-10 border-b border-hairline bg-panel text-left text-ink-muted">
                      <tr>
                        <th className="py-0.5 pr-2">
                          <Trans>Barre</Trans>
                        </th>
                        <th className="py-0.5 pr-2">N* (kN)</th>
                        <th className="py-0.5 pr-2">M* (kN·m)</th>
                        <th className="py-0.5 pr-2">V* (kN)</th>
                        <th className="py-0.5 pr-2">N*/Npl</th>
                        <th className="py-0.5 pr-2">M*/MRd</th>
                        <th className="py-0.5 pr-2">V*/Vpl</th>
                        <th className="py-0.5 pr-2">η</th>
                      </tr>
                    </thead>
                    <tbody data-testid="dynamics-peak-table">
                      {peakChecks.perBeam.slice(0, 10).map((b) => (
                        <tr key={b.beamId} className="border-t border-hairline">
                          <td className="py-0.5 pr-2">B{b.beamId}</td>
                          <td className="py-0.5 pr-2">{fr(b.nPeak / 1000, 1)}</td>
                          <td className="py-0.5 pr-2">{fr(b.mPeak / 1000, 1)}</td>
                          <td className="py-0.5 pr-2">{fr(b.vPeak / 1000, 1)}</td>
                          <td className="py-0.5 pr-2">{fr(b.nRatio, 2)}</td>
                          <td className="py-0.5 pr-2">{fr(b.mRatio, 2)}</td>
                          <td className="py-0.5 pr-2">{fr(b.vRatio, 2)}</td>
                          <td
                            className={`py-0.5 pr-2 font-semibold ${
                              b.ratio > 1 ? "text-red-600" : "text-pass-text"
                            }`}
                          >
                            {fr(b.ratio, 2)}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
                <p className="text-[10px] text-ink-muted">
                  <Trans>
                    Vérification manuelle au pic : N* = s*·k_Acc·N_Acc, comparé à Npl,Rd / MRd /
                    Vpl,Rd de la combinaison ELU — les colonnes N*/M*/V* et les trois ratios
                    permettent de recomposer chaque ligne à la main.
                  </Trans>
                </p>
              </>
            )}

            {result !== null ? (
              <div className="rounded-[8px] border border-hairline p-2">
                <p className="mb-1 text-xs font-semibold">
                  <Trans>Enveloppes du solve (contrat results_version 1)</Trans>
                </p>
                <dl className="font-data grid grid-cols-2 gap-x-3 gap-y-0.5 text-[11px]">
                  <div className="flex justify-between">
                    <dt className="text-ink-muted">u_min/max (mm)</dt>
                    <dd>
                      {fr(probeHistories ? probeHistories.envMin * 1000 : 0, 2)} /{" "}
                      {fr(probeHistories ? probeHistories.envMax * 1000 : 0, 2)}
                    </dd>
                  </div>
                  <div className="flex justify-between">
                    <dt className="text-ink-muted">u_statique (mm)</dt>
                    <dd>{fr((probeHistories?.staticRef ?? 0) * 1000, 2)}</dd>
                  </div>
                  <div className="flex justify-between">
                    <dt className="text-ink-muted">pas · Δt</dt>
                    <dd>
                      {result.n_steps} · {fr(result.dt * 1000, 1)} ms
                    </dd>
                  </div>
                  <div className="flex justify-between">
                    <dt className="text-ink-muted">results_version</dt>
                    <dd>{result.results_version}</dd>
                  </div>
                </dl>
              </div>
            ) : null}
          </section>
        </div>
      </DialogContent>
    </DialogRoot>
  );
}

/** Header trigger (house pattern): the testid doubles as the Playwright opener. */
export function DynamicsTrigger({ onOpen }: { onOpen: () => void }): ReactElement {
  return (
    <button
      type="button"
      data-testid="dynamics-lens-open"
      className="flex h-7 shrink-0 items-center rounded-[4px] border border-hairline bg-panel px-2 text-[12px] font-medium text-ink-secondary hover:bg-panel-subtle hover:text-ink-primary"
      onClick={onOpen}
    >
      <Trans>Lentille temporelle</Trans>
    </button>
  );
}
