import { useEffect, useMemo, useRef, useState } from "react";
import { useSearch } from "@tanstack/react-router";
import { useLingui } from "@lingui/react/macro";
import { toast } from "sonner";
import { ChevronDown, ChevronUp, ClipboardCopy, ClipboardPaste, Search, X } from "lucide-react";
import { STEEL_GRADE_235JR, STEEL_GRADE_355J2 } from "@/lib/catalogDefaults";
import { Badge, Input } from "@rdm-studio/ui/primitives";
import { formatNumber } from "@rdm-studio/ui";
import { DataTable, type DataTableColumnDef } from "@rdm-studio/ui/primitives";
import { NumberFieldRoot, NumberFieldInput } from "@rdm-studio/ui/primitives";
import {
  ComboboxContent,
  ComboboxEmpty,
  ComboboxInput,
  ComboboxItem,
  ComboboxRoot,
} from "@rdm-studio/ui/primitives";
import {
  SelectContent,
  SelectItem,
  SelectRoot,
  SelectTrigger,
  SelectValue,
} from "@rdm-studio/ui/primitives";
import { IconTrash } from "@rdm-studio/ui/icons";
import { useProjectStore, type BeamData, type NodeData } from "@/state/projectStore";
import { useSelectedIds, useUpdateSearch } from "@/hooks/useStudioQuery";

/**
 * M9.4 — Synchronized Nodes & Beams Metrology Spreadsheet (Step 1 bottom
 * drawer, Swiss Metrology `ModelDataTable`): two TanStack Table tabs
 * (Nœuds / Poutres) with inline `NumberField` coordinate editing, support
 * badges, per-row Section Combobox + Matériau Select + Roulis fields and
 * JetBrains Mono `L (m)` readouts — BIDIRECTIONALLY synchronized with the
 * persistent 3D viewport:
 *
 * - hovering a row highlights the node/beam in 3D (`hoveredNodeId` /
 *   `hoveredBeamId` render options),
 * - clicking a row selects it (`?node=` / `?beam=` URL contract),
 * - picking in 3D scrolls the corresponding row into view,
 * - pasting tab/CSV coordinate rows (`x y z`) batch-creates nodes.
 */

const MATERIALS = [STEEL_GRADE_235JR, STEEL_GRADE_355J2, "304L", "6061-T6"] as const;

/** Human support label from the 6-DOF lock matrix. */
function supportLabel(locked: boolean[]): string {
  const [tx, ty, tz] = [locked[0] === true, locked[1] === true, locked[2] === true];
  const rotations = locked.slice(3);
  if (tx && ty && tz && rotations.every(Boolean)) {
    return "Encastrement";
  }
  if (tx && ty && tz && !rotations.some(Boolean)) {
    return "Rotule";
  }
  if (tz && !tx && !ty) {
    return "Appui simple";
  }
  if (tx && tz && !ty) {
    return "Glissière";
  }
  return "Partiel";
}

/**
 * Collapsible bottom metrology drawer (v1.5.0 data dock lineage): Nœuds /
 * Poutres TanStack tables behind a h-9 tab bar with a h-44 scroll pane
 * when expanded — the 3D viewport keeps 75%+ of the screen. Locked E2E
 * selectors (`data-dock`, `dock-tab-nodes`, `dock-tab-beams`,
 * `data-dock-toggle`) ride the same DOM as the v2.5.0
 * `model-data-table` contract.
 */
export function ModelDataTable({
  onHoverNode,
  onHoverBeam,
  sections = [],
  embedded = false,
}: {
  onHoverNode?: (id: number | null) => void;
  onHoverBeam?: (id: number | null) => void;
  /** EN 10365 / 10210 / 10056 designations for the Section Combobox. */
  sections?: string[];
  /** Render full-height without collapse toggle when hosted inside mobile BottomSheet. */
  embedded?: boolean;
}) {
  const { t } = useLingui();
  // URL-backed dock tab (`?tab=`) and visibility (`?dock=`).
  const search = useStudioSearchShim();
  const updateSearch = useUpdateSearch();
  const tab = search.tab === "beams" ? "beams" : "nodes";
  const open = embedded ? true : (search.dock ?? 1) === 1;
  const setTab = (next: "nodes" | "beams"): void => {
    updateSearch((prev) => ({ ...prev, tab: next }));
  };
  const setOpen = (next: boolean): void => {
    updateSearch((prev) => ({ ...prev, dock: next ? 1 : 0 }));
  };
  const nodesAll = useProjectStore((s) => s.project.structure.nodes);
  const beamsAll = useProjectStore((s) => s.project.structure.beams);
  const nodeCount = nodesAll.length;
  const beamCount = beamsAll.length;
  const addNode = useProjectStore((s) => s.addNode);
  const [query, setQuery] = useState("");

  const copyActiveTsv = (): void => {
    const q = query.trim().toLowerCase();
    if (tab === "nodes") {
      const filtered =
        q === ""
          ? nodesAll
          : nodesAll.filter(
              (n) =>
                ("n" + n.id).includes(q) ||
                String(n.id).includes(q) ||
                formatNumber(n.x, 3, "en-US").includes(q) ||
                formatNumber(n.y, 3, "en-US").includes(q) ||
                formatNumber(n.z, 3, "en-US").includes(q),
            );
      const lines = [
        ["ID", "X (m)", "Y (m)", "Z (m)"].join("\t"),
        ...filtered.map((n) =>
          [n.id, formatNumber(n.x, 4), formatNumber(n.y, 4), formatNumber(n.z, 4)].join("\t"),
        ),
      ];
      void navigator.clipboard?.writeText(lines.join("\n"));
      toast.success(filtered.length + " nœud(s) copiés (TSV Excel)");
    } else {
      const nodeMap = new Map(nodesAll.map((n) => [n.id, n]));
      const filtered =
        q === ""
          ? beamsAll
          : beamsAll.filter(
              (b) =>
                ("b" + b.id).includes(q) ||
                String(b.id).includes(q) ||
                b.section_id.toLowerCase().includes(q) ||
                b.material_id.toLowerCase().includes(q),
            );
      const lines = [
        ["ID", "Début", "Fin", "Profilé", "Matériau", "L (m)", "Roulis (°)"].join("\t"),
        ...filtered.map((b) => {
          const a = nodeMap.get(b.n1);
          const c = nodeMap.get(b.n2);
          const len =
            a && c ? formatNumber(Math.hypot(c.x - a.x, c.y - a.y, c.z - a.z), 4) : "0.0000";
          return [
            b.id,
            b.n1,
            b.n2,
            b.section_id,
            b.material_id,
            len,
            formatNumber((b.roll_angle_rad * 180) / Math.PI, 1),
          ].join("\t");
        }),
      ];
      void navigator.clipboard?.writeText(lines.join("\n"));
      toast.success(filtered.length + " poutre(s) copiées (TSV Excel)");
    }
  };

  // Spreadsheet paste: tab / CSV / space-separated `x y z` rows.
  const onPaste = (text: string): void => {
    const rows = text
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter((line) => line !== "");
    const points: [number, number, number][] = [];
    for (const row of rows) {
      const cells = row
        .split(/[\t;,]+|\s+/)
        .map((c) => c.trim())
        .filter((c) => c !== "");
      if (cells.length < 3) {
        continue;
      }
      const nums = cells.slice(0, 3).map((c) => Number(c.replace(",", ".")));
      if (nums.length < 3 || nums.some((n) => !Number.isFinite(n))) {
        continue;
      }
      points.push([nums[0] ?? 0, nums[1] ?? 0, nums[2] ?? 0]);
    }
    if (points.length === 0) {
      toast.error(t`Presse-papiers illisible — attendu « x y z » par ligne`);
      return;
    }
    for (const [x, y, z] of points) {
      addNode(x, y, z);
    }
    toast.info(t`${points.length} nœud(s) créé(s) depuis le presse-papiers`);
  };

  return (
    <section
      className="shrink-0 overflow-hidden border-t border-hairline bg-panel"
      data-testid="model-data-table"
      onPaste={(event) => {
        const text = event.clipboardData?.getData("text/plain") ?? "";
        if (text.trim() !== "") {
          event.preventDefault();
          onPaste(text);
        }
      }}
    >
      {/* Legacy locked E2E wrapper: the v1.5.0 dock selectors
          (`data-dock` → tabs + table pane) stay addressable under the
          v2.5.0 `model-data-table` contract. */}
      <div className="overflow-hidden" data-testid="data-dock">
        <div
          className={
            embedded
              ? "flex min-h-9 flex-wrap items-center gap-1.5 bg-canvas/55 px-2.5 py-1.5"
              : "flex h-9 items-center gap-1.5 bg-canvas/55 px-2.5"
          }
        >
          <button
            type="button"
            data-testid="dock-tab-nodes"
            className={`inline-flex h-7 shrink-0 items-center whitespace-nowrap rounded-xs px-2.5 text-[12px] font-medium transition-colors ${
              tab === "nodes"
                ? "bg-accent-tint text-accent font-semibold"
                : "text-ink-secondary hover:text-ink-primary"
            }`}
            onClick={() => setTab("nodes")}
          >
            Nœuds ({nodeCount})
          </button>
          <button
            type="button"
            data-testid="dock-tab-beams"
            className={`inline-flex h-7 shrink-0 items-center whitespace-nowrap rounded-xs px-2.5 text-[12px] font-medium transition-colors ${
              tab === "beams"
                ? "bg-accent-tint text-accent font-semibold"
                : "text-ink-secondary hover:text-ink-primary"
            }`}
            onClick={() => setTab("beams")}
          >
            Poutres ({beamCount})
          </button>
          <span className="mx-0.5 h-4 w-px shrink-0 bg-hairline" aria-hidden />
          <div className="relative flex w-40 shrink-0 items-center sm:w-48">
            <Input
              size="sm"
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={tab === "nodes" ? t`Filtrer nœuds…` : t`Filtrer profilé…`}
              aria-label={t`Filtrer le tableau`}
              leadingAdornment={<Search size={12} className="text-ink-muted" aria-hidden />}
              className={
                query !== "" ? "h-7 rounded-xs pr-6 text-[11px]" : "h-7 rounded-xs text-[11px]"
              }
            />
            {query !== "" ? (
              <button
                type="button"
                aria-label={t`Effacer le filtre`}
                onClick={() => setQuery("")}
                className="absolute right-1.5 z-10 text-ink-muted hover:text-ink-primary"
              >
                <X size={12} />
              </button>
            ) : null}
          </div>
          <button
            type="button"
            onClick={copyActiveTsv}
            title={t`Copier le tableau au format TSV (Excel)`}
            className="inline-flex h-7 shrink-0 items-center gap-1 whitespace-nowrap rounded-xs border border-hairline bg-panel px-2 text-[11px] font-medium text-ink-secondary transition-colors hover:border-accent hover:text-accent"
          >
            <ClipboardCopy size={11} aria-hidden />
            <span className="hidden sm:inline">{t`TSV`}</span>
          </button>
          <div className="ml-auto flex shrink-0 items-center gap-2">
            <span
              className="hidden shrink-0 items-center gap-1 whitespace-nowrap text-[11px] text-ink-muted xl:flex"
              data-testid="paste-coords-hint"
            >
              <ClipboardPaste size={12} strokeWidth={1.5} aria-hidden />
              {t`Coller x y z`}
            </span>
            {!embedded ? (
              <button
                type="button"
                aria-label={
                  open ? "Replier le tableau de données" : "Déplier le tableau de données"
                }
                className="flex h-7 w-7 shrink-0 items-center justify-center rounded-xs text-ink-muted transition-colors hover:bg-panel hover:text-ink-primary"
                data-testid="data-dock-toggle"
                onClick={() => setOpen(!open)}
              >
                {open ? (
                  <ChevronDown size={14} strokeWidth={1.5} aria-hidden />
                ) : (
                  <ChevronUp size={14} strokeWidth={1.5} aria-hidden />
                )}
              </button>
            ) : null}
          </div>
        </div>
        {open ? (
          <div
            className={
              embedded
                ? "flex h-[calc(82dvh-7.5rem)] flex-col overflow-hidden border-t border-hairline"
                : "flex h-44 flex-col overflow-hidden border-t border-hairline"
            }
            tabIndex={0}
            data-testid="nodes-paste-target"
          >
            {tab === "nodes" ? (
              <NodesSheet onHoverNode={onHoverNode} query={query} />
            ) : (
              <BeamsSheet onHoverBeam={onHoverBeam} sections={sections} query={query} />
            )}
          </div>
        ) : null}
      </div>
    </section>
  );
}

/** Legacy search shim: the drawer reads `?tab=` / `?dock=` through the
 *  studio schema without re-declaring route types here. */
function useStudioSearchShim(): { tab?: string; dock?: number } {
  return useSearch({ strict: false }) as { tab?: string; dock?: number };
}

// --- Nœuds sheet ------------------------------------------------------------

function NodesSheet({
  onHoverNode,
  query = "",
}: {
  onHoverNode?: (id: number | null) => void;
  query?: string;
}) {
  const allNodes = useProjectStore((s) => s.project.structure.nodes);
  const supports = useProjectStore((s) => s.project.structure.supports);
  const { nodeId, selectNode } = useSelectedIds();
  const removeNode = useProjectStore((s) => s.removeNode);
  const moveNode = useProjectStore((s) => s.moveNode);
  const paneRef = useRef<HTMLDivElement>(null);
  const supportByNode = useMemo(
    () => new Map(supports.map((s) => [s.node_id, s.locked_dofs])),
    [supports],
  );

  const nodes = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (q === "") return allNodes;
    return allNodes.filter((n) => {
      const locked = supportByNode.get(n.id);
      const sup =
        locked !== undefined && locked.some(Boolean) ? supportLabel(locked).toLowerCase() : "";
      return (
        ("n" + n.id).includes(q) ||
        String(n.id).includes(q) ||
        formatNumber(n.x, 3, "en-US").includes(q) ||
        formatNumber(n.y, 3, "en-US").includes(q) ||
        formatNumber(n.z, 3, "en-US").includes(q) ||
        sup.includes(q)
      );
    });
  }, [allNodes, query, supportByNode]);
  const nodeBounds = useMemo(() => {
    if (nodes.length === 0) return null;
    let minX = Infinity,
      maxX = -Infinity,
      minZ = Infinity,
      maxZ = -Infinity;
    for (const n of nodes) {
      if (n.x < minX) minX = n.x;
      if (n.x > maxX) maxX = n.x;
      if (n.z < minZ) minZ = n.z;
      if (n.z > maxZ) maxZ = n.z;
    }
    return { minX, maxX, minZ, maxZ };
  }, [nodes]);
  // 3D → table: the URL selection scrolls its row into view.
  useEffect(() => {
    if (nodeId === null || paneRef.current === null) {
      return;
    }
    const index = nodes.findIndex((n) => n.id === nodeId);
    const row = paneRef.current.querySelectorAll("tbody tr")[index];
    row?.scrollIntoView({ block: "nearest" });
  }, [nodeId, nodes]);

  const columns = useMemo<DataTableColumnDef<NodeData, unknown>[]>(
    () => [
      {
        accessorKey: "id",
        header: "ID",
        cell: (ctx) => (
          <span className="font-data pr-2" data-testid={`node-id-${ctx.row.original.id}`}>
            N{ctx.row.original.id}
          </span>
        ),
      },
      ...(["x", "y", "z"] as const).map((axis) => ({
        id: axis,
        header: `${axis.toUpperCase()} (m)`,
        meta: { numeric: true },
        cell: (ctx: { row: { original: NodeData } }) => (
          <NumberFieldRoot
            value={ctx.row.original[axis]}
            step={0.1}
            onValueChange={(value) => {
              if (value === null) {
                return;
              }
              moveNode(
                ctx.row.original.id,
                axis === "x" ? value : ctx.row.original.x,
                axis === "y" ? value : ctx.row.original.y,
                axis === "z" ? value : ctx.row.original.z,
              );
            }}
          >
            <NumberFieldInput
              className="h-7 w-16 px-1 py-0 text-[12px]"
              aria-label={`Nœud ${ctx.row.original.id} · coordonnée ${axis}`}
            />
          </NumberFieldRoot>
        ),
      })),
      {
        id: "support",
        header: "Liaison",
        cell: (ctx: { row: { original: NodeData } }) => {
          const locked = supportByNode.get(ctx.row.original.id);
          return locked === undefined ? (
            <span className="text-[11px] text-ink-muted">—</span>
          ) : (
            <Badge size="sm" mono data-testid={`node-support-${ctx.row.original.id}`}>
              {supportLabel(locked)}
            </Badge>
          );
        },
      },
      {
        id: "remove",
        header: "",
        cell: (ctx: { row: { original: NodeData } }) => (
          <button
            type="button"
            aria-label={`Supprimer le nœud ${ctx.row.original.id}`}
            className="text-ink-muted hover:text-fea-max"
            onClick={(event) => {
              event.stopPropagation();
              removeNode(ctx.row.original.id);
            }}
          >
            <IconTrash size={13} />
          </button>
        ),
      },
    ],
    [moveNode, removeNode, supportByNode],
  );
  return (
    <div ref={paneRef} data-testid="nodes-sheet" className="flex min-h-0 flex-1 flex-col">
      <DataTable<NodeData>
        className="min-h-0 flex-1"
        columns={columns}
        data={nodes}
        onRowClick={(n) => selectNode(n.id)}
        onRowHover={
          onHoverNode === undefined ? undefined : (n) => onHoverNode(n === null ? null : n.id)
        }
        onRowDelete={(n) => removeNode(n.id)}
        isRowActive={(n) => nodeId === n.id}
        rowClassName={(n) => (nodeId === n.id ? "bg-accent-tint" : undefined)}
        footer={
          nodeBounds !== null ? (
            <div className="flex items-center justify-between gap-3">
              <span>
                {nodes.length + " / " + allNodes.length + " nœuds · ↑↓ naviguer · Suppr effacer"}
              </span>
              <span>
                {"X ∈ [" +
                  formatNumber(nodeBounds.minX, 2) +
                  " ; " +
                  formatNumber(nodeBounds.maxX, 2) +
                  "] m · Z ∈ [" +
                  formatNumber(nodeBounds.minZ, 2) +
                  " ; " +
                  formatNumber(nodeBounds.maxZ, 2) +
                  "] m"}
              </span>
            </div>
          ) : undefined
        }
      />
    </div>
  );
}

// --- Poutres sheet ----------------------------------------------------------

function BeamsSheet({
  onHoverBeam,
  sections,
  query = "",
}: {
  onHoverBeam?: (id: number | null) => void;
  sections: string[];
  query?: string;
}) {
  const allBeams = useProjectStore((s) => s.project.structure.beams);
  const nodes = useProjectStore((s) => s.project.structure.nodes);
  const { beamId, selectBeam } = useSelectedIds();
  const removeBeam = useProjectStore((s) => s.removeBeam);
  const updateBeam = useProjectStore((s) => s.updateBeam);
  const batch = useProjectStore((s) => s.batch.selectedBeamIds);
  const paneRef = useRef<HTMLDivElement>(null);
  const nodeById = useMemo(() => new Map(nodes.map((n) => [n.id, n])), [nodes]);
  const beams = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (q === "") return allBeams;
    return allBeams.filter(
      (b) =>
        ("b" + b.id).includes(q) ||
        String(b.id).includes(q) ||
        b.section_id.toLowerCase().includes(q) ||
        b.material_id.toLowerCase().includes(q) ||
        ("n" + b.n1).includes(q) ||
        ("n" + b.n2).includes(q),
    );
  }, [allBeams, query]);
  const totalLengthM = useMemo(() => {
    let sum = 0;
    for (const b of beams) {
      const a = nodeById.get(b.n1);
      const c = nodeById.get(b.n2);
      if (a && c) sum += Math.hypot(c.x - a.x, c.y - a.y, c.z - a.z);
    }
    return sum;
  }, [beams, nodeById]);

  useEffect(() => {
    if (beamId === null || paneRef.current === null) {
      return;
    }
    const index = beams.findIndex((b) => b.id === beamId);
    const row = paneRef.current.querySelectorAll("tbody tr")[index];
    row?.scrollIntoView({ block: "nearest" });
  }, [beamId, beams]);

  const columns = useMemo<DataTableColumnDef<BeamData, unknown>[]>(
    () => [
      {
        accessorKey: "id",
        header: "ID",
        cell: (ctx) => (
          <span className="font-data pr-2" data-testid={`beam-id-${ctx.row.original.id}`}>
            B{ctx.row.original.id}
          </span>
        ),
      },
      {
        accessorKey: "n1",
        header: "Nœud i",
        cell: (ctx) => <span className="font-data">N{ctx.row.original.n1}</span>,
      },
      {
        accessorKey: "n2",
        header: "Nœud j",
        cell: (ctx) => <span className="font-data">N{ctx.row.original.n2}</span>,
      },
      {
        accessorKey: "section_id",
        header: "Section",
        cell: (ctx: { row: { original: BeamData } }) => (
          <ComboboxRoot
            items={sections}
            value={ctx.row.original.section_id}
            onValueChange={(next: string | null) => {
              if (next !== null) {
                updateBeam(ctx.row.original.id, { section_id: next });
              }
            }}
          >
            <ComboboxInput
              className="h-7 w-28"
              aria-label={`Section poutre ${ctx.row.original.id}`}
              placeholder={ctx.row.original.section_id}
            />
            <ComboboxContent
              className="min-w-[220px]"
              renderItem={(designation: string) => (
                <ComboboxItem key={designation} value={designation}>
                  <span className="font-data">{designation}</span>
                </ComboboxItem>
              )}
            >
              <ComboboxEmpty>Aucun profilé</ComboboxEmpty>
            </ComboboxContent>
          </ComboboxRoot>
        ),
      },
      {
        accessorKey: "material_id",
        header: "Matériau",
        cell: (ctx: { row: { original: BeamData } }) => (
          <SelectRoot
            value={ctx.row.original.material_id}
            onValueChange={(next) => {
              if (next !== null) {
                updateBeam(ctx.row.original.id, { material_id: next });
              }
            }}
          >
            <SelectTrigger
              aria-label={`Matériau poutre ${ctx.row.original.id}`}
              className="h-7 w-24 text-[12px]"
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {MATERIALS.map((m) => (
                <SelectItem key={m} value={m}>
                  {m}
                </SelectItem>
              ))}
            </SelectContent>
          </SelectRoot>
        ),
      },
      {
        id: "roll",
        header: "Roulis (°)",
        meta: { numeric: true },
        cell: (ctx: { row: { original: BeamData } }) => (
          <NumberFieldRoot
            value={Math.round((ctx.row.original.roll_angle_rad * 180) / Math.PI)}
            step={5}
            onValueChange={(deg) => {
              if (deg !== null) {
                updateBeam(ctx.row.original.id, { roll_angle_rad: (deg * Math.PI) / 180 });
              }
            }}
          >
            <NumberFieldInput
              className="h-7 w-14 px-1 py-0 text-[12px]"
              aria-label={`Roulis poutre ${ctx.row.original.id}`}
            />
          </NumberFieldRoot>
        ),
      },
      {
        id: "length",
        header: "L (m)",
        meta: { numeric: true },
        cell: (ctx: { row: { original: BeamData } }) => {
          const a = nodeById.get(ctx.row.original.n1);
          const b = nodeById.get(ctx.row.original.n2);
          const length =
            a !== undefined && b !== undefined ? Math.hypot(b.x - a.x, b.y - a.y, b.z - a.z) : 0;
          return (
            <span className="font-data" data-testid={`beam-length-${ctx.row.original.id}`}>
              {formatNumber(length, 2).replace(".", ",")}
            </span>
          );
        },
      },
      {
        id: "remove",
        header: "",
        cell: (ctx: { row: { original: BeamData } }) => (
          <button
            type="button"
            aria-label={`Supprimer la poutre ${ctx.row.original.id}`}
            className="text-ink-muted hover:text-fea-max"
            onClick={(event) => {
              event.stopPropagation();
              removeBeam(ctx.row.original.id);
            }}
          >
            <IconTrash size={13} />
          </button>
        ),
      },
    ],
    [nodeById, removeBeam, sections, updateBeam],
  );

  return (
    <div ref={paneRef} data-testid="beams-sheet" className="flex min-h-0 flex-1 flex-col">
      <DataTable
        className="min-h-0 flex-1"
        columns={columns}
        data={beams}
        onRowClick={(b, event) => {
          if (event.shiftKey) {
            useProjectStore.getState().toggleBeamSelection(b.id);
            return;
          }
          selectBeam(b.id);
        }}
        onRowHover={
          onHoverBeam === undefined ? undefined : (b) => onHoverBeam(b === null ? null : b.id)
        }
        onRowDelete={(b) => removeBeam(b.id)}
        isRowActive={(b) => beamId === b.id}
        rowClassName={(b) =>
          beamId === b.id || batch.includes(b.id) ? "bg-accent-tint" : undefined
        }
        footer={
          beams.length > 0 ? (
            <div className="flex items-center justify-between gap-3">
              <span>
                {beams.length + " / " + allBeams.length + " poutres · ↑↓ naviguer · Suppr effacer"}
              </span>
              <span>{"L_tot = " + formatNumber(totalLengthM, 2) + " m"}</span>
            </div>
          ) : undefined
        }
      />
    </div>
  );
}
