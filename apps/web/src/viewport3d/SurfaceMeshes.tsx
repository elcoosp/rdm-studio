import * as THREE from "three";
import { useMemo } from "react";
import { Html } from "@react-three/drei";
import type { SurfaceData } from "@/state/projectStore";
import type { SurfaceResult } from "@/wasmBridge/workerClient";

export interface SurfaceMeshesProps {
  surfaces: SurfaceData[];
  surfaceResult: SurfaceResult | null;
  contourQuantity: "von_mises_top" | "von_mises_bottom" | "uz";
  contourScale: number;
  wireframe: boolean;
  onPick?: (surfaceId: number) => void;
}

const VON_MISES_STOPS: [number, [number, number, number]][] = [
  [0.0, [0.11, 0.31, 0.92]],
  [0.25, [0.02, 0.71, 0.83]],
  [0.5, [0.06, 0.73, 0.51]],
  [0.75, [0.96, 0.62, 0.04]],
  [1.0, [0.86, 0.15, 0.15]],
];

function lerpColor(t: number, stops: [number, [number, number, number]][]): [number, number, number] {
  const clamped = Math.min(1, Math.max(0, t));
  for (let i = 1; i < stops.length; i++) {
    const upper = stops[i];
    const lower = stops[i - 1];
    if (upper && lower && clamped <= upper[0]) {
      const [t1, c1] = upper;
      const [t0, c0] = lower;
      if (clamped === t1) return c1;
      if (clamped === t0) return c0;
      const local = (clamped - t0) / (t1 - t0);
      return [
        c0[0] + local * (c1[0] - c0[0]),
        c0[1] + local * (c1[1] - c0[1]),
        c0[2] + local * (c1[2] - c0[2]),
      ];
    }
  }
  return stops[stops.length - 1]?.[1] ?? [1, 0, 0];
}

export function SurfaceMeshes({
  surfaces,
  surfaceResult,
  contourQuantity,
  contourScale,
  wireframe,
  onPick: _onPick,
}: SurfaceMeshesProps) {
  const surfaceMesh = useMemo(() => {
    if (!surfaceResult || surfaceResult.nodes.length === 0) return null;

    const nodes = surfaceResult.nodes;
    const quads = surfaceResult.quads;
    const tris = surfaceResult.tris;
    const elementVonMises = surfaceResult.element_von_mises;
    const displacements = surfaceResult.displacements;
    const quality = surfaceResult.quality;

    const geometry = new THREE.BufferGeometry();
    const positions: number[] = [];
    const colors: number[] = [];
    const indices: number[] = [];
    let vertexIndex = 0;

    const maxVonMises = Math.max(...elementVonMises, 1e-12);
    const maxUz = surfaceResult.peak_uz || 1e-12;

    for (let q = 0; q < quads.length; q += 4) {
      const q0 = quads[q];
      const q1 = quads[q + 1];
      const q2 = quads[q + 2];
      const q3 = quads[q + 3];
      if (q0 === undefined || q1 === undefined || q2 === undefined || q3 === undefined) continue;

      const v0 = [nodes[q0 * 3] ?? 0, nodes[q0 * 3 + 1] ?? 0, nodes[q0 * 3 + 2] ?? 0];
      const v1 = [nodes[q1 * 3] ?? 0, nodes[q1 * 3 + 1] ?? 0, nodes[q1 * 3 + 2] ?? 0];
      const v2 = [nodes[q2 * 3] ?? 0, nodes[q2 * 3 + 1] ?? 0, nodes[q2 * 3 + 2] ?? 0];
      const v3 = [nodes[q3 * 3] ?? 0, nodes[q3 * 3 + 1] ?? 0, nodes[q3 * 3 + 2] ?? 0];

      const vonMises = elementVonMises[q / 4] ?? 0;
      const uz0 = Math.abs(displacements[q0 * 6 + 2] ?? 0) * contourScale;
      const uz1 = Math.abs(displacements[q1 * 6 + 2] ?? 0) * contourScale;
      const uz2 = Math.abs(displacements[q2 * 6 + 2] ?? 0) * contourScale;
      const uz3 = Math.abs(displacements[q3 * 6 + 2] ?? 0) * contourScale;

      let ratio = 0;
      if (contourQuantity === "von_mises_top") ratio = vonMises / maxVonMises;
      else if (contourQuantity === "von_mises_bottom") ratio = vonMises / maxVonMises;
      else ratio = Math.max(uz0, uz1, uz2, uz3) / maxUz;

      const color: [number, number, number] = lerpColor(ratio, VON_MISES_STOPS);

      [v0, v1, v2, v3].forEach((v) => {
        positions.push(v[0] ?? 0, v[1] ?? 0, v[2] ?? 0);
        colors.push(color[0], color[1], color[2]);
      });

      indices.push(vertexIndex, vertexIndex + 1, vertexIndex + 2);
      indices.push(vertexIndex, vertexIndex + 2, vertexIndex + 3);
      vertexIndex += 4;
    }

    for (let t = 0; t < tris.length; t += 3) {
      const t0 = tris[t];
      const t1 = tris[t + 1];
      const t2 = tris[t + 2];
      if (t0 === undefined || t1 === undefined || t2 === undefined) continue;

      const v0 = [nodes[t0 * 3] ?? 0, nodes[t0 * 3 + 1] ?? 0, nodes[t0 * 3 + 2] ?? 0];
      const v1 = [nodes[t1 * 3] ?? 0, nodes[t1 * 3 + 1] ?? 0, nodes[t1 * 3 + 2] ?? 0];
      const v2 = [nodes[t2 * 3] ?? 0, nodes[t2 * 3 + 1] ?? 0, nodes[t2 * 3 + 2] ?? 0];

      const elementIdx = quads.length / 4 + t / 3;
      const vonMises = elementVonMises[elementIdx] ?? 0;
      const uz0 = Math.abs(displacements[t0 * 6 + 2] ?? 0) * contourScale;
      const uz1 = Math.abs(displacements[t1 * 6 + 2] ?? 0) * contourScale;
      const uz2 = Math.abs(displacements[t2 * 6 + 2] ?? 0) * contourScale;

      let ratio = 0;
      if (contourQuantity === "von_mises_top") ratio = vonMises / maxVonMises;
      else if (contourQuantity === "von_mises_bottom") ratio = vonMises / maxVonMises;
      else ratio = Math.max(uz0, uz1, uz2) / maxUz;

      const color: [number, number, number] = lerpColor(ratio, VON_MISES_STOPS);

      [v0, v1, v2].forEach((v) => {
        positions.push(v[0] ?? 0, v[1] ?? 0, v[2] ?? 0);
        colors.push(color[0], color[1], color[2]);
      });

      indices.push(vertexIndex, vertexIndex + 1, vertexIndex + 2);
      vertexIndex += 3;
    }

    geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
    geometry.setAttribute("color", new THREE.Float32BufferAttribute(colors, 3));
    geometry.setIndex(indices);
    geometry.computeVertexNormals();

    return { geometry, quality };
  }, [surfaceResult, contourQuantity, contourScale]);

  if (!surfaceMesh) return null;

  return (
    <group data-testid="surface-meshes">
      <mesh geometry={surfaceMesh.geometry} data-testid="surface-mesh">
        <meshStandardMaterial
          vertexColors
          side={THREE.DoubleSide}
          wireframe={wireframe}
          transparent
          opacity={wireframe ? 0.5 : 1.0}
        />
      </mesh>
      {wireframe && (
        <group>
          {surfaces.map((surface) => (
            <SurfaceMeshBadge
              key={surface.id}
              surface={surface}
              quality={surfaceMesh.quality}
            />
          ))}
        </group>
      )}
    </group>
  );
}

interface SurfaceMeshBadgeProps {
  surface: SurfaceData;
  quality: [number, number];
}

function SurfaceMeshBadge({ surface, quality }: SurfaceMeshBadgeProps) {
  const aspectRatio = quality[0].toFixed(1);
  const minAngle = quality[1].toFixed(0);

  return (
    <group data-testid="surface-mesh-badge">
      <Html
        position={[surface.polygon[0]?.[0] ?? 0, surface.polygon[0]?.[1] ?? 0, 0.5]}
        center
      >
        <div
          className="font-data pointer-events-none whitespace-nowrap rounded-[4px] border border-accent-ring bg-panel/95 px-2 py-1 text-[11px] text-ink-primary shadow-[0_4px_12px_rgba(15,23,42,0.10)] [font-variant-numeric:tabular-nums]"
        >
          <span>quads</span>
          <span>·</span>
          <span>élancement {aspectRatio}</span>
          <span>·</span>
          <span>min ∠ {minAngle}°</span>
        </div>
      </Html>
    </group>
  );
}