import { useEffect } from "react";
import { useViewportStore } from "@/state/viewportStore";
import { useProjectStore } from "@/state/projectStore";

/**
 * M15 Part 2: Surface polygon drawing pick layer.
 * Captures clicks on the viewport when in surface tool mode and converts
 * screen coordinates to world coordinates on the active level plane (Z=0).
 * Works without WebGL via DOM events (fallback orthographic projection).
 */
export function SurfacePickLayer({
  onPoint,
}: {
  onPoint: (point: [number, number, number]) => void;
}): null {
  const toolMode = useViewportStore((s) => s.toolMode);
  const setSurfaceDrawGhost = useViewportStore((s) => s.setSurfaceDrawGhost);
  const levels = useProjectStore((s) => s.project.structure.levels);

  const WORLD_SCALE = 8;

  const pickHandler = (clientX: number, clientY: number): void => {
    const viewport = document.querySelector(
      '[data-testid="viewport-canvas"]',
    ) as HTMLElement | null;
    if (!viewport) {
      // Fallback: use document body dimensions
      const rect = document.body.getBoundingClientRect();
      const nx = (clientX - rect.left) / rect.width;
      const ny = (clientY - rect.top) / rect.height;
      const ndcX = nx * 2 - 1;
      const ndcY = 1 - ny * 2;
      const levelZ = levels?.[0]?.elevation ?? 0;
      onPoint([ndcX * WORLD_SCALE, ndcY * WORLD_SCALE, levelZ]);
      return;
    }

    const rect = viewport.getBoundingClientRect();
    const nx = (clientX - rect.left) / rect.width;
    const ny = (clientY - rect.top) / rect.height;
    const ndcX = nx * 2 - 1;
    const ndcY = 1 - ny * 2;

    const levelZ = levels?.[0]?.elevation ?? 0;

    onPoint([ndcX * WORLD_SCALE, ndcY * WORLD_SCALE, levelZ]);
  };

  useEffect(() => {
    if (toolMode !== "surface") return;
    const handler = (event: MouseEvent) => {
      if (event.button !== 0) return;
      pickHandler(event.clientX, event.clientY);
    };
    document.addEventListener("mousedown", handler, { capture: true });
    return () => {
      document.removeEventListener("mousedown", handler, { capture: true });
    };
  }, [toolMode, pickHandler]);

  // Ghost cursor update on mouse move (fallback without Three.js)
  useEffect(() => {
    if (toolMode !== "surface") return;
    const handler = (event: MouseEvent) => {
      const viewport = document.querySelector(
        '[data-testid="viewport-canvas"]',
      ) as HTMLElement | null;
      if (!viewport) return;
      const rect = viewport.getBoundingClientRect();
      const nx = (event.clientX - rect.left) / rect.width;
      const ny = (event.clientY - rect.top) / rect.height;
      const ndcX = nx * 2 - 1;
      const ndcY = 1 - ny * 2;
      const current = useViewportStore.getState().surfaceDrawGhost;
      setSurfaceDrawGhost({
        ...(current ?? { points: [], cursor: [0, 0, 0] }),
        cursor: [ndcX * WORLD_SCALE, ndcY * WORLD_SCALE, 0],
      });
    };
    document.addEventListener("mousemove", handler, { capture: true });
    return () => {
      document.removeEventListener("mousemove", handler, { capture: true });
    };
  }, [toolMode, setSurfaceDrawGhost]);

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
