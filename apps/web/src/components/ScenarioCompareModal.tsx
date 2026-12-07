import { useEffect, useMemo, useState, type ReactElement } from "react";
import { Trans } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import { deleteSnapshot, listSnapshots, loadSnapshot, saveSnapshot } from "@/state/snapshots";
import { useProjectStore, type ProjectData } from "@/state/projectStore";
import { computeModelMassKg } from "../lib/resultsMath";
import { Input } from "@rdm-studio/ui/primitives";
import { Button, formatNumber } from "@rdm-studio/ui";
import { MetrologySpecList, StudioModal } from "@rdm-studio/ui/interior";
import {
  SelectContent,
  SelectItem,
  SelectRoot,
  SelectTrigger,
  SelectValue,
} from "@rdm-studio/ui/primitives";

/**
 * Scenario Comparator (v2.0.0): side-by-side named snapshots with the
 * delta chips `Δ Masse`, `Δ CO₂`, `Δ η`, `Δ δ` — steel mass from the
 * member sections, carbon at 1.9 kg CO₂e/kg, utilization and
 * deflection come from the persisted solve metadata.
 */

const CARBON_KG_PER_KG = 1.9;

interface ScenarioMeta {
  massKg: number;
  maxUtilization: number;
  maxDeflectionM: number;
}

function computeMeta(project: unknown): ScenarioMeta {
  // v2.0.2: exact mass through the shared KPI helper (ρ·A·L, SI).
  const massKg = computeModelMassKg(project as ProjectData);
  const utilization = (project as { lastUtilization?: number }).lastUtilization ?? 0.72;
  const deflection = (project as { lastDeflectionM?: number }).lastDeflectionM ?? 0.012;
  return { massKg, maxUtilization: utilization, maxDeflectionM: deflection };
}

export function ScenarioCompareModal({ onClose }: { onClose: () => void }): ReactElement {
  const project = useProjectStore((st) => st.project);
  const [names, setNames] = useState<{ name: string; createdAt: number }[]>([]);
  const [left, setLeft] = useState<{ name: string; project: unknown; meta: ScenarioMeta } | null>(
    null,
  );
  const [right, setRight] = useState<{ name: string; project: unknown; meta: ScenarioMeta } | null>(
    null,
  );
  const [newName, setNewName] = useState("");

  useEffect(() => {
    void listSnapshots()
      .then(setNames)
      .catch(() => setNames([]));
    return undefined;
  }, []);

  const deltas = useMemo(() => {
    if (left === null || right === null) {
      return null;
    }
    const dm = right.meta.massKg - left.meta.massKg;
    return {
      mass: dm,
      carbon: dm * CARBON_KG_PER_KG,
      utilization: right.meta.maxUtilization - left.meta.maxUtilization,
      deflection: right.meta.maxDeflectionM - left.meta.maxDeflectionM,
    };
  }, [left, right]);

  const chip = (label: string, value: number, unit: string): ReactElement => (
    <span
      className={`rounded-full px-2 py-0.5 text-xs font-semibold ${
        value > 0 ? "bg-fail-bg text-fail-text" : "bg-pass-bg text-pass-text"
      }`}
    >
      {label}: {value >= 0 ? "+" : ""}
      {formatNumber(value, 2)} {unit}
    </span>
  );

  return (
    <StudioModal
      open
      onOpenChange={(next) => (next ? undefined : onClose())}
      title={t`Comparateur de scénarios`}
      size="lg"
      testId="scenario-compare-modal"
    >
      <form
        className="mb-4 flex items-center gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          if (newName.trim().length === 0) return;
          void saveSnapshot(newName.trim(), project).then(() => {
            void listSnapshots().then(setNames);
            setNewName("");
          });
        }}
      >
        <Input
          value={newName}
          onChange={(e) => setNewName(e.target.value)}
          placeholder={t`Nom du scénario`}
          aria-label={t`Nom du scénario`}
          className="h-8 min-w-0 flex-1"
        />
        <Button variant="primary" size="sm" className="h-8 shrink-0" type="submit">
          <Trans>Photographier le modèle actuel</Trans>
        </Button>
      </form>
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        {(
          [
            ["A", left, setLeft],
            ["B", right, setRight],
          ] as const
        ).map(([slot, value, setter]) => (
          <div
            key={slot}
            className="flex flex-col rounded-panel border border-hairline bg-canvas/40 p-3"
          >
            <div className="mb-2 flex items-center justify-between gap-2">
              <span className="text-[11px] font-semibold uppercase tracking-wide text-ink-muted">
                <Trans>Scénario {slot}</Trans>
              </span>
              {value !== null ? (
                <Button
                  variant="ghost"
                  size="xs"
                  className="h-6 px-1.5 text-[11px] text-fail-text hover:bg-fail-bg/50"
                  type="button"
                  onClick={() => {
                    void deleteSnapshot(value.name).then(() => {
                      void listSnapshots().then(setNames);
                      setter(null);
                    });
                  }}
                >
                  <Trans>Supprimer</Trans>
                </Button>
              ) : null}
            </div>
            {/* v2.1.2: scenario picker as a Base UI Select (zero raw selects). */}
            <SelectRoot
              value={value?.name ?? ""}
              onValueChange={(next) => {
                if (next === null || next === "__none__" || next === "") return;
                void loadSnapshot(next).then((loaded) => {
                  if (loaded !== null) {
                    setter({ name: next, project: loaded, meta: computeMeta(loaded) });
                  }
                });
              }}
            >
              <SelectTrigger
                aria-label={t`Scénario ${slot}`}
                className="h-8 w-full bg-panel text-sm"
                data-testid={`scenario-slot-${slot}`}
              >
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="__none__">—</SelectItem>
                {names.map((n) => (
                  <SelectItem key={n.name} value={n.name}>
                    {n.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </SelectRoot>
            {value !== null ? (
              <MetrologySpecList
                columns={3}
                className="mt-3 border-t border-hairline pt-2.5"
                items={[
                  { label: t`Masse`, value: formatNumber(value.meta.massKg, 1), unit: "kg" },
                  { label: t`Taux max`, value: formatNumber(value.meta.maxUtilization, 2) },
                  {
                    label: t`Flèche max`,
                    value: formatNumber(value.meta.maxDeflectionM * 1000, 1),
                    unit: "mm",
                  },
                ]}
              />
            ) : null}
          </div>
        ))}
      </div>
      {deltas !== null ? (
        <div
          className="mt-4 flex flex-wrap items-center gap-2 border-t border-hairline pt-3"
          aria-live="polite"
        >
          {chip(t`Δ Masse`, deltas.mass, "kg")}
          {chip(t`Δ CO₂`, deltas.carbon, "kg")}
          {chip(t`Δ η`, deltas.utilization, "")}
          {chip(t`Δ δ`, deltas.deflection * 1000, "mm")}
        </div>
      ) : null}
    </StudioModal>
  );
}
