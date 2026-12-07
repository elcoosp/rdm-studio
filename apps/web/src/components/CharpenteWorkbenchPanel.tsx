import { Trans, useLingui } from "@lingui/react/macro";
import { Badge, Button, Label, Switch, Input } from "@rdm-studio/ui/primitives";
import {
  NumberFieldRoot,
  NumberFieldInput,
  SelectContent,
  SelectItem,
  SelectRoot,
  SelectTrigger,
  SelectValue,
} from "@rdm-studio/ui/primitives";
import { SteelJointIcon, ExecutionClassIcon, CorrosivityClassIcon } from "@rdm-studio/ui/icons";
import type { ReactElement } from "react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useProjectStore } from "@/state/projectStore";
import { feaClient } from "@/wasmBridge/workerClient";

/**
 * M22.34 — Charpente workbench panel (_Atelier charpente_): the steel-building
 * family tree (poteaux / traverses / pannes / contreventements) over the
 * current model, with family filters, batch selection, and the fabrication +
 * cost inputs the note de calcul and the optimiser consume.
 *
 * The family tree is computed Rust-side (`rdm_api::charpente::family_tree`
 * over `rdm_cad::charpente::classify_family`) and rides the `ENGINE_CALL`
 * lane through `FeaClient.familyTree`; the panel is a pure renderer that
 * never invents a member id, a Eurocode coefficient, or a €/kg default.
 */

const EXC_CLASSES = ["EXC1", "EXC2", "EXC3", "EXC4"] as const;
const CORROSIVITY_CLASSES = ["C1", "C2", "C3", "C4", "C5"] as const;

const FAMILY_KEYS = ["Poteaux", "Traverses", "Pannes", "Contreventements"] as const;
type FamilyKey = (typeof FAMILY_KEYS)[number];

const FAMILY_TESTIDS: Record<FamilyKey, string> = {
  Poteaux: "charpente-family-poteaux",
  Traverses: "charpente-family-traverses",
  Pannes: "charpente-family-pannes",
  Contreventements: "charpente-family-contreventements",
};

interface FamilyNodeDto {
  family: FamilyKey;
  member_ids: number[];
}
interface FamilyTreeResult {
  families: FamilyNodeDto[];
}

interface ConnectionCostRow {
  connection_type: string;
  unit_cost: number;
}

export function CharpenteWorkbenchPanel(): ReactElement {
  const { t } = useLingui();
  const project = useProjectStore((s) => s.project);
  const setCharpenteMeta = useProjectStore((s) => s.setCharpenteMeta);
  const setBeamSelection = useProjectStore((s) => s.setBeamSelection);

  const [tree, setTree] = useState<FamilyTreeResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [hidden, setHidden] = useState<Set<FamilyKey>>(new Set());

  const fabrication = project.structure.fabrication;
  const costPack = project.structure.cost_pack;
  const [excClass, setExcClass] = useState<string>(fabrication?.exc_class ?? "");
  const [corrosivity, setCorrosivity] = useState<string>(fabrication?.corrosivity_class ?? "");
  const [costOn, setCostOn] = useState<boolean>(costPack !== undefined);
  const [steelPerKg, setSteelPerKg] = useState<number>(costPack?.steel_cost_per_kg ?? 0);
  const [connections, setConnections] = useState<ConnectionCostRow[]>(
    costPack?.connection_costs ?? [],
  );
  const [connType, setConnType] = useState<string>("");
  const [connCost, setConnCost] = useState<number>(0);

  // Sync local inputs when the project's fabrication/cost_pack change
  // (load-project, undo/redo).
  useEffect(() => {
    setExcClass(project.structure.fabrication?.exc_class ?? "");
    setCorrosivity(project.structure.fabrication?.corrosivity_class ?? "");
    const cp = project.structure.cost_pack;
    setCostOn(cp !== undefined);
    setSteelPerKg(cp?.steel_cost_per_kg ?? 0);
    setConnections(cp?.connection_costs ?? []);
  }, [project.structure.fabrication, project.structure.cost_pack]);

  const projectRef = useRef(project);
  projectRef.current = project;

  const resolveProjectJson = useCallback((): string => {
    const override = (globalThis as { __rdmProjectJson?: string }).__rdmProjectJson;
    return override && override.length > 0 ? override : JSON.stringify(projectRef.current);
  }, []);

  const groupsKey = (project.structure.groups ?? []).map((g) => `${g.id}:${g.name}`).join("|");
  const groups = useMemo(
    () => (projectRef.current.structure.groups ?? []).map((g) => ({ id: g.id, name: g.name })),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [groupsKey],
  );

  const topologyKey = `${project.structure.nodes.length}:${project.structure.beams.length}`;

  const refreshTree = useCallback(async (): Promise<void> => {
    if (projectRef.current.structure.nodes.length === 0) {
      setTree(null);
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const result = (await feaClient.familyTree(resolveProjectJson(), groups)) as FamilyTreeResult;
      setTree(result);
    } catch (e) {
      setError(e instanceof Error ? e.message : t`Arbre indisponible`);
    } finally {
      setBusy(false);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [topologyKey, resolveProjectJson, groups, t]);

  useEffect(() => {
    void refreshTree();
  }, [refreshTree]);

  const byFamily = useMemo(() => {
    const map = new Map<FamilyKey, number[]>();
    for (const key of FAMILY_KEYS) map.set(key, []);
    for (const node of tree?.families ?? []) {
      if (map.has(node.family)) {
        map.set(node.family, node.member_ids);
      }
    }
    return map;
  }, [tree]);

  const totalMembers = useMemo(
    () => Array.from(byFamily.values()).reduce((acc, ids) => acc + ids.length, 0),
    [byFamily],
  );

  const selectFamily = (key: FamilyKey): void => {
    const ids = byFamily.get(key) ?? [];
    setBeamSelection(ids);
  };

  const toggleFilter = (key: FamilyKey): void => {
    setHidden((prev) => {
      const next = new Set(prev);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  };

  const addConnection = (): void => {
    const trimmed = connType.trim();
    if (trimmed === "" || connCost <= 0) return;
    setConnections((prev) => [
      ...prev.filter((c) => c.connection_type !== trimmed),
      { connection_type: trimmed, unit_cost: connCost },
    ]);
    setConnType("");
    setConnCost(0);
  };

  const removeConnection = (type: string): void => {
    setConnections((prev) => prev.filter((c) => c.connection_type !== type));
  };

  const applyMeta = (): void => {
    setCharpenteMeta({
      fabrication:
        excClass !== "" && corrosivity !== ""
          ? { exc_class: excClass, corrosivity_class: corrosivity }
          : undefined,
      cost_pack: costOn
        ? { steel_cost_per_kg: steelPerKg, connection_costs: connections }
        : undefined,
    });
  };

  return (
    <div data-testid="charpente-workbench" className="border-b border-hairline py-3.5">
      <h3 className="mb-2 flex items-center gap-1.5 text-xs font-medium text-ink-secondary">
        <SteelJointIcon size={16} />
        <Trans>Atelier charpente</Trans>
        {totalMembers > 0 && (
          <Badge size="sm" mono className="ml-auto">
            {totalMembers}
          </Badge>
        )}
      </h3>

      <div className="mb-2 flex flex-wrap gap-1" data-testid="charpente-family-tree">
        {FAMILY_KEYS.map((key) => {
          const count = (byFamily.get(key) ?? []).length;
          const isHidden = hidden.has(key);
          return (
            <Badge
              key={key}
              size="sm"
              variant={isHidden ? "neutral" : "accent"}
              data-testid={FAMILY_TESTIDS[key]}
              role="button"
              tabIndex={0}
              aria-pressed={!isHidden}
              aria-label={t`${key} — ${count} membres`}
              className="cursor-pointer select-none"
              onClick={() => toggleFilter(key)}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  toggleFilter(key);
                }
              }}
            >
              {key} · {count}
            </Badge>
          );
        })}
      </div>

      {error !== null ? (
        <p className="mb-2 text-[11.5px] text-fail-text">{error}</p>
      ) : (
        !busy &&
        totalMembers === 0 && (
          <p className="mb-2 text-[11.5px] text-ink-muted">
            <Trans>Aucun membre — générez une ossature ou un hall complet.</Trans>
          </p>
        )
      )}

      {totalMembers > 0 && (
        <ul className="mb-2 space-y-1">
          {FAMILY_KEYS.filter((k) => !hidden.has(k)).map((key) => {
            const ids = byFamily.get(key) ?? [];
            if (ids.length === 0) return null;
            return (
              <li
                key={key}
                className="flex items-center justify-between gap-2 rounded border border-hairline bg-canvas px-2 py-1 text-[11.5px]"
              >
                <span className="truncate text-ink-secondary">
                  {key} : <span className="font-data">{ids.slice(0, 12).join(", ")}</span>
                  {ids.length > 12 ? "…" : ""}
                </span>
                <Button
                  type="button"
                  size="xs"
                  variant="ghost"
                  data-testid="charpente-batch-select"
                  aria-label={t`Sélectionner la famille ${key}`}
                  onClick={() => selectFamily(key)}
                >
                  <Trans>Sélectionner</Trans>
                </Button>
              </li>
            );
          })}
        </ul>
      )}

      <div className="grid grid-cols-2 gap-2">
        <label className="flex flex-col gap-1 text-[11.5px] text-ink-secondary">
          <span>
            <Trans>Classe d'exécution (EN 1090-2)</Trans>
          </span>
          <SelectRoot value={excClass} onValueChange={(v) => setExcClass(v ?? "")}>
            <SelectTrigger data-testid="charpente-exc-class" aria-label={t`Classe d'exécution`}>
              <SelectValue placeholder={t`Aucun`} />
            </SelectTrigger>
            <SelectContent>
              {EXC_CLASSES.map((c) => (
                <SelectItem key={c} value={c}>
                  <span className="inline-flex items-center gap-1.5">
                    <ExecutionClassIcon size={14} />
                    {c}
                  </span>
                </SelectItem>
              ))}
            </SelectContent>
          </SelectRoot>
        </label>
        <label className="flex flex-col gap-1 text-[11.5px] text-ink-secondary">
          <span>
            <Trans>Classe de corrosivité (ISO 12944-5)</Trans>
          </span>
          <SelectRoot value={corrosivity} onValueChange={(v) => setCorrosivity(v ?? "")}>
            <SelectTrigger
              data-testid="charpente-corrosivity"
              aria-label={t`Classe de corrosivité`}
            >
              <SelectValue placeholder={t`Aucun`} />
            </SelectTrigger>
            <SelectContent>
              {CORROSIVITY_CLASSES.map((c) => (
                <SelectItem key={c} value={c}>
                  <span className="inline-flex items-center gap-1.5">
                    <CorrosivityClassIcon size={14} />
                    {c}
                  </span>
                </SelectItem>
              ))}
            </SelectContent>
          </SelectRoot>
        </label>
      </div>

      <div className="mt-2 rounded border border-hairline bg-canvas p-2">
        <div className="flex items-center justify-between gap-2">
          <Label className="text-[11.5px] font-medium text-ink-secondary">
            <Trans>Coût (opt-in)</Trans>
          </Label>
          <Switch
            checked={costOn}
            onCheckedChange={setCostOn}
            data-testid="charpente-cost-toggle"
            aria-label={t`Activer le coût`}
          />
        </div>
        {costOn && (
          <div className="mt-2 space-y-2">
            <label className="flex items-center gap-2 text-[11.5px] text-ink-secondary">
              <span className="w-28 shrink-0">
                <Trans>Acier (€/kg)</Trans>
              </span>
              <NumberFieldRoot
                value={steelPerKg}
                onValueChange={(v) => {
                  if (v !== null) setSteelPerKg(v);
                }}
                min={0}
                className="w-full"
              >
                <NumberFieldInput
                  data-testid="charpente-cost-steel-per-kg"
                  aria-label={t`Acier €/kg`}
                />
              </NumberFieldRoot>
            </label>
            <div className="flex items-center gap-2 text-[11.5px] text-ink-secondary">
              <Input
                mono={false}
                className="flex-1"
                value={connType}
                onChange={(e) => setConnType(e.target.value)}
                placeholder={t`Type d'assemblage`}
                aria-label={t`Type d'assemblage`}
              />
              <NumberFieldRoot
                value={connCost}
                onValueChange={(v) => {
                  if (v !== null) setConnCost(v);
                }}
                min={0}
                className="w-20"
              >
                <NumberFieldInput aria-label={t`Coût unitaire (€)`} />
              </NumberFieldRoot>
              <Button
                type="button"
                size="xs"
                variant="ghost"
                onClick={addConnection}
                aria-label={t`Ajouter l'assemblage`}
              >
                <Trans>Ajouter</Trans>
              </Button>
            </div>
            {connections.length > 0 && (
              <ul className="space-y-0.5">
                {connections.map((c) => (
                  <li
                    key={c.connection_type}
                    className="flex items-center justify-between gap-2 text-[11px] text-ink-secondary"
                  >
                    <span className="font-data">{c.connection_type}</span>
                    <span className="font-data">{c.unit_cost} €</span>
                    <button
                      type="button"
                      className="text-ink-muted hover:text-fail-text"
                      aria-label={t`Retirer ${c.connection_type}`}
                      onClick={() => removeConnection(c.connection_type)}
                    >
                      ×
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}
      </div>

      <Button
        type="button"
        variant="primary"
        size="sm"
        data-testid="charpente-apply"
        className="mt-2 w-full"
        onClick={applyMeta}
      >
        <Trans>Appliquer la fabrication et le coût</Trans>
      </Button>
    </div>
  );
}
