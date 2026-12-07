import { Trans } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import { Badge, Button, Input, TooltipProvider } from "@rdm-studio/ui/primitives";
import { formatNumber } from "@rdm-studio/ui";
import { CornerDownLeft, ListChecks, Stethoscope, Terminal, X } from "lucide-react";
import type { ReactElement } from "react";
import { useEffect, useMemo, useRef, useState } from "react";
import { snapCandidates } from "@/modeling/cadTools";
import { useProjectStore } from "@/state/projectStore";
import { useViewportStore } from "@/state/viewportStore";
import { feaClient } from "@/wasmBridge/workerClient";

function formatDoctorFinding(f: DoctorFinding): { label: string; badge: string } {
  const n = f.subjects?.length ?? 0;
  switch (f.code) {
    case "zero-length":
      return {
        label: t`${n || 1} barre(s) de longueur nulle`,
        badge: t`longueur-nulle`,
      };
    case "duplicate-nodes":
      return {
        label: t`${n || 1} nœud(s) confondu(s) peuvent être fusionnés`,
        badge: t`nœuds-doublons`,
      };
    case "unconnected-node":
      return {
        label: t`${n || 1} nœud(s) isolé(s) sans barre connectée`,
        badge: t`nœud-isolé`,
      };
    case "dangling-reference":
      return {
        label: t`${n || 1} barre(s) référencent des nœuds inexistants`,
        badge: t`réf-orpheline`,
      };
    case "missing-supports":
      if (f.message.includes("no support at all")) {
        return {
          label: t`Aucun appui défini sur le modèle`,
          badge: t`sans-appui`,
        };
      }
      return {
        label: t`${n || 1} nœud(s) au sol sans liaison d'appui`,
        badge: t`appuis-manquants`,
      };
    case "unit-anomaly": {
      const m = /([0-9.]+)\s*m/.exec(f.message);
      const val = m?.[1] ?? "";
      return {
        label: f.message.includes("millimetres")
          ? t`Coordonnée maximale ${val} m — échelle probable en millimètres`
          : t`Coordonnée maximale ${val} m — échelle probable en kilomètres`,
        badge: t`anomalie-unité`,
      };
    }
    case "unknown-section":
      return {
        label: t`${n || 1} barre(s) référencent un profilé hors catalogue`,
        badge: t`profilé-inconnu`,
      };
    case "duplicate-member":
      return {
        label: t`${n || 1} barre(s) superposée(s) en doublon`,
        badge: t`barre-doublon`,
      };
    case "layer-orphan":
      return {
        label: t`${n || 1} entrée(s) de calque pointent vers des barres supprimées`,
        badge: t`calque-orphelin`,
      };
    case "unsplit-junction":
      return {
        label: t`${n || 1} barre(s) présentent une jonction en T/X non découpée`,
        badge: t`jonction-non-découpée`,
      };
    default:
      return { label: f.message, badge: f.code };
  }
}

export function M21StudioPanels(): ReactElement {
  const project = useProjectStore((s) => s.project);
  const cadUnitValue = useViewportStore((st) => st.cadUnitValue);
  const setCadUnitValue = useViewportStore((st) => st.setCadUnitValue);
  const cadFeedback = useViewportStore((st) => st.cadFeedback);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const [doctor, setDoctor] = useState<DoctorFinding[] | null>(null);
  const [doctorOpen, setDoctorOpen] = useState(false);
  const [nomenclature, setNomenclature] = useState<NomenclaturePayload | null>(null);
  const [nomenclatureOpen, setNomenclatureOpen] = useState(false);
  const [commandEcho, setCommandEcho] = useState("");
  const [commandInput, setCommandInput] = useState("@3,0,0");
  const [busy, setBusy] = useState(false);

  const resolveProjectJson = (): string => {
    const override = (globalThis as { __rdmProjectJson?: string }).__rdmProjectJson;
    return override && override.length > 0 ? override : JSON.stringify(project);
  };

  const sectionRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (!doctorOpen && !nomenclatureOpen) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setDoctorOpen(false);
        setNomenclatureOpen(false);
      }
    };
    const onPointerDown = (event: PointerEvent) => {
      if (sectionRef.current && !sectionRef.current.contains(event.target as Node)) {
        setDoctorOpen(false);
        setNomenclatureOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("pointerdown", onPointerDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("pointerdown", onPointerDown);
    };
  }, [doctorOpen, nomenclatureOpen]);

  useEffect(() => {
    const hasModel =
      project.structure.nodes.length > 0 ||
      Boolean((globalThis as { __rdmProjectJson?: string }).__rdmProjectJson);
    if (!hasModel) {
      setDoctor(null);
      return;
    }
    let cancelled = false;
    const timer = window.setTimeout(() => {
      void feaClient
        .modelDoctorFindings(resolveProjectJson())
        .then((findings) => {
          if (!cancelled) {
            setDoctor(findings as DoctorFinding[]);
          }
        })
        .catch(() => {});
    }, 120);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [project.structure]);

  const runDoctor = async (): Promise<void> => {
    if (doctorOpen) {
      setDoctorOpen(false);
      return;
    }
    const findings = (await feaClient.modelDoctorFindings(resolveProjectJson())) as DoctorFinding[];
    setDoctor(findings);
    setDoctorOpen(true);
    setNomenclatureOpen(false);
  };

  const runNomenclature = async (): Promise<void> => {
    if (nomenclatureOpen) {
      setNomenclatureOpen(false);
      return;
    }
    try {
      const payload = (await feaClient.nomenclatureRows(
        resolveProjectJson(),
      )) as NomenclaturePayload;
      setNomenclature(payload);
    } catch {
      const counts = new Map<string, number>();
      for (const b of project.structure.beams) {
        const key = b.section_id || "—";
        counts.set(key, (counts.get(key) ?? 0) + 1);
      }
      setNomenclature({
        total_mass_kg: 0,
        solver_source_mass_kg: 0,
        rows: Array.from(counts.entries()).map(([section_id, count]) => ({
          section_id,
          count,
          mass_kg: 0,
        })),
      });
    }
    setNomenclatureOpen(true);
    setDoctorOpen(false);
  };

  const runCommand = async (): Promise<void> => {
    setBusy(true);
    try {
      const resolved = (await feaClient.parseCommandCoordinate(
        commandInput,
        [0, 0, 0],
        [1, 0, 0],
      )) as number[];
      const x = formatNumber(resolved[0] ?? 0, 3);
      const y = formatNumber(resolved[1] ?? 0, 3);
      const z = formatNumber(resolved[2] ?? 0, 3);
      setCommandEcho(t`(${x}, ${y}, ${z}) m`);
    } catch {
      setCommandEcho(t`Syntaxe invalide (point décimal requis)`);
    } finally {
      setBusy(false);
    }
  };

  const doctorCount = useMemo(() => doctor?.length ?? 0, [doctor]);
  const snapsCount = useMemo(
    () =>
      snapCandidates(
        { nodes: project.structure.nodes, beams: project.structure.beams },
        { x: 0, y: 0, z: 0 },
        2,
      ).length,
    [project.structure.nodes, project.structure.beams],
  );
  const hasProject =
    project.structure.nodes.length > 0 ||
    Boolean((globalThis as { __rdmProjectJson?: string }).__rdmProjectJson);

  return (
    <section
      ref={sectionRef}
      data-testid="m21-studio-panels"
      aria-label={t`Barre de commande CAO`}
      className="relative z-20 flex h-8 shrink-0 items-center justify-between gap-2 border-b border-hairline bg-panel/95 px-2.5 backdrop-blur"
    >
      <style>{`
        @keyframes rdmPopoverEnter {
          from { opacity: 0; transform: translateY(-6px) scale(0.975); }
          to { opacity: 1; transform: translateY(0) scale(1); }
        }
        .rdm-popover-enter {
          animation: rdmPopoverEnter 180ms cubic-bezier(0.22, 1, 0.36, 1) both;
          will-change: transform, opacity;
        }
      `}</style>

      {doctorOpen && doctor !== null && (
        <div
          role="region"
          aria-label={t`Docteur du modèle`}
          className="rdm-popover-enter absolute top-full right-2.5 z-50 mt-1.5 w-[min(92vw,30rem)] origin-top-right rounded-lg border border-hairline bg-panel/98 p-3 shadow-[0_14px_34px_rgba(15,23,42,0.16)] backdrop-blur-md"
        >
          <div className="mb-2 flex items-center justify-between gap-2 border-b border-hairline pb-1.5">
            <div className="flex items-center gap-1.5 text-[12px] font-semibold text-ink-primary">
              <Stethoscope size={14} className="text-accent" aria-hidden />
              <span>
                <Trans>Docteur du modèle</Trans>
              </span>
              <Badge
                variant={doctorCount === 0 ? "pass" : "fail"}
                className="font-data text-[10px]"
              >
                {doctorCount}
              </Badge>
            </div>
            <button
              type="button"
              onClick={() => setDoctorOpen(false)}
              aria-label={t`Fermer`}
              className="rounded p-0.5 text-ink-muted hover:bg-panel-subtle hover:text-ink-primary"
            >
              <X size={14} />
            </button>
          </div>
          {doctorCount > 0 ? (
            <ul
              data-testid="m21-doctor-findings"
              className="max-h-40 space-y-1 overflow-y-auto text-[11.5px] text-fail-text"
            >
              {doctor.slice(0, 8).map((f) => {
                const localized = formatDoctorFinding(f);
                return (
                  <li
                    key={f.code}
                    data-finding-code={f.code}
                    className="flex items-start justify-between gap-2 rounded border border-fail-border bg-fail-bg px-2 py-1"
                  >
                    <span>{localized.label}</span>
                    <span className="font-data shrink-0 text-[10px] opacity-80">
                      {localized.badge}
                    </span>
                  </li>
                );
              })}
            </ul>
          ) : (
            <p
              data-testid="m21-doctor-clean"
              className="rounded border border-pass-border bg-pass-bg px-2.5 py-1.5 text-[11.5px] font-medium text-pass-text"
            >
              <Trans>Aucun défaut topologique détecté.</Trans>
            </p>
          )}
        </div>
      )}
      {nomenclatureOpen && nomenclature !== null && (
        <div
          role="region"
          aria-label={t`Nomenclature`}
          className="rdm-popover-enter absolute top-full right-2.5 z-50 mt-1.5 w-[min(92vw,28rem)] origin-top-right rounded-lg border border-hairline bg-panel/98 p-3 shadow-[0_14px_34px_rgba(15,23,42,0.16)] backdrop-blur-md"
        >
          <div className="mb-2 flex items-center justify-between gap-2 border-b border-hairline pb-1.5">
            <div className="flex items-center gap-1.5 text-[12px] font-semibold text-ink-primary">
              <ListChecks size={14} className="text-accent" aria-hidden />
              <span className="hidden sm:inline">
                <Trans>Nomenclature</Trans>
              </span>
              <span className="font-data rounded bg-canvas px-1.5 py-0.5 text-[11px] font-medium text-ink-secondary">
                {formatNumber(nomenclature.total_mass_kg, 1)} kg
              </span>
            </div>
            <button
              type="button"
              onClick={() => setNomenclatureOpen(false)}
              aria-label={t`Fermer`}
              className="rounded p-0.5 text-ink-muted hover:bg-panel-subtle hover:text-ink-primary"
            >
              <X size={14} />
            </button>
          </div>
          <div className="max-h-44 overflow-y-auto rounded border border-hairline bg-canvas">
            <table
              data-testid="m21-nomenclature-table"
              className="font-data w-full text-left text-[11.5px] tabular-nums text-ink-primary"
            >
              <caption className="sr-only">
                <Trans>Masse totale nomenclature</Trans>:{" "}
                {formatNumber(nomenclature.total_mass_kg, 1)} kg
              </caption>
              <thead className="border-b border-hairline bg-panel-subtle text-[10.5px] uppercase tracking-wider text-ink-muted">
                <tr>
                  <th className="px-2 py-1 font-medium">
                    <Trans>Profil</Trans>
                  </th>
                  <th className="px-2 py-1 text-right font-medium">
                    <Trans>Qté</Trans>
                  </th>
                  <th className="px-2 py-1 text-right font-medium">
                    <Trans>Masse</Trans>
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-hairline">
                {nomenclature.rows.slice(0, 12).map((row) => (
                  <tr key={row.section_id} className="hover:bg-panel/60">
                    <td className="px-2 py-1 font-medium">{row.section_id}</td>
                    <td className="px-2 py-1 text-right text-ink-secondary">{row.count}</td>
                    <td className="px-2 py-1 text-right font-semibold">
                      {formatNumber(row.mass_kg, 1)} kg
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      <TooltipProvider>
        <div className="flex w-full min-w-0 items-center justify-between gap-2">
          <div data-testid="m21-command-line" className="flex items-center gap-1">
            <button
              type="button"
              onClick={() => inputRef.current?.focus()}
              aria-label={t`Ligne de commande`}
              className="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded text-ink-muted hover:bg-panel-subtle hover:text-accent"
            >
              <Terminal size={13} aria-hidden />
            </button>
            <Input
              ref={inputRef}
              id="m21-command-input"
              data-testid="m21-command-input"
              aria-label={t`Ligne de commande`}
              placeholder="@3,0,0 · 6<45"
              className="w-20 border-0 bg-transparent px-1 shadow-none focus-visible:outline-none sm:w-24 xl:w-32"
              value={commandInput}
              onChange={(e) => setCommandInput(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") void runCommand();
                if (e.key === "Escape") {
                  setDoctorOpen(false);
                  setNomenclatureOpen(false);
                  e.currentTarget.blur();
                }
              }}
            />
            <Button
              type="button"
              variant="primary"
              size="xs"
              data-testid="m21-command-run"
              disabled={busy}
              aria-label={t`Exécuter la commande`}
              className="h-6 px-2 text-[11px]"
              onClick={() => void runCommand()}
            >
              <CornerDownLeft size={12} aria-hidden />
            </Button>
            {commandEcho ? (
              <output
                data-testid="m21-command-echo"
                className="font-data hidden max-w-44 truncate rounded bg-canvas px-1.5 py-0.5 text-[11px] text-ink-secondary lg:inline"
              >
                {commandEcho}
              </output>
            ) : (
              <output data-testid="m21-command-echo" className="sr-only" />
            )}
          </div>

          <div className="flex shrink-0 items-center gap-1">
            <div className="inline-flex h-6 items-center gap-1 rounded border border-hairline bg-canvas/80 px-1.5">
              <label
                htmlFor="cad-unit-value"
                className="hidden shrink-0 whitespace-nowrap text-[10.5px] font-medium text-ink-muted md:inline"
              >
                <Trans>Pas</Trans>
              </label>
              <Input
                id="cad-unit-value"
                size="xs"
                wrapperClassName="w-10 shrink-0"
                value={cadUnitValue}
                onChange={(e) => setCadUnitValue(e.target.value)}
                aria-label={t`Valeur unitaire`}
                className="h-5 border-0 px-0.5 text-center text-[11px] font-semibold shadow-none focus-visible:ring-1 focus-visible:ring-accent"
              />
              <span
                aria-live="polite"
                className="font-data hidden text-[10.5px] text-ink-muted sm:inline"
                data-testid="cad-feedback"
              >
                {cadFeedback ?? `${snapsCount} pts`}
              </span>
            </div>

            <span className="mx-0.5 h-3.5 w-px bg-hairline" aria-hidden />

            <div data-testid="m21-doctor" className="flex items-center">
              <button
                type="button"
                data-testid="m21-doctor-run"
                disabled={!hasProject}
                aria-expanded={doctorOpen}
                onClick={() => void runDoctor()}
                className={`inline-flex h-6 shrink-0 items-center gap-1 whitespace-nowrap rounded px-1.5 text-[11.5px] font-medium transition-colors disabled:cursor-not-allowed disabled:opacity-45 sm:px-2 ${doctorOpen ? "bg-accent-tint text-accent" : "text-ink-secondary hover:bg-panel-subtle hover:text-ink-primary"}`}
              >
                <Stethoscope size={13} className="text-ink-muted" aria-hidden />
                <span className="hidden sm:inline">
                  <Trans>Docteur</Trans>
                </span>
                {doctor !== null && (
                  <span
                    className={`font-data ml-0.5 rounded-full px-1.5 text-[10px] font-semibold ${doctorCount === 0 ? "bg-pass-bg text-pass-text" : "bg-fail-bg text-fail-text"}`}
                  >
                    {doctorCount}
                  </span>
                )}
              </button>
            </div>

            <div data-testid="m21-nomenclature" className="flex items-center">
              <button
                type="button"
                data-testid="m21-nomenclature-run"
                aria-label={t`Nomenclature`}
                disabled={!hasProject}
                aria-expanded={nomenclatureOpen}
                onClick={() => void runNomenclature()}
                className={`inline-flex h-6 shrink-0 items-center gap-1 whitespace-nowrap rounded px-1.5 text-[11.5px] font-medium transition-colors disabled:cursor-not-allowed disabled:opacity-45 sm:px-2 ${nomenclatureOpen ? "bg-accent-tint text-accent" : "text-ink-secondary hover:bg-panel-subtle hover:text-ink-primary"}`}
              >
                <ListChecks size={13} className="text-ink-muted" aria-hidden />
                <span className="hidden sm:inline">
                  <Trans>Nomenclature</Trans>
                </span>
              </button>
            </div>
          </div>
        </div>
      </TooltipProvider>
    </section>
  );
}

interface DoctorFinding {
  code: string;
  message: string;
  subjects: number[];
  severity: "Blocking" | "Warning";
  fixable: boolean;
}
interface NomenclaturePayload {
  rows: { section_id: string; count: number; mass_kg: number }[];
  total_mass_kg: number;
  solver_source_mass_kg: number;
}
