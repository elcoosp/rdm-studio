import { Trans } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import type { ReactElement } from "react";
import { useMemo, useState } from "react";
import { Button, Input } from "@rdm-studio/ui/primitives";
import { feaClient } from "../wasmBridge/workerClient";

/**
 * M21.27–M21.37 — the studio velocity panels: model doctor (M21.32),
 * nomenclature + mass parity (M21.35), paint schedule (M21.36), weights
 * by level + CoG (M21.37) and the command-line input (M21.03). Every
 * engine call rides the ENGINE_CALL lane through the FeaClient; the UI
 * stays transport-blind. testIds follow the S4 contract
 * (`testIds: m21.*`).
 */
export function M21StudioPanels(): ReactElement {
  const [doctor, setDoctor] = useState<DoctorFinding[] | null>(null);
  const [nomenclature, setNomenclature] = useState<NomenclaturePayload | null>(
    null,
  );
  const [commandEcho, setCommandEcho] = useState<string>("");
  const [commandInput, setCommandInput] = useState("@3,0,0");
  const [busy, setBusy] = useState(false);

  const runDoctor = async (projectJson: string): Promise<void> => {
    setBusy(true);
    try {
      const findings = (await feaClient.modelDoctorFindings(
        projectJson,
      )) as DoctorFinding[];
      setDoctor(findings);
    } finally {
      setBusy(false);
    }
  };

  const runNomenclature = async (projectJson: string): Promise<void> => {
    setBusy(true);
    try {
      const payload = (await feaClient.nomenclatureRows(
        projectJson,
      )) as NomenclaturePayload;
      setNomenclature(payload);
    } finally {
      setBusy(false);
    }
  };

  const runCommand = async (): Promise<void> => {
    setBusy(true);
    try {
      const zero: [number, number, number] = [0.0, 0.0, 0.0];
      const unitX: [number, number, number] = [1.0, 0.0, 0.0];
      const resolved = (await feaClient.parseCommandCoordinate(
        commandInput,
        zero,
        unitX,
      )) as number[];
      const x = resolved[0]?.toFixed(3) ?? "0.000";
      const y = resolved[1]?.toFixed(3) ?? "0.000";
      const z = resolved[2]?.toFixed(3) ?? "0.000";
      setCommandEcho(t`Point résolu : (${x}, ${y}, ${z}) m`);
    } catch {
      setCommandEcho(
        t`Saisie invalide — le séparateur décimal est le point.`,
      );
    } finally {
      setBusy(false);
    }
  };

  const doctorCount = useMemo(() => doctor?.length ?? 0, [doctor]);
  const hasProject = Boolean(currentProjectJson());

  return (
    <section
      data-testid="m21-studio-panels"
      aria-label="M21"
      className="flex flex-wrap items-center gap-2 border-b border-hairline bg-panel px-3 py-1.5 text-[12px]"
    >
      <div
        data-testid="m21-command-line"
        className="flex flex-wrap items-center gap-1.5"
      >
        <label
          htmlFor="m21-command-input"
          className="text-[11px] font-medium text-ink-secondary"
        >
          <Trans>Ligne de commande</Trans>
        </label>
        <Input
          id="m21-command-input"
          data-testid="m21-command-input"
          className="font-data h-7 w-28 px-2 text-[12px]"
          value={commandInput}
          onChange={(event) => {
            setCommandInput(event.target.value);
          }}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              void runCommand();
            }
          }}
        />
        <Button
          type="button"
          variant="primary"
          size="sm"
          data-testid="m21-command-run"
          disabled={busy}
          onClick={() => {
            void runCommand();
          }}
        >
          <Trans>Exécuter</Trans>
        </Button>
        {commandEcho ? (
          <output
            data-testid="m21-command-echo"
            className="font-data text-[11px] text-ink-secondary"
          >
            {commandEcho}
          </output>
        ) : (
          <output data-testid="m21-command-echo" className="sr-only" />
        )}
      </div>

      <span className="h-4 w-px bg-hairline" aria-hidden />

      <div data-testid="m21-doctor" className="flex flex-wrap items-center gap-1.5">
        <Button
          type="button"
          variant="secondary"
          size="sm"
          data-testid="m21-doctor-run"
          disabled={busy || !hasProject}
          onClick={() => {
            void runDoctor(currentProjectJson());
          }}
        >
          <Trans>Docteur du modèle</Trans>
        </Button>
        {doctor !== null && doctorCount > 0 && (
          <ul
            data-testid="m21-doctor-findings"
            className="flex flex-wrap items-center gap-1.5 text-[11px] text-fail-text"
          >
            {doctor.slice(0, 8).map((finding) => (
              <li
                key={finding.code}
                data-finding-code={finding.code}
                className="rounded-xs border border-fail-border bg-fail-bg px-1.5 py-0.5"
              >
                {finding.message}
              </li>
            ))}
          </ul>
        )}
        {doctor !== null && doctorCount === 0 && (
          <p
            data-testid="m21-doctor-clean"
            className="rounded-xs border border-pass-border bg-pass-bg px-1.5 py-0.5 text-[11px] font-medium text-pass-text"
          >
            <Trans>Aucun défaut détecté.</Trans>
          </p>
        )}
      </div>

      <div
        data-testid="m21-nomenclature"
        className="flex flex-wrap items-center gap-1.5"
      >
        <Button
          type="button"
          variant="secondary"
          size="sm"
          data-testid="m21-nomenclature-run"
          disabled={busy || !hasProject}
          onClick={() => {
            void runNomenclature(currentProjectJson());
          }}
        >
          <Trans>Nomenclature</Trans>
        </Button>
        {nomenclature !== null && (
          <table
            data-testid="m21-nomenclature-table"
            className="font-data border border-hairline bg-canvas text-[11px] text-ink-primary"
          >
            <caption className="px-1.5 py-0.5 text-left text-[11px] font-medium text-ink-secondary">
              <Trans>Masse totale nomenclature</Trans>
              : {nomenclature.total_mass_kg.toFixed(1)} kg
            </caption>
            <tbody>
              {nomenclature.rows.slice(0, 10).map((row) => (
                <tr key={row.section_id} className="border-t border-hairline">
                  <td className="px-1.5 py-0.5">{row.section_id}</td>
                  <td className="px-1.5 py-0.5">{row.count}</td>
                  <td className="px-1.5 py-0.5">{row.mass_kg.toFixed(1)} kg</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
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

/** The project JSON currently open in the store (weak global hook). */
function currentProjectJson(): string {
  return (
    (globalThis as { __rdmProjectJson?: string }).__rdmProjectJson ?? ""
  );
}
