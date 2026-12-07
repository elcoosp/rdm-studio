import { useMemo } from "react";
import { Html, Line } from "@react-three/drei";
import * as THREE from "three";
import { useProjectStore } from "@/state/projectStore";
import { useViewportStore } from "@/state/viewportStore";

const ACCENT = "#1D4ED8";
const FILL = "rgba(29, 78, 216, 0.15)";

// type Point3D = [number, number, number];

export function SurfaceDrawGhost(): React.ReactElement | null {
  const toolMode = useViewportStore((s) => s.toolMode);
  const ghost = useViewportStore((s) => s.surfaceDrawGhost) as {
    points: [number, number, number][];
    cursor: [number, number, number] | null;
  } | null;
  const _nodes = useProjectStore((s) => s.project.structure.nodes);

  if (toolMode !== "surface" || ghost === null || ghost.points.length === 0) {
    return null;
  }

  const { points, cursor } = ghost;
  const allPoints: [number, number, number][] = cursor ? [...points, cursor] : points;
  const isClosed = points.length >= 3 && cursor !== null;

  // Create polygon mesh for fill
  const polygonGeometry = useMemo(() => {
    const shape = new THREE.Shape();
    if (allPoints.length >= 3) {
      const first = allPoints[0];
      if (first) {
        shape.moveTo(first[0], first[1]);
        for (let i = 1; i < allPoints.length; i++) {
          const pt = allPoints[i];
          if (pt) shape.lineTo(pt[0], pt[1]);
        }
        if (isClosed) {
          const firstPt = allPoints[0];
          if (firstPt) shape.lineTo(firstPt[0], firstPt[1]);
        }
      }
    }
    const geometry = new THREE.ShapeGeometry(shape);
    geometry.rotateX(-Math.PI / 2);
    return geometry;
  }, [allPoints, isClosed]);

  return (
    <group userData={{ testId: "surface-draw-ghost" }}>
      {/* Polygon edges */}
      {allPoints.length >= 2 && (
        <Line
          points={allPoints.map((p) => [p[0], p[1], p[2]])}
          color={ACCENT}
          lineWidth={2}
          dashed
          dashSize={0.25}
          gapSize={0.15}
        />
      )}
      {/* Closing edge when cursor is near first point */}
      {isClosed && (
        <Line
          points={[
            [
              allPoints[allPoints.length - 1]?.[0] ?? 0,
              allPoints[allPoints.length - 1]?.[1] ?? 0,
              allPoints[allPoints.length - 1]?.[2] ?? 0,
            ],
            [allPoints[0]?.[0] ?? 0, allPoints[0]?.[1] ?? 0, allPoints[0]?.[2] ?? 0],
          ]}
          color={ACCENT}
          lineWidth={2}
          dashed
          dashSize={0.25}
          gapSize={0.15}
        />
      )}
      {/* Polygon fill */}
      {polygonGeometry && allPoints.length >= 3 && (
        <mesh geometry={polygonGeometry}>
          <meshBasicMaterial
            color={FILL}
            side={THREE.DoubleSide}
            transparent
            opacity={0.3}
            depthWrite={false}
          />
        </mesh>
      )}
      {/* Vertex markers */}
      {points.map((point, i) => (
        <mesh
          key={i}
          position={[point[0], point[1], point[2] + 0.01]}
          userData={{ testId: "surface-vertex-" + i }}
        >
          <circleGeometry args={[0.15, 8]} />
          <meshBasicMaterial color={ACCENT} />
        </mesh>
      ))}
      {/* Live cursor marker */}
      {cursor !== null && (
        <mesh
          position={[cursor[0], cursor[1], cursor[2] + 0.01]}
          userData={{ testId: "surface-cursor" }}
        >
          <circleGeometry args={[0.1, 8]} />
          <meshBasicMaterial color={ACCENT} transparent opacity={0.7} />
        </mesh>
      )}
      {/* HUD */}
      {points.length > 0 && cursor !== null && (
        <Html
          position={[
            ((points[0]?.[0] ?? 0) + cursor[0]) / 2,
            ((points[0]?.[1] ?? 0) + cursor[1]) / 2,
            0.5,
          ]}
          center
          zIndexRange={[20, 0]}
        >
          <div
            data-testid="surface-draw-ghost-hud"
            className="font-data pointer-events-none flex items-center gap-2 whitespace-nowrap rounded-sm border border-accent-ring bg-panel/95 px-2 py-1 text-[11px] text-ink-primary shadow-[0_4px_12px_rgba(15,23,42,0.10)] [font-variant-numeric:tabular-nums]"
          >
            <span>Sommets: {points.length}</span>
            {isClosed && (
              <span className="rounded-xs bg-pass-bg px-1 font-semibold text-pass-text">
                Enter pour valider
              </span>
            )}
          </div>
        </Html>
      )}
    </group>
  );
}
