import { useFrame, useThree } from "@react-three/fiber";
import { useEffect, useMemo, useRef, useState } from "react";
import * as THREE from "three";
import { useSearch } from "@tanstack/react-router";
import { useSelectedIds, useViewportParams } from "@/hooks/useStudioQuery";
import { feaClient, useLastReport, type BeamEnvelopeDto } from "@/wasmBridge/workerClient";
import { useProjectStore } from "@/state/projectStore";
import type { BeamData, NodeData } from "@/state/projectStore";
import { formatFr } from "@rdm-studio/ui";
import { formatFixed } from "@/lib/units";

const fr = (value: number, digits = 1): string => formatFr(value, digits).replace("-", "\u2212");

function signedFr(value: number, digits = 1): string {
  const sign = value >= 0 ? "+" : "\u2212";
  return `${sign}${formatFr(Math.abs(value), digits)}`;
}

type BadgeKind = "node" | "beam" | "reaction" | "deflection" | "envelope";

interface BadgeItem {
  key: string;
  position: [number, number, number];
  p1?: [number, number, number];
  p2?: [number, number, number];
  kind: BadgeKind;
  text: string;
  compactText?: string;
  priority: number;
  selected?: boolean;
  beamId?: number;
  nodeId?: number;
  testId?: string;
}

const TONE: Record<BadgeKind, string> = {
  node: "bg-panel/85 text-ink-secondary border-hairline",
  beam: "bg-accent-tint/90 text-accent border-accent-ring hover:bg-accent hover:text-white",
  reaction: "bg-panel/95 text-ink-primary border-accent",
  deflection: "bg-panel/95 text-fea-max border-fea-max/50",
  envelope: "bg-accent/95 text-white border-accent-hover",
};

function ProjectedBadges({
  items,
  onSelectBeam,
  onSelectNode,
}: {
  items: BadgeItem[];
  onSelectBeam: (id: number) => void;
  onSelectNode: (id: number) => void;
}) {
  const { camera, gl, size } = useThree();
  const overlayRef = useRef<HTMLDivElement | null>(null);
  const itemRefs = useRef<Map<string, HTMLSpanElement>>(new Map());
  const vec = useMemo(() => new THREE.Vector3(), []);
  const vecA = useMemo(() => new THREE.Vector3(), []);
  const vecB = useMemo(() => new THREE.Vector3(), []);
  const occupancyRef = useRef<Uint8Array>(new Uint8Array(4096));

  useEffect(() => {
    const parent = gl.domElement.parentElement;
    if (!parent) return;
    const div = document.createElement("div");
    div.setAttribute("data-testid", "viewport-labels");
    div.style.position = "absolute";
    div.style.inset = "0";
    div.style.pointerEvents = "none";
    div.style.userSelect = "none";
    div.style.overflow = "hidden";
    div.style.zIndex = "18";
    parent.appendChild(div);
    overlayRef.current = div;
    return () => {
      itemRefs.current.clear();
      div.remove();
      overlayRef.current = null;
    };
  }, [gl]);

  useEffect(() => {
    const host = overlayRef.current;
    if (!host) return;
    const keepKeys = new Set(items.map((it) => it.key));
    for (const [key, el] of itemRefs.current.entries()) {
      if (!keepKeys.has(key)) {
        el.remove();
        itemRefs.current.delete(key);
      }
    }
    for (const item of items) {
      let span = itemRefs.current.get(item.key);
      if (!span) {
        span = document.createElement("span");
        span.style.position = "absolute";
        span.style.left = "0";
        span.style.top = "0";
        span.style.willChange = "transform";
        span.style.boxShadow = "0 1px 3px rgba(15, 23, 42, 0.08)";
        host.appendChild(span);
        itemRefs.current.set(item.key, span);
      }
      const interactive = item.beamId !== undefined || item.nodeId !== undefined;
      span.style.pointerEvents = interactive ? "auto" : "none";
      span.style.cursor = interactive ? "pointer" : "default";
      span.onclick = interactive
        ? (e) => {
            e.stopPropagation();
            if (item.beamId !== undefined) onSelectBeam(item.beamId);
            else if (item.nodeId !== undefined) onSelectNode(item.nodeId);
          }
        : null;

      const selectedRing = item.selected
        ? "ring-1 ring-accent font-semibold !bg-accent !text-white z-10"
        : "";
      span.className = `font-data inline-block whitespace-nowrap rounded-xs border px-1 py-[1px] text-[9px] leading-tight transition-colors [font-variant-numeric:tabular-nums] ${TONE[item.kind]} ${selectedRing}`;
      span.textContent = item.text;
      if (item.testId) span.setAttribute("data-testid", item.testId);
      else span.removeAttribute("data-testid");
    }
  }, [items, onSelectBeam, onSelectNode]);

  useFrame(() => {
    if (items.length === 0) return;
    camera.updateMatrixWorld();
    const halfW = size.width * 0.5;
    const halfH = size.height * 0.5;

    const cellW = 36;
    const cellH = 14;
    const cols = Math.max(1, Math.ceil(size.width / cellW));
    const rows = Math.max(1, Math.ceil(size.height / cellH));
    const needed = cols * rows;
    if (occupancyRef.current.length < needed) {
      occupancyRef.current = new Uint8Array(needed);
    }
    const grid = occupancyRef.current;
    grid.fill(0, 0, needed);

    for (const item of items) {
      const span = itemRefs.current.get(item.key);
      if (!span) continue;

      vec.set(item.position[0], item.position[1], item.position[2]);
      vec.project(camera);
      if (vec.z > 1) {
        span.style.display = "none";
        continue;
      }

      const px = vec.x * halfW + halfW;
      const py = -vec.y * halfH + halfH;
      if (px < -40 || px > size.width + 40 || py < -20 || py > size.height + 20) {
        span.style.display = "none";
        continue;
      }

      if (item.kind === "beam" && item.p1 !== undefined && item.p2 !== undefined) {
        vecA.set(item.p1[0], item.p1[1], item.p1[2]).project(camera);
        vecB.set(item.p2[0], item.p2[1], item.p2[2]).project(camera);
        const screenLen = Math.hypot((vecB.x - vecA.x) * halfW, (vecB.y - vecA.y) * halfH);
        if (!item.selected && screenLen < 22) {
          span.style.display = "none";
          continue;
        }
        const nextText =
          !item.selected && screenLen < 150 && item.compactText !== undefined
            ? item.compactText
            : item.text;
        if (span.textContent !== nextText) {
          span.textContent = nextText;
        }
      }

      const col = Math.min(cols - 1, Math.max(0, Math.floor(px / cellW)));
      const row = Math.min(rows - 1, Math.max(0, Math.floor(py / cellH)));
      const cellIdx = row * cols + col;
      if (!item.selected && grid[cellIdx] === 1) {
        span.style.display = "none";
        continue;
      }
      grid[cellIdx] = 1;

      span.style.display = "inline-block";
      span.style.transform = `translate3d(${formatFixed(px, 1)}px, ${formatFixed(py, 1)}px, 0) translate(-50%, -50%)`;
    }
  });

  return null;
}

export function ViewportLabels({
  nodes,
  beams,
  pathname,
}: {
  nodes: NodeData[];
  beams: BeamData[];
  pathname: string;
}) {
  const { layers } = useViewportParams();
  const {
    beamId: selectedBeamId,
    nodeId: selectedNodeId,
    selectBeam,
    selectNode,
  } = useSelectedIds();
  const labelsOn = layers.labels;
  const reactionsOn = layers.reactions;
  const report = useLastReport();
  const supports = useProjectStore((s) => s.project.structure.supports);

  const beamTagById = useMemo(() => {
    const map = new Map<number, string>();
    for (const beam of beams) {
      map.set(beam.id, `P${beam.id} · ${beam.section_id}`);
    }
    return map;
  }, [beams]);

  const reactionsByNode = useMemo(() => {
    const map = new Map<number, number>();
    if (report === null || reactionsOn === false) {
      return map;
    }
    const uls = report.combinations.find((c) => c.kind === "ULS");
    if (uls === undefined) {
      return map;
    }
    const reactions = uls.reactions;
    if (reactions.length === 0) {
      return map;
    }
    for (const support of supports) {
      const index = nodes.findIndex((n) => n.id === support.node_id);
      if (index < 0) continue;
      const rz = reactions[index * 6 + 2];
      if (typeof rz !== "number") continue;
      map.set(support.node_id, rz / 1000);
    }
    return map;
  }, [report, reactionsOn, supports, nodes]);

  const deflectionByBeam = useMemo(() => {
    const map = new Map<number, number>();
    if (pathname !== "/results" || reactionsOn === false) {
      return map;
    }
    const sls = report ? report.combinations.find((c) => c.kind === "SLS") : undefined;
    for (const beam of sls ? sls.beams : []) {
      map.set(beam.beam_id, beam.midspan_deflection * 1000);
    }
    return map;
  }, [report, pathname, reactionsOn]);

  const searchObj: Record<string, unknown> = useSearch({ strict: false, structuralSharing: false });
  const comboView = typeof searchObj.combo === "string" ? searchObj.combo : "SLS:0";
  const envKind = comboView.startsWith("ENV:") ? comboView.slice(4) : null;
  const [envelopes, setEnvelopes] = useState<BeamEnvelopeDto[] | null>(null);
  useEffect(() => {
    if (pathname !== "/results" || envKind === null || report === null) {
      setEnvelopes(null);
      return;
    }
    let cancelled = false;
    void feaClient
      .engineCall("compute_envelopes_json", useProjectStore.getState().project)
      .then((result) => {
        if (!cancelled && Array.isArray(result)) setEnvelopes(result);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [pathname, envKind, report]);

  const uMaxByBeam = useMemo(() => {
    const map = new Map<number, number>();
    if (envKind === null) return map;
    for (const combo of report ? report.combinations : []) {
      if (combo.kind !== envKind) continue;
      for (const beam of combo.beams) {
        const current = map.get(beam.beam_id) || 0;

        map.set(beam.beam_id, Math.max(current, Math.abs(beam.midspan_deflection) * 1000));
      }
    }
    return map;
  }, [report, envKind]);
  const items = useMemo<BadgeItem[]>(() => {
    if (nodes.length === 0) return [];
    const out: BadgeItem[] = [];
    const nodeMap = new Map(nodes.map((n) => [n.id, n]));
    if (labelsOn) {
      for (const b of beams) {
        const n1 = nodeMap.get(b.n1);
        const n2 = nodeMap.get(b.n2);
        if (n1 === undefined || n2 === undefined) continue;
        const isSelected = b.id === selectedBeamId;
        out.push({
          key: `p${b.id}`,
          position: [(n1.x + n2.x) / 2, (n1.y + n2.y) / 2, (n1.z + n2.z) / 2],
          p1: [n1.x, n1.y, n1.z],
          p2: [n2.x, n2.y, n2.z],
          kind: "beam",
          text: beamTagById.get(b.id) || `P${b.id}`,
          compactText: `P${b.id}`,
          priority: isSelected ? 100 : 60,
          selected: isSelected,
          beamId: b.id,
          testId: `label-beam-${b.id}`,
        });
      }
      for (const n of nodes) {
        const isSelected = n.id === selectedNodeId;
        out.push({
          key: `n${n.id}`,
          position: [n.x, n.y, n.z],
          kind: "node",
          text: `N${n.id}`,
          priority: isSelected ? 95 : 30,
          selected: isSelected,
          nodeId: n.id,
          testId: `label-node-${n.id}`,
        });
      }
    }
    if (reactionsOn && pathname !== "/report") {
      for (const [nodeId, rz] of reactionsByNode.entries()) {
        const node = nodeMap.get(nodeId);
        if (node === undefined) continue;
        out.push({
          key: `r${nodeId}`,
          position: [node.x, node.y, node.z - 0.18],
          kind: "reaction",
          text: `Rz = ${signedFr(rz)} kN`,
          priority: 80,
          testId: `reaction-${nodeId}`,
        });
      }
    }
    if (pathname === "/results" && envKind !== null && envelopes !== null) {
      for (const b of beams) {
        const envelope = envelopes.find((e) => e.beam_id === b.id);
        const uMax = uMaxByBeam.get(b.id);
        if (envelope === undefined || uMax === undefined) continue;
        const n1 = nodeMap.get(b.n1);
        const n2 = nodeMap.get(b.n2);
        if (n1 === undefined || n2 === undefined) continue;
        const mMax = Math.max(Math.abs(envelope.my[0] || 0), Math.abs(envelope.my[1] || 0)) / 1000;
        out.push({
          key: `env${b.id}`,
          position: [(n1.x + n2.x) / 2, (n1.y + n2.y) / 2, (n1.z + n2.z) / 2 + 0.34],
          kind: "envelope",
          text: `M_max = ${fr(mMax)} kN·m · u_max = ${fr(uMax)} mm`,
          priority: b.id === selectedBeamId ? 98 : 75,
          selected: b.id === selectedBeamId,
          testId: `envelope-callout-${b.id}`,
        });
      }
    }
    if (reactionsOn && pathname === "/results") {
      for (const b of beams) {
        const defl = deflectionByBeam.get(b.id);
        if (defl === undefined) continue;
        const n1 = nodeMap.get(b.n1);
        const n2 = nodeMap.get(b.n2);
        if (n1 === undefined || n2 === undefined) continue;
        out.push({
          key: `d${b.id}`,
          position: [(n1.x + n2.x) / 2, (n1.y + n2.y) / 2, (n1.z + n2.z) / 2 - 0.34],
          kind: "deflection",
          text: `δ = ${fr(defl)} mm`,
          priority: b.id === selectedBeamId ? 96 : 70,
          selected: b.id === selectedBeamId,
          testId: `deflection-${b.id}`,
        });
      }
    }
    out.sort((a, b) => b.priority - a.priority);
    return out;
  }, [
    nodes,
    beams,
    labelsOn,
    selectedBeamId,
    selectedNodeId,
    beamTagById,
    reactionsOn,
    pathname,
    reactionsByNode,
    envKind,
    envelopes,
    uMaxByBeam,
    deflectionByBeam,
  ]);
  return (
    <ProjectedBadges
      items={items}
      onSelectBeam={(id) => selectBeam(id)}
      onSelectNode={(id) => selectNode(id)}
    />
  );
}
