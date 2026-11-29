import { useFrame, useThree } from "@react-three/fiber";
import { useEffect, useMemo, useRef, useState } from "react";
import * as THREE from "three";
import { useSearch } from "@tanstack/react-router";
import { useViewportParams } from "@/hooks/useStudioQuery";
import { feaClient, useLastReport, type BeamEnvelopeDto } from "@/wasmBridge/workerClient";
import { useProjectStore } from "@/state/projectStore";
import type { BeamData, NodeData } from "@/state/projectStore";

const fr = (value: number, digits = 1): string =>
  value.toFixed(digits).replace("-", "\u2212").replace(".", ",");

function signedFr(value: number, digits = 1): string {
  const sign = value >= 0 ? "+" : "\u2212";
  return `${sign}${Math.abs(value).toFixed(digits).replace(".", ",")}`;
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
  const { camera, size, gl } = useThree();
  const elRefs = useRef<Map<string, HTMLSpanElement>>(new Map());
  const projVec = useMemo(() => new THREE.Vector3(), []);

  useEffect(() => {
    const host = gl.domElement.parentElement;
    if (host === null || items.length === 0) {
      elRefs.current.clear();
      return;
    }
    const layer = document.createElement("div");
    layer.dataset.testid = "viewport-labels";
    layer.className = "pointer-events-none absolute inset-0 z-20 overflow-hidden select-none";
    const nextMap = new Map<string, HTMLSpanElement>();
    for (const item of items) {
      const span = document.createElement("span");
      span.className = `font-data absolute left-0 top-0 inline-block whitespace-nowrap rounded-[2px] border px-1.5 py-0.5 text-[10px] leading-none [font-variant-numeric:tabular-nums] ${TONE[item.kind]}`;
      span.style.boxShadow = "0 1px 4px rgba(15, 23, 42, 0.10)";
      span.style.willChange = "transform";
      span.textContent = item.text;
      if (item.testId !== undefined) {
        span.dataset.testid = item.testId;
      }
      layer.appendChild(span);
      nextMap.set(item.key, span);
    }
    elRefs.current = nextMap;
    host.appendChild(layer);
    return () => {
      elRefs.current.clear();
      layer.remove();
    };
  }, [gl, items]);

  useFrame(() => {
    for (const item of items) {
      const el = elRefs.current.get(item.key);
      if (el === undefined) continue;
      projVec.fromArray(item.position).project(camera);
      if (projVec.z > 1) {
        el.style.display = "none";
        continue;
      }
      const x = (projVec.x * 0.5 + 0.5) * size.width;
      const y = (-projVec.y * 0.5 + 0.5) * size.height;
      el.style.display = "inline-block";
      el.style.transform = `translate3d(${x.toFixed(1)}px, ${y.toFixed(1)}px, 0) translate(-50%, -50%)`;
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
    const byCode = new Map(report.cases.map((c) => [c.code, c.reactions as number[] | undefined]));
    for (const support of supports) {
      const index = nodes.findIndex((n) => n.id === support.node_id);
      if (index < 0) continue;
      let rz = 0;
      for (const [code, factor] of uls.multipliers) {
        const reactions = byCode.get(code);
        if (reactions === undefined) continue;
        rz += factor * (reactions[index * 6 + 2] ?? 0);
      }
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
