import { useFrame, useThree } from "@react-three/fiber";
import { useEffect, useMemo, useRef, useState } from "react";
import * as THREE from "three";
import { useSearch } from "@tanstack/react-router";
import { useViewportParams } from "@/hooks/useStudioQuery";
import { feaClient, useLastReport, type BeamEnvelopeDto } from "@/wasmBridge/workerClient";
import { useProjectStore } from "@/state/projectStore";
import type { BeamData, NodeData } from "@/state/projectStore";
import { formatFr } from "@rdm-studio/ui";

const fr = (value: number, digits = 1): string => formatFr(value, digits).replace("-", "\u2212");

function signedFr(value: number, digits = 1): string {
  const sign = value >= 0 ? "+" : "\u2212";
  return `${sign}${formatFr(Math.abs(value), digits)}`;
}

type BadgeKind = "node" | "beam" | "reaction" | "deflection" | "envelope";

interface BadgeItem {
  key: string;
  position: [number, number, number];
  kind: BadgeKind;
  text: string;
  testId?: string;
}

const TONE: Record<BadgeKind, string> = {
  node: "bg-panel/90 text-ink-secondary border-hairline",
  beam: "bg-accent-tint/95 text-accent border-accent-ring",
  reaction: "bg-panel/95 text-ink-primary border-accent",
  deflection: "bg-panel/95 text-fea-max border-fea-max/50",
  envelope: "bg-accent/95 text-white border-accent-hover",
};

function ProjectedBadges({ items }: { items: BadgeItem[] }) {
  const { camera, gl, size } = useThree();
  const overlayRef = useRef<HTMLDivElement | null>(null);
  const itemRefs = useRef<Map<string, HTMLSpanElement>>(new Map());
  const vec = useMemo(() => new THREE.Vector3(), []);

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
        span.style.boxShadow = "0 1px 4px rgba(15, 23, 42, 0.10)";
        host.appendChild(span);
        itemRefs.current.set(item.key, span);
      }
      span.className = `font-data inline-block whitespace-nowrap rounded-xs border px-1.5 py-0.5 text-[10px] leading-none [font-variant-numeric:tabular-nums] ${TONE[item.kind]}`;
      span.textContent = item.text;
      if (item.testId) span.setAttribute("data-testid", item.testId);
      else span.removeAttribute("data-testid");
    }
  }, [items]);

  useFrame(() => {
    if (items.length === 0) return;
    camera.updateMatrixWorld();
    const halfW = size.width * 0.5;
    const halfH = size.height * 0.5;
    for (const item of items) {
      const span = itemRefs.current.get(item.key);
      if (!span) continue;
      vec.set(item.position[0], item.position[1], item.position[2]);
      vec.project(camera);
      if (vec.z > 1) {
        span.style.display = "none";
        continue;
      }
      span.style.display = "inline-block";
      const x = (vec.x * halfW + halfW).toFixed(2);
      const y = (-vec.y * halfH + halfH).toFixed(2);
      span.style.transform = `translate3d(${x}px, ${y}px, 0) translate(-50%, -50%)`;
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
    // M22-audit R3: read the solver-superposed `uls.reactions[6n]` directly
    // instead of recomputing `rz += factor * (reactions[i] ?? 0)` from the
    // elementary-case arrays (a fabrication path when a case vector is short).
    // A missing entry (short buffer) is skipped — the label renders nothing,
    // never a fabricated 0 kN.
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
    const sls = report?.combinations.find((c) => c.kind === "SLS");
    for (const beam of sls?.beams ?? []) {
      map.set(beam.beam_id, beam.midspan_deflection * 1000);
    }
    return map;
  }, [report, pathname, reactionsOn]);

  const comboView = (useSearch({ strict: false }) as { combo?: string }).combo ?? "SLS:0";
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
        if (!cancelled) setEnvelopes(result as BeamEnvelopeDto[]);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [pathname, envKind, report]);

  const uMaxByBeam = useMemo(() => {
    const map = new Map<number, number>();
    if (envKind === null) return map;
    for (const combo of report?.combinations ?? []) {
      if (combo.kind !== envKind) continue;
      for (const beam of combo.beams) {
        const current = map.get(beam.beam_id) ?? 0;
        map.set(beam.beam_id, Math.max(current, Math.abs(beam.midspan_deflection) * 1000));
      }
    }
    return map;
  }, [report, envKind]);

  const items = useMemo<BadgeItem[]>(() => {
    if (nodes.length === 0) return [];
    const out: BadgeItem[] = [];
    if (labelsOn) {
      for (const n of nodes) {
        out.push({
          key: `n${n.id}`,
          position: [n.x, n.y, n.z],
          kind: "node",
          text: `N${n.id}`,
          testId: `label-node-${n.id}`,
        });
      }
      for (const b of beams) {
        const n1 = nodes.find((n) => n.id === b.n1);
        const n2 = nodes.find((n) => n.id === b.n2);
        if (n1 === undefined || n2 === undefined) continue;
        out.push({
          key: `p${b.id}`,
          position: [(n1.x + n2.x) / 2, (n1.y + n2.y) / 2, (n1.z + n2.z) / 2],
          kind: "beam",
          text: beamTagById.get(b.id) ?? `P${b.id}`,
          testId: `label-beam-${b.id}`,
        });
      }
    }
    if (reactionsOn && pathname !== "/report") {
      for (const [nodeId, rz] of reactionsByNode.entries()) {
        const node = nodes.find((n) => n.id === nodeId);
        if (node === undefined) continue;
        out.push({
          key: `r${nodeId}`,
          position: [node.x, node.y, node.z - 0.18],
          kind: "reaction",
          text: `Rz = ${signedFr(rz)} kN`,
          testId: `reaction-${nodeId}`,
        });
      }
    }
    if (pathname === "/results" && envKind !== null && envelopes !== null) {
      for (const b of beams) {
        const envelope = envelopes.find((e) => e.beam_id === b.id);
        const uMax = uMaxByBeam.get(b.id);
        if (envelope === undefined || uMax === undefined) continue;
        const n1 = nodes.find((n) => n.id === b.n1);
        const n2 = nodes.find((n) => n.id === b.n2);
        if (n1 === undefined || n2 === undefined) continue;
        const mMax =
          Math.max(Math.abs(envelope.my.at(0) ?? 0), Math.abs(envelope.my.at(1) ?? 0)) / 1000;
        out.push({
          key: `env${b.id}`,
          position: [(n1.x + n2.x) / 2, (n1.y + n2.y) / 2, (n1.z + n2.z) / 2 + 0.34],
          kind: "envelope",
          text: `M_max = ${fr(mMax)} kN·m · u_max = ${fr(uMax)} mm`,
          testId: `envelope-callout-${b.id}`,
        });
      }
    }
    if (reactionsOn && pathname === "/results") {
      for (const b of beams) {
        const defl = deflectionByBeam.get(b.id);
        if (defl === undefined) continue;
        const n1 = nodes.find((n) => n.id === b.n1);
        const n2 = nodes.find((n) => n.id === b.n2);
        if (n1 === undefined || n2 === undefined) continue;
        out.push({
          key: `d${b.id}`,
          position: [(n1.x + n2.x) / 2, (n1.y + n2.y) / 2, (n1.z + n2.z) / 2 - 0.34],
          kind: "deflection",
          text: `δ = ${fr(defl)} mm`,
          testId: `deflection-${b.id}`,
        });
      }
    }
    return out;
  }, [
    nodes,
    beams,
    labelsOn,
    beamTagById,
    reactionsOn,
    pathname,
    reactionsByNode,
    envKind,
    envelopes,
    uMaxByBeam,
    deflectionByBeam,
  ]);

  return <ProjectedBadges items={items} />;
}
