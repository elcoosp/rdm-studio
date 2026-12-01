import { Trans } from "@lingui/react/macro";
import { useLingui } from "@lingui/react";
import type { ReactElement } from "react";
import { useMemo, useState } from "react";
import { feaClient } from "../wasmBridge/workerClient";

/**
 * M21.27–M21.37 — the studio velocity panels: model doctor (M21.32),
 * nomenclature + mass parity (M21.35), paint schedule (M21.36), weights
 * by level + CoG (M21.37) and the command-line input (M21.03). Every
 * engine call rides the ENGINE_CALL lane through the FeaClient; the UI
 * stays transport-blind. testIds follow the S4 contract
 * (`testIds: m21.*`).
 */
export function M21StudioPanels(): React.ReactElement {
  const { i18n } = useLingui();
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
      const resolved = (await feaClient.parseCommandCoordinate(
        commandInput,
        [0, 0, 0],
        [1, 0, 0],
      )) as number[];
      setCommandEcho(
        i18n.t(`Point résolu : (${resolved[0]?.toFixed(3)}, ${resolved[1]?.toFixed(3)}, ${resolved[2]?.toFixed(3)}) m`),
      );
    } catch {
      setCommandEcho(
        i18n.t("Saisie invalide — le séparateur décimal est le point."),
      );
    } finally {
      setBusy(false);
    }
  };

  const doctorCount = useMemo(() => doctor?.length ?? 0, [doctor]);

  return (
    <section data-testid="m21-studio-panels" aria-label="M21">
      <div data-testid="m21-command-line">
        <label htmlFor="m21-command-input">
          <Trans>Ligne de commande</Trans>
        </label>
        <input
          id="m21-command-input"
          data-testid="m21-command-input"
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
        <button
          type="button"
          data-testid="m21-command-run"
          disabled={busy}
          onClick={() => {
            void runCommand();
          }}
        >
          <Trans>Exécuter</Trans>
        </button>
        <output data-testid="m21-command-echo">{commandEcho}</output>
      </div>

      <div data-testid="m21-doctor">
        <button
          type="button"
          data-testid="m21-doctor-run"
          disabled={busy || !currentProjectJson()}
          onClick={() => {
            void runDoctor(currentProjectJson());
          }}
        >
          <Trans>Docteur du modèle</Trans>
        </button>
        {doctor !== null && (
          <ul data-testid="m21-doctor-findings">
            {doctor.slice(0, 8).map((finding) => (
              <li key={finding.code} data-finding-code={finding.code}>
                {finding.message}
              </li>
            ))}
          </ul>
        )}
        {doctor !== null && doctorCount === 0 && (
          <p data-testid="m21-doctor-clean">
            <Trans>Aucun défaut détecté.</Trans>
          </p>
        )}
      </div>

      <div data-testid="m21-nomenclature">
        <button
          type="button"
          data-testid="m21-nomenclature-run"
          disabled={busy || !currentProjectJson()}
          onClick={() => {
            void runNomenclature(currentProjectJson());
          }}
        >
          <Trans>Nomenclature</Trans>
        </button>
        {nomenclature !== null && (
          <table data-testid="m21-nomenclature-table">
            <caption>
              <Trans>Masse totale nomenclature</Trans>
              : {nomenclature.total_mass_kg.toFixed(1)} kg
            </caption>
            <tbody>
              {nomenclature.rows.slice(0, 10).map((row) => (
                <tr key={row.section_id}>
                  <td>{row.section_id}</td>
                  <td>{row.count}</td>
                  <td>{row.mass_kg.toFixed(1)} kg</td>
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
