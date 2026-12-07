import { Line } from "@react-three/drei";
import { useFrame, useThree } from "@react-three/fiber";
import { useEffect, useMemo, useRef } from "react";
import * as THREE from "three";
import { useViewportParams } from "@/hooks/useStudioQuery";
import type { BeamData, NodeData } from "@/state/projectStore";
import { formatFr } from "@rdm-studio/ui";
import { formatFixed } from "@/lib/units";

/**
 * Metric dimension lines (v1.6.0, requirement 3): RDM-style cotation
 * along every member axis — offset extension ticks, a measured line and a
 * `JetBrains Mono` metric label (`4,00 m`) — toggled by the `Cotes`
 * switch in `LayerToolbar`. Uses a single lightweight `useFrame` DOM
 * overlay instead of `@react-three/drei` `<Html>` so React 19 layout commits
 * never create/unmount nested roots inside `<Canvas>`.
 */

const ACCENT = "#1D4ED8";

const fr = formatFr;

interface DimEntry {
  key: number;
  a: [number, number, number];
  b: [number, number, number];
  labelPos: [number, number, number];
  length: number;
}

function DimensionLineGeometry({
  a,
  b,
}: {
  a: [number, number, number];
  b: [number, number, number];
}) {
  return (
    <group>
      <Line points={[a, b]} color={ACCENT} lineWidth={1.25} dashed={false} />
      <Line
        points={[
          [a[0], a[1], a[2] - 0.035],
          [a[0], a[1], a[2] + 0.035],
        ]}
        color={ACCENT}
        lineWidth={1.25}
      />
      <Line
        points={[
          [b[0], b[1], b[2] - 0.035],
          [b[0], b[1], b[2] + 0.035],
        ]}
        color={ACCENT}
        lineWidth={1.25}
      />
    </group>
  );
}

function ProjectedDimensionLabels({ lines }: { lines: DimEntry[] }) {
  const { camera, gl, size } = useThree();
  const overlayRef = useRef<HTMLDivElement | null>(null);
  const itemRefs = useRef<Map<number, HTMLSpanElement>>(new Map());
  const vec = useMemo(() => new THREE.Vector3(), []);

  useEffect(() => {
    const parent = gl.domElement.parentElement;
    if (!parent) return;
    const div = document.createElement("div");
    div.setAttribute("data-testid", "dimension-labels-overlay");
    div.style.position = "absolute";
    div.style.inset = "0";
    div.style.pointerEvents = "none";
    div.style.userSelect = "none";
    div.style.overflow = "hidden";
    div.style.zIndex = "19";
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
    const keepKeys = new Set(lines.map((l) => l.key));
    for (const [key, el] of itemRefs.current.entries()) {
      if (!keepKeys.has(key)) {
        el.remove();
        itemRefs.current.delete(key);
      }
    }
    for (const line of lines) {
      let span = itemRefs.current.get(line.key);
      if (!span) {
        span = document.createElement("span");
        span.style.position = "absolute";
        span.style.left = "0";
        span.style.top = "0";
        span.style.willChange = "transform";
        span.className =
          "font-data inline-block whitespace-nowrap rounded-xs border border-accent-ring bg-accent-tint/95 px-1.5 py-0.5 text-[10px] leading-none text-accent [font-variant-numeric:tabular-nums]";
        span.setAttribute("data-testid", "dimension-label");
        host.appendChild(span);
        itemRefs.current.set(line.key, span);
      }
      span.textContent = `${fr(line.length)} m`;
    }
  }, [lines]);

  useFrame(() => {
    if (lines.length === 0) return;
    camera.updateMatrixWorld();
    const halfW = size.width * 0.5;
    const halfH = size.height * 0.5;
    for (const line of lines) {
      const span = itemRefs.current.get(line.key);
      if (!span) continue;
      vec.set(line.labelPos[0], line.labelPos[1], line.labelPos[2]);
      vec.project(camera);
      if (vec.z > 1) {
        span.style.display = "none";
        continue;
      }
      span.style.display = "inline-block";
      const x = formatFixed(vec.x * halfW + halfW, 2);
      const y = formatFixed(-vec.y * halfH + halfH, 2);
      span.style.transform = `translate3d(${x}px, ${y}px, 0) translate(-50%, -50%)`;
    }
  });

  return null;
}

export function DimensionLines({
  nodes,
  beams,
  pathname,
}: {
  nodes: NodeData[];
  beams: BeamData[];
  pathname: string;
}) {
  const { layers } = useViewportParams();
  const dimsOn = layers.dims;
  const lines = useMemo(() => {
    if (dimsOn === false || pathname === "/report") {
      return [];
    }
    const out: DimEntry[] = [];
    for (const beam of beams) {
      const n1 = nodes.find((n) => n.id === beam.n1);
      const n2 = nodes.find((n) => n.id === beam.n2);
      if (n1 === undefined || n2 === undefined) {
        continue;
      }
      const length = Math.hypot(n2.x - n1.x, n2.y - n1.y, n2.z - n1.z);
      if (length < 0.15) {
        continue;
      }
      const offset = Math.max(0.08, Math.min(0.22, length * 0.06));
      const a: [number, number, number] = [n1.x, n1.y, n1.z - offset];
      const b: [number, number, number] = [n2.x, n2.y, n2.z - offset];
      out.push({
        key: beam.id,
        a,
        b,
        labelPos: [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2 - 0.09],
        length,
      });
    }
    return out;
  }, [dimsOn, pathname, nodes, beams]);

  if (lines.length === 0) {
    return null;
  }
  return (
    <group userData={{ testId: "dimension-lines" }}>
      {lines.map((line) => (
        <DimensionLineGeometry key={line.key} a={line.a} b={line.b} />
      ))}
      <ProjectedDimensionLabels lines={lines} />
    </group>
  );
}
