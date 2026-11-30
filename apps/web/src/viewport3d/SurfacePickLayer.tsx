import { useEffect, useRef } from "react";
import { useThree } from "@react-three/fiber";
import * as THREE from "three";
import { useViewportStore } from "@/state/viewportStore";
import { useProjectStore } from "@/state/projectStore";

const _LEVEL_TOL = 1e-3;

/**
 * M15 Part 2: Surface polygon drawing pick layer.
 * Captures clicks on the canvas when in surface tool mode and converts
 * screen coordinates to world coordinates on the active level plane (Z=0).
 */
export function SurfacePickLayer({
  onPoint,
}: {
  onPoint: (point: [number, number, number]) => void;
}): null {
  const toolMode = useViewportStore((s) => s.toolMode);
  const { camera, gl, raycaster } = useThree();
  const _nodes = useProjectStore((s) => s.project.structure.nodes);
  const levels = useProjectStore((s) => s.project.structure.levels ?? []);
  const ghost = useViewportStore((s) => s.surfaceDrawGhost);
  const setSurfaceDrawGhost = useViewportStore((s) => s.setSurfaceDrawGhost);
  const ghostRef = useRef(ghost);
  ghostRef.current = ghost;

  useEffect(() => {
    if (toolMode !== "surface") {
      return;
    }
    const dom = gl.domElement;
    const handler = (event: PointerEvent) => {
      // Only handle left clicks
      if (event.button !== 0) return;

      const rect = dom.getBoundingClientRect();
      const ndc = {
        x: ((event.clientX - rect.left) / rect.width) * 2 - 1,
        y: -((event.clientY - rect.top) / rect.height) * 2 + 1,
      };

      raycaster.setFromCamera(new THREE.Vector2(ndc.x, ndc.y), camera);

      // Find the active level Z (default 0)
      let levelZ = 0;
      if (levels.length > 0) {
        // Use the level closest to the camera target or default to first
        const firstLevel = levels[0];
        if (firstLevel) levelZ = firstLevel.elevation;
      }

      // Intersect with the level plane
      const plane = new THREE.Plane(new THREE.Vector3(0, 0, 1), -levelZ);
      const intersection = new THREE.Vector3();
      raycaster.ray.intersectPlane(plane, intersection);

      if (intersection) {
        const point: [number, number, number] = [intersection.x, intersection.y, intersection.z];
        onPoint(point);
      }
    };

    dom.addEventListener("pointerdown", handler);
    return () => dom.removeEventListener("pointerdown", handler);
  }, [toolMode, camera, gl, raycaster, levels, onPoint]);

  // Update ghost cursor position on mouse move
  useEffect(() => {
    if (toolMode !== "surface") {
      setSurfaceDrawGhost(null);
      return;
    }

    const dom = gl.domElement;
    const handler = (event: PointerEvent) => {
      const rect = dom.getBoundingClientRect();
      const ndc = {
        x: ((event.clientX - rect.left) / rect.width) * 2 - 1,
        y: -((event.clientY - rect.top) / rect.height) * 2 + 1,
      };

      raycaster.setFromCamera(new THREE.Vector2(ndc.x, ndc.y), camera);

      let levelZ = 0;
      if (levels.length > 0) {
        const firstLevel = levels[0];
        if (firstLevel) levelZ = firstLevel.elevation;
      }

      const plane = new THREE.Plane(new THREE.Vector3(0, 0, 1), -levelZ);
      const intersection = new THREE.Vector3();
      raycaster.ray.intersectPlane(plane, intersection);

      if (intersection && ghostRef.current) {
        const currentGhost = ghostRef.current;
        setSurfaceDrawGhost({
          ...currentGhost,
          cursor: [intersection.x, intersection.y, intersection.z],
        });
      } else if (intersection && !ghostRef.current) {
        setSurfaceDrawGhost({
          points: [],
          cursor: [intersection.x, intersection.y, intersection.z],
        });
      }
    };

    dom.addEventListener("pointermove", handler);
    return () => dom.removeEventListener("pointermove", handler);
  }, [toolMode, camera, gl, raycaster, levels, setSurfaceDrawGhost]);

  // Handle Escape to cancel
  useEffect(() => {
    if (toolMode !== "surface") return;
    const handler = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setSurfaceDrawGhost(null);
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [toolMode, setSurfaceDrawGhost]);

  return null;
}
