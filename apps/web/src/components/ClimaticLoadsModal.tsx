/**
 * M14.1 — Swiss Metrology climatic load generator (`Vent & Neige EN 1991`):
 * EN 1991-1-4 wind (terrain categories, peak velocity pressure `qp(z)`,
 * wall/roof `cpe,10` zones) and EN 1991-1-3 snow (zones A1..E, exposure
 * `Ce`, thermal `Ct`, `μ1/μ2` arrangements) projected onto the portal
 * members as tributary line loads (kN/m displayed, strict SI across the
 * worker boundary). One click injects the generated `W`/`S` loads into
 * the project (re-injection is idempotent: previous climatic loads are
 * replaced).
 */
import { useEffect, useMemo, useState } from "react";
import { Trans } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import { SegmentedControl, StudioModal } from "@rdm-studio/ui/interior";
import { Button, formatFr } from "@rdm-studio/ui";
import {
  SelectRoot,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@rdm-studio/ui/primitives";
import { NumberFieldRoot, NumberFieldInput } from "@rdm-studio/ui/primitives";
import { toast } from "sonner";
import {
  TerrainSeaIcon,
  TerrainOpenIcon,
  TerrainSuburbanIcon,
  TerrainUrbanIcon,
  SnowUndriftedIcon,
  SnowDriftedIcon,
} from "@rdm-studio/ui/icons";
import { useProjectStore, type LoadData } from "@/state/projectStore";
import { feaClient, type ClimateReport } from "@/wasmBridge/workerClient";

const TERRAINS = [
  {
    value: "0",
    label: (
      <span className="inline-flex items-center gap-1.5">
        <TerrainSeaIcon size={14} />0 — Mer, côte exposée
      </span>
    ),
  },
  {
    value: "I",
    label: (
      <span className="inline-flex items-center gap-1.5">
        <TerrainOpenIcon size={14} />I — plaines lacustres
      </span>
    ),
  },
  {
    value: "II",
    label: (
      <span className="inline-flex items-center gap-1.5">
        <TerrainOpenIcon size={14} />
        II — campagne ouverte
      </span>
    ),
  },
  {
    value: "III",
    label: (
      <span className="inline-flex items-center gap-1.5">
        <TerrainSuburbanIcon size={14} />
        III — obstacles fréquents
      </span>
    ),
  },
  {
    value: "IV",
    label: (
      <span className="inline-flex items-center gap-1.5">
        <TerrainUrbanIcon size={14} />
        IV — ville (h &gt; 15 m)
      </span>
    ),
  },
] as const;

const ZONES = ["A1", "A2", "B1", "B2", "C1", "C2", "D", "E"] as const;

const ARRANGEMENTS = [
  {
    value: "undrifted",
    label: (
      <span className="inline-flex items-center gap-1.5">
        <SnowUndriftedIcon size={14} />
        {t`Non-drangé (μ1 | μ1)`}
      </span>
    ),
  },
  {
    value: "drifted_left",
    label: (
      <span className="inline-flex items-center gap-1.5">
        <SnowDriftedIcon size={14} />
        {t`Drangé amont (0,5μ1 | μ1)`}
      </span>
    ),
  },
  {
    value: "drifted_right",
    label: (
      <span className="inline-flex items-center gap-1.5">
        <SnowDriftedIcon size={14} />
        {t`Drangé aval (μ1 | 0,5μ1)`}
      </span>
    ),
  },
] as const;

const fmt = formatFr;

/** Is this stored load one produced by the climatic generator? */
function isClimaticLoad(load: LoadData): boolean {
  return (load.case === "Wind" || load.case === "Snow") && load.kind === "Trapezoid";
}

export function ClimaticLoadsModal({ onClose }: { onClose: () => void }): React.ReactElement {
  const project = useProjectStore((st) => st.project);
  const loadProject = useProjectStore((st) => st.loadProject);
  const [vbMap, setVbMap] = useState(28);
  const [terrain, setTerrain] = useState<string>("II");
  const [windDir, setWindDir] = useState<"X" | "Y">("X");
  const [spacing, setSpacing] = useState(5);
  const [zone, setZone] = useState<string>("C1");
  const [skKpa, setSkKpa] = useState(0);
  const [ce, setCe] = useState(1);
  const [ct, setCt] = useState(1);
  const [arrangement, setArrangement] = useState<string>("undrifted");
  const [report, setReport] = useState<ClimateReport | null>(null);

  useEffect(() => {
    let cancelled = false;
    void feaClient
      .generateClimaticLoads(project, {
        wind: { vbMap, terrain, direction: windDir },
        snow: { zone, sk: skKpa * 1000, ce, ct, arrangement },
        frame_spacing_m: spacing,
      })
      .then((r) => {
        if (!cancelled) setReport(r);
      })
      .catch(() => {
        if (!cancelled) setReport(null);
      });
    return () => {
      cancelled = true;
    };
  }, [project, vbMap, terrain, windDir, spacing, zone, skKpa, ce, ct, arrangement]);

  const inject = (): void => {
    if (report === null || report.loads.length === 0) return;
    const kept = project.structure.loads.filter((l) => !isClimaticLoad(l));
    const generated = report.loads as unknown as LoadData[];
    loadProject({
      ...project,
      structure: { ...project.structure, loads: [...kept, ...generated] },
    });
    toast.success(`Charges climatiques injectées (${generated.length} charges réparties W/S)`, {
      description: "Cas Vent (W) et Neige (S) — EN 1991-1-3 / 1-4",
    });
    onClose();
  };

  const loadCount = useMemo(() => (report === null ? 0 : report.loads_preview.length), [report]);

  return (
    <StudioModal
      open
      onOpenChange={(next) => (!next ? onClose() : undefined)}
      title={t`Générateur Vent & Neige (EN 1991)`}
      size="lg"
      testId="climatic-loads-modal"
      footerLeft={
        <span
          className="font-data rounded-xs border border-hairline bg-panel-subtle px-1.5 py-0.5 text-[11px] text-ink-secondary"
          data-testid="climatic-load-count"
        >
          {loadCount} charges
        </span>
      }
      footerRight={
        <Button
          variant="primary"
          size="sm"
          type="button"
          data-testid="climatic-inject"
          disabled={report === null || report.loads.length === 0}
          onClick={inject}
        >
          <Trans>Injecter dans le modèle (1 clic)</Trans>
        </Button>
      }
    >
      <div className="grid gap-4 md:grid-cols-2">
        {/* EN 1991-1-4 wind column */}
        <section className="rounded-lg border border-hairline p-3">
          <h3 className="mb-2 text-[13px] font-semibold">
            <Trans>Vent — EN 1991-1-4</Trans>
          </h3>
          <label className="mb-2 flex items-center justify-between gap-2 text-xs">
            <span>
              <Trans>Vb,map (m/s)</Trans>
            </span>
            <NumberFieldRoot
              value={vbMap}
              min={15}
              max={45}
              step={1}
              onValueChange={(v) => {
                if (v !== null) setVbMap(v);
              }}
            >
              <NumberFieldInput
                aria-label="vb,map"
                className="font-data h-7 w-20 px-1.5 text-[12px]"
              />
            </NumberFieldRoot>
          </label>
          <label className="mb-2 flex items-center justify-between gap-2 text-xs">
            <span>
              <Trans>Catégorie de terrain</Trans>
            </span>
            <SelectRoot value={terrain} onValueChange={(v) => setTerrain(String(v))}>
              <SelectTrigger aria-label={t`Terrain`} className="h-7 w-auto gap-1 text-[12px]">
                <SelectValue>
                  {TERRAINS.find((o) => o.value === terrain)?.label ?? terrain}
                </SelectValue>
              </SelectTrigger>
              <SelectContent>
                {TERRAINS.map((option) => (
                  <SelectItem key={option.value} value={option.value}>
                    {option.label}
                  </SelectItem>
                ))}
              </SelectContent>
            </SelectRoot>
          </label>
          <label className="mb-2 flex items-center justify-between gap-2 text-xs">
            <span>
              <Trans>Entraxe portiques (m)</Trans>
            </span>
            <NumberFieldRoot
              value={spacing}
              min={1}
              max={12}
              step={0.5}
              onValueChange={(v) => {
                if (v !== null) setSpacing(v);
              }}
            >
              <NumberFieldInput
                aria-label="entraxe"
                className="font-data h-7 w-20 px-1.5 text-[12px]"
              />
            </NumberFieldRoot>
          </label>
          <div className="mt-1 flex items-center gap-2 text-xs">
            <span>
              <Trans>Direction du vent</Trans>
            </span>
            <SegmentedControl
              size="sm"
              label={t`Direction`}
              value={windDir}
              onValueChange={(v) => setWindDir(v === "Y" ? "Y" : "X")}
              options={[
                { value: "X", label: "X", testId: "wind-dir-x" },
                { value: "Y", label: "Y", testId: "wind-dir-y" },
              ]}
            />
          </div>
          {report !== null ? (
            <dl
              className="font-data mt-3 grid grid-cols-2 gap-x-3 gap-y-1 text-[11px]"
              data-testid="climatic-wind-summary"
            >
              <dt className="text-ink-muted">qb</dt>
              <dd className="text-right">{fmt(report.wind.qb / 1000)} kN/m²</dd>
              <dt className="text-ink-muted">qp(z)</dt>
              <dd className="text-right" data-testid="climatic-qp">
                {fmt(report.wind.qp / 1000)} kN/m²
              </dd>
              <dt className="text-ink-muted">cr(z)</dt>
              <dd className="text-right">{fmt(report.wind.cr)}</dd>
              <dt className="text-ink-muted">Iv(z)</dt>
              <dd className="text-right">{fmt(report.wind.iv)}</dd>
              <dt className="text-ink-muted">cpe,D</dt>
              <dd className="text-right">{fmt(report.walls.d)}</dd>
              <dt className="text-ink-muted">cpe,E</dt>
              <dd className="text-right">{fmt(report.walls.e)}</dd>
            </dl>
          ) : null}
        </section>
        {/* EN 1991-1-3 snow column */}
        <section className="rounded-lg border border-hairline p-3">
          <h3 className="mb-2 text-[13px] font-semibold">
            <Trans>Neige — EN 1991-1-3</Trans>
          </h3>
          <label className="mb-2 flex items-center justify-between gap-2 text-xs">
            <span>
              <Trans>Zone de neige</Trans>
            </span>
            <SelectRoot value={zone} onValueChange={(v) => setZone(String(v))}>
              <SelectTrigger aria-label={t`Zone`} className="h-7 w-auto gap-1 text-[12px]">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {ZONES.map((z) => (
                  <SelectItem key={z} value={z}>
                    {z}
                  </SelectItem>
                ))}
              </SelectContent>
            </SelectRoot>
          </label>
          <label className="mb-2 flex items-center justify-between gap-2 text-xs">
            <span>
              <Trans>sk explicite (kN/m²)</Trans>
            </span>
            <NumberFieldRoot
              value={skKpa}
              min={0}
              max={10}
              step={0.05}
              onValueChange={(v) => {
                if (v !== null) setSkKpa(v);
              }}
            >
              <NumberFieldInput aria-label="sk" className="font-data h-7 w-20 px-1.5 text-[12px]" />
            </NumberFieldRoot>
          </label>
          <label className="mb-2 flex items-center justify-between gap-2 text-xs">
            <span>Ce</span>
            <NumberFieldRoot
              value={ce}
              min={0.8}
              max={1.2}
              step={0.05}
              onValueChange={(v) => {
                if (v !== null) setCe(v);
              }}
            >
              <NumberFieldInput aria-label="Ce" className="font-data h-7 w-20 px-1.5 text-[12px]" />
            </NumberFieldRoot>
          </label>
          <label className="mb-2 flex items-center justify-between gap-2 text-xs">
            <span>Ct</span>
            <NumberFieldRoot
              value={ct}
              min={0.8}
              max={1.2}
              step={0.05}
              onValueChange={(v) => {
                if (v !== null) setCt(v);
              }}
            >
              <NumberFieldInput aria-label="Ct" className="font-data h-7 w-20 px-1.5 text-[12px]" />
            </NumberFieldRoot>
          </label>
          <label className="flex items-center justify-between gap-2 text-xs">
            <span>
              <Trans>Arrangement</Trans>
            </span>
            <SelectRoot value={arrangement} onValueChange={(v) => setArrangement(String(v))}>
              <SelectTrigger aria-label={t`Arrangement`} className="h-7 w-auto gap-1 text-[12px]">
                <SelectValue>
                  {ARRANGEMENTS.find((o) => o.value === arrangement)?.label ?? arrangement}
                </SelectValue>
              </SelectTrigger>
              <SelectContent>
                {ARRANGEMENTS.map((option) => (
                  <SelectItem key={option.value} value={option.value}>
                    {option.label}
                  </SelectItem>
                ))}
              </SelectContent>
            </SelectRoot>
          </label>
          {report !== null ? (
            <dl
              className="font-data mt-3 grid grid-cols-2 gap-x-3 gap-y-1 text-[11px]"
              data-testid="climatic-snow-summary"
            >
              <dt className="text-ink-muted">sk</dt>
              <dd className="text-right">{fmt(report.snow.sk / 1000)} kN/m²</dd>
              <dt className="text-ink-muted">s = μ·Ce·Ct·sk</dt>
              <dd className="text-right" data-testid="climatic-s">
                {fmt(report.snow.s / 1000)} kN/m²
              </dd>
              <dt className="text-ink-muted">μ1(α)</dt>
              <dd className="text-right">{fmt(report.snow.mu1)}</dd>
              <dt className="text-ink-muted">μ2(α)</dt>
              <dd className="text-right">{fmt(report.snow.mu2)}</dd>
              <dt className="text-ink-muted">α</dt>
              <dd className="text-right">{fmt(report.snow.alpha_deg, 1)}°</dd>
              <dt className="text-ink-muted">
                <Trans>Membres chargés</Trans>
              </dt>
              <dd className="text-right">
                {report.n_columns} + {report.n_roof_members}
              </dd>
            </dl>
          ) : null}
        </section>
      </div>
      {/* Generated line loads preview */}
      <section className="mt-3 rounded-lg border border-hairline p-3">
        <h3 className="mb-2 text-[13px] font-semibold">
          <Trans>Charges réparties générées (kN/m)</Trans>
        </h3>
        <div className="max-h-40 overflow-y-auto">
          <table className="w-full font-data text-[11px]" data-testid="climatic-loads-table">
            <thead className="sticky top-0 z-10 border-b border-hairline bg-panel text-left text-ink-muted">
              <tr>
                <th className="py-0.5 pr-2">Cas</th>
                <th className="py-0.5 pr-2">
                  <Trans>Membre</Trans>
                </th>
                <th className="py-0.5 pr-2">Zone</th>
                <th className="py-0.5 pr-2 text-right">w</th>
              </tr>
            </thead>
            <tbody>
              {(report?.loads_preview ?? []).length === 0 ? (
                <tr>
                  <td colSpan={4} className="py-3 font-sans text-[11.5px] text-ink-muted">
                    <Trans>
                      Aucun poteau vertical ni versant de toiture détecté sur ce modèle (poutre
                      plane à z = 0) — ouvrez un portique ou un hall en 3D pour projeter les charges
                      EN 1991.
                    </Trans>
                  </td>
                </tr>
              ) : (
                (report?.loads_preview ?? []).map((p, i) => (
                  <tr key={i} className="border-t border-hairline">
                    <td className="py-0.5 pr-2">{p.case}</td>
                    <td className="py-0.5 pr-2">P{p.beam_id}</td>
                    <td className="py-0.5 pr-2">{p.label}</td>
                    <td className="py-0.5 pr-2 text-right">{fmt(Math.abs(p.w) / 1000)}</td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </section>
    </StudioModal>
  );
}
