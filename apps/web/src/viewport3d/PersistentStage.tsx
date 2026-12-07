import { Kbd } from "@/components/ui/kbd";
import { STEEL_GRADE_235JR } from "@/lib/catalogDefaults";
import { formatFixed } from "@/lib/units";
import {
  BeamSegment,
  NodePin,
  ProfileAngle,
  ProfileChs,
  ProfileHea,
  ProfileIpe,
  ProfileRhs,
  ProfileUpn,
  SupportFixed,
  SupportPinned,
  SupportRoller,
} from "@rdm-studio/ui/icons";
import { formatFr } from "@rdm-studio/ui";
import { useEffect, useMemo, useRef, useState, type ReactElement } from "react";
import { useLocation, useMatches, useNavigate, useRouterState } from "@tanstack/react-router";
import { useLingui } from "@lingui/react/macro";
import { toast } from "sonner";
import * as THREE from "three";
import { useThree } from "@react-three/fiber";
import { useProjectStore } from "@/state/projectStore";
import { useStageStore, captureViewportPng } from "@/state/stageStore";
import { ForceDiagram3DLayer } from "./ForceDiagrams3D";
import { useSelectedIds, useViewportParams } from "@/hooks/useStudioQuery";
import { useViewportStore } from "@/state/viewportStore";
import { ViewportCanvas } from "./ViewportCanvas";
import {
  BeamMeshes,
  buildBeamGeometry,
  nodePositions,
  hexToRgb,
  familyColorOf,
  TurnbuckleMarkers,
} from "./BeamMeshes";
import { useLastReport } from "@/wasmBridge/workerClient";
import { SupportMarkers } from "./SupportMarkers";
import { NodeMarkers } from "./NodeMarkers";
import { ForceVectors3D } from "./ForceVectors3D";
import { CuttingPlane } from "./CuttingPlane";
import { ViewportLabels } from "./ViewportLabels";
import { DimensionLines } from "./DimensionLines";
import { useBeamBoundsTree, pickBeamAtRay, recordPickProbeFromResult } from "./useBvhPicking";
import { beamProfileLookup } from "./ProfileShapes";
import { DrawGhost } from "./DrawGhost";
import { SurfaceDrawGhost } from "./SurfaceDrawGhost";
import { SurfacePickLayer } from "./SurfacePickLayer";
import { SurfaceMeshes } from "./SurfaceMeshes";
import { SurfaceContourLegend } from "./SurfaceContourLegend";
import { autoSplitOnDraw as autoSplitDrawnBeam } from "@/modeling/modelCleanup";
import type { SectionDims } from "@/wasmBridge/workerClient";
import { feaClient, type SurfaceResult } from "@/wasmBridge/workerClient";
import {
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuRoot,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "@/components/ui/context-menu";

/**
 * PersistentStage (v1.6.0, requirement 1): ONE WebGL stage mounted once in
 * `__root.tsx` for Steps 1–4. The `<Canvas>` NEVER unmounts across
 * `/geometry`, `/supports`, `/loads`, `/results` — user orbit/zoom/pan
 * survives every step switch — and ONE BVH-indexed `BufferGeometry`
 * serves both rendering (`BeamMeshes`) and picking (raycast layer).
 *
 * v2.1.2 (audit `519229b`): the shared geometry memoization is STABILIZED
 * — it depends only on the model identity and the meaningful render
 * inputs (`colorRatios` / `displacements` / `deformScale`), never on the
 * route's getter identities, so unrelated state ticks (hover, picking
 * latency, URL params) can no longer rebuild & dispose the BVH tree.
 *
 * The stage is glued over the active route's registered slot pane every
 * animation frame (fixed positioning updated by direct style writes, so
 * layout changes never re-render the React tree), and stays alive —
 * merely hidden — on `/report` so `captureViewportPng()` can embed a live
 * 3D snapshot into the A4 sheet & Takumi PDF. v2.1.2 adds a Base UI
 * right-click context menu on beams/nodes and the 24px metrological
 * status bar (`Repère Z-up · Grille · Sélection · [F] Cadrer`).
 */

/** Re-renders on every R3F frame; writes the capture bridge once. */
function CaptureBridge(): null {
  const gl = useThree((s) => s.gl);
  const scene = useThree((s) => s.scene);
  const camera = useThree((s) => s.camera);
  useEffect(() => {
    useStageStore.getState().setCapture(() => {
      try {
        gl.render(scene, camera);
        return gl.domElement.toDataURL("image/png");
      } catch {
        return null;
      }
    });
    return () => {
      useStageStore.getState().setCapture(null);
    };
  }, [gl, scene, camera]);
  return null;
}

/**
 * Canvas-level pointer picking through the SHARED BVH-indexed geometry
 * (one geometry for rendering AND picking — no duplicate build).
 */
function StagePickLayer({
  geometry,
  onPick,
}: {
  geometry: THREE.BufferGeometry | null;
  onPick: (beamId: number | null, ms: number) => void;
}) {
  useBeamBoundsTree(geometry);
  const { camera, gl } = useThree();
  const toolMode = useViewportStore((s) => s.toolMode);
  const pickRef = useRef(onPick);
  pickRef.current = onPick;
  useEffect(() => {
    if (geometry === null || toolMode !== "select") {
      return;
    }
    const dom = gl.domElement;
    const handler = (event: PointerEvent) => {
      const rect = dom.getBoundingClientRect();
      const ndc = {
        x: ((event.clientX - rect.left) / rect.width) * 2 - 1,
        y: -((event.clientY - rect.top) / rect.height) * 2 + 1,
      };
      const raycaster = new THREE.Raycaster();
      raycaster.setFromCamera(new THREE.Vector2(ndc.x, ndc.y), camera);
      const result = pickBeamAtRay(raycaster, geometry);
      // M24: every pointerdown raycast lands a PickProbe frame on the
      // flight-recorder timeline (module-level ring — zero re-renders).
      recordPickProbeFromResult(result);
      pickRef.current(result.beamId, result.lastSelectionMs);
    };
    dom.addEventListener("pointerdown", handler);
    return () => dom.removeEventListener("pointerdown", handler);
  }, [geometry, camera, gl, toolMode]);
  return null;
}

/** Where the last stage right-click landed (member + nearest node). */
interface StageContextPick {
  beamId: number | null;
  nodeId: number | null;
  clientX: number;
  clientY: number;
}

/**
 * In-canvas bridge resolving the right-click target: BVH member pick plus
 * the nearest endpoint node (distance to the ray), surfaced to the DOM
 * context menu through a ref (never a re-render per event).
 */
function StageContextMenuBridge({
  geometry,
  nodes,
  onPick,
}: {
  geometry: THREE.BufferGeometry | null;
  nodes: { id: number; x: number; y: number; z: number }[];
  onPick: (pick: StageContextPick) => void;
}) {
  const { camera, gl } = useThree();
  const pickRef = useRef(onPick);
  pickRef.current = onPick;
  const nodesRef = useRef(nodes);
  nodesRef.current = nodes;
  useEffect(() => {
    if (geometry === null) {
      return;
    }
    const dom = gl.domElement;
    const handler = (event: MouseEvent) => {
      const rect = dom.getBoundingClientRect();
      const ndc = {
        x: ((event.clientX - rect.left) / rect.width) * 2 - 1,
        y: -((event.clientY - rect.top) / rect.height) * 2 + 1,
      };
      const raycaster = new THREE.Raycaster();
      raycaster.setFromCamera(new THREE.Vector2(ndc.x, ndc.y), camera);
      const result = pickBeamAtRay(raycaster, geometry);
      let nodeId: number | null = null;
      if (result.beamId !== null) {
        // Nearest node to the ray (contextual node target for Encastrer /
        // Inspecter — the member under the pointer defines the vicinity).
        let bestDist = Number.POSITIVE_INFINITY;
        for (const n of nodesRef.current) {
          const d = raycaster.ray.distanceToPoint(new THREE.Vector3(n.x, n.y, n.z));
          if (d < bestDist) {
            bestDist = d;
            nodeId = n.id;
          }
        }
      }
      pickRef.current({
        beamId: result.beamId,
        nodeId,
        clientX: event.clientX,
        clientY: event.clientY,
      });
    };
    dom.addEventListener("contextmenu", handler);
    return () => dom.removeEventListener("contextmenu", handler);
  }, [geometry, camera, gl]);
  return null;
}

/** Screen-space magnetic 2-click CAD beam & node tools bound directly to canvas pointer events. */
function ModelTools({ nodes }: { nodes: { id: number; x: number; y: number; z: number }[] }) {
  const toolMode = useViewportStore((s) => s.toolMode);
  const { camera, gl, size } = useThree();
  const { t } = useLingui();
  const { snapStep, view } = useViewportParams();
  const addNode = useProjectStore((s) => s.addNode);
  const addBeam = useProjectStore((s) => s.addBeam);
  const loadProject = useProjectStore((s) => s.loadProject);
  const beams = useProjectStore((s) => s.project.structure.beams);
  const autoSplit = useViewportStore((s) => s.autoSplitOnDraw);
  const setDrawGhost = useViewportStore((s) => s.setDrawGhost);
  const { selectNode } = useSelectedIds();

  const pendingRef = useRef<number | null>(null);
  const [pendingId, setPendingId] = useState<number | null>(null);
  const [hoveredNodeId, setHoveredNodeId] = useState<number | null>(null);
  const modelRef = useRef({ nodes, beams });
  modelRef.current = { nodes, beams };

  useEffect(() => {
    if (toolMode !== "beam") {
      pendingRef.current = null;
      setPendingId(null);
      setHoveredNodeId(null);
      setDrawGhost(null);
    }
  }, [toolMode, setDrawGhost]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        pendingRef.current = null;
        setPendingId(null);
        setDrawGhost(null);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [setDrawGhost]);

  useEffect(() => {
    if (toolMode !== "beam" && toolMode !== "node") {
      return;
    }
    const dom = gl.domElement;
    const proj = new THREE.Vector3();
    const raycaster = new THREE.Raycaster();
    const ndc = new THREE.Vector2();
    const hitPoint = new THREE.Vector3();

    const snap = (v: number): number => Math.round(v / snapStep) * snapStep;

    const findNearestScreenNode = (clientX: number, clientY: number, radiusPx = 28) => {
      const rect = dom.getBoundingClientRect();
      const mx = clientX - rect.left;
      const my = clientY - rect.top;
      let best: { id: number; x: number; y: number; z: number } | null = null;
      let bestPx = radiusPx;
      for (const n of modelRef.current.nodes) {
        proj.set(n.x, n.y, n.z).project(camera);
        if (proj.z > 1) continue;
        const sx = (proj.x * 0.5 + 0.5) * size.width;
        const sy = (-proj.y * 0.5 + 0.5) * size.height;
        const d = Math.hypot(sx - mx, sy - my);
        if (d < bestPx) {
          bestPx = d;
          best = n;
        }
      }
      return best;
    };

    const raycastWorkplane = (
      clientX: number,
      clientY: number,
    ): { x: number; y: number; z: number } | null => {
      const rect = dom.getBoundingClientRect();
      ndc.x = ((clientX - rect.left) / rect.width) * 2 - 1;
      ndc.y = -((clientY - rect.top) / rect.height) * 2 + 1;
      raycaster.setFromCamera(ndc, camera);

      const currentNodes = modelRef.current.nodes;
      const armed =
        pendingRef.current !== null
          ? (currentNodes.find((n) => n.id === pendingRef.current) ?? null)
          : null;

      const isPlanarXZ =
        currentNodes.length >= 2 &&
        currentNodes.every((n) => Math.abs(n.y - currentNodes[0]!.y) < 1e-3) &&
        currentNodes.some((n) => Math.abs(n.z - currentNodes[0]!.z) > 1e-3);

      const plane = new THREE.Plane();
      if (view === "face-xz" || (view === "iso" && isPlanarXZ)) {
        const firstNode = currentNodes[0];
        const y0 = armed ? armed.y : firstNode ? firstNode.y : 0;
        plane.setFromNormalAndCoplanarPoint(
          new THREE.Vector3(0, 1, 0),
          new THREE.Vector3(0, y0, 0),
        );
      } else if (view === "side-yz") {
        const x0 = armed ? armed.x : 0;
        plane.setFromNormalAndCoplanarPoint(
          new THREE.Vector3(1, 0, 0),
          new THREE.Vector3(x0, 0, 0),
        );
      } else {
        const z0 = armed ? armed.z : 0;
        plane.setFromNormalAndCoplanarPoint(
          new THREE.Vector3(0, 0, 1),
          new THREE.Vector3(0, 0, z0),
        );
      }

      if (raycaster.ray.intersectPlane(plane, hitPoint) === null) {
        return null;
      }
      return {
        x: snap(hitPoint.x),
        y: snap(hitPoint.y),
        z: snap(hitPoint.z),
      };
    };

    const resolveOrCreateNode = (pt: { x: number; y: number; z: number }): number => {
      const existing = modelRef.current.nodes.find(
        (n) => Math.hypot(n.x - pt.x, n.y - pt.y, n.z - pt.z) < 0.015,
      );
      if (existing !== undefined) {
        return existing.id;
      }
      return addNode(pt.x, pt.y, pt.z);
    };

    const completeBeam = (n1: number, n2: number): void => {
      const newBeamId = addBeam(n1, n2, "IPE 200", STEEL_GRADE_235JR);
      if (autoSplit) {
        const result = autoSplitDrawnBeam(useProjectStore.getState().project, newBeamId);
        if (result.splitBeams > 0) {
          loadProject(result.project);
          toast.info(t`Poutre hôte découpée — ${result.splitBeams} tronçon(s) créé(s)`, {
            duration: 3_500,
          });
        }
      }
    };

    const onPointerMove = (event: PointerEvent) => {
      const nearNode = findNearestScreenNode(event.clientX, event.clientY, 28);
      setHoveredNodeId(nearNode ? nearNode.id : null);

      if (toolMode !== "beam") return;
      const armed = pendingRef.current;
      if (armed === null) return;
      const start = modelRef.current.nodes.find((n) => n.id === armed);
      if (start === undefined) return;

      const cursor =
        nearNode !== null
          ? { x: nearNode.x, y: nearNode.y, z: nearNode.z }
          : raycastWorkplane(event.clientX, event.clientY);
      if (cursor === null) return;

      const tol = 0.01;
      const dx = Math.abs(cursor.x - start.x);
      const dy = Math.abs(cursor.y - start.y);
      const dz = Math.abs(cursor.z - start.z);
      const axisLock =
        dy < tol && dz < tol && dx > tol
          ? "X"
          : dx < tol && dz < tol && dy > tol
            ? "Y"
            : dx < tol && dy < tol && dz > tol
              ? "Z"
              : null;
      setDrawGhost({ startNodeId: armed, cursor, axisLock });
    };

    let downPos = { x: 0, y: 0 };
    const onPointerDown = (event: PointerEvent) => {
      if (event.button !== 0) return;
      downPos = { x: event.clientX, y: event.clientY };
    };

    const onPointerUp = (event: PointerEvent) => {
      if (event.button !== 0) return;
      // Ignore camera orbit drags (> 5px movement)
      if (Math.hypot(event.clientX - downPos.x, event.clientY - downPos.y) > 5) {
        return;
      }
      const nearNode = findNearestScreenNode(event.clientX, event.clientY, 28);

      if (toolMode === "node") {
        if (nearNode !== null) {
          selectNode(nearNode.id);
          return;
        }
        const pt = raycastWorkplane(event.clientX, event.clientY);
        if (pt !== null) {
          const id = resolveOrCreateNode(pt);
          selectNode(id);
        }
        return;
      }

      // Beam tool: 1st click arms start node, 2nd click creates beam (and stops unless Shift held)
      let targetNodeId: number | null = null;
      let targetPt: { x: number; y: number; z: number } | null = null;
      if (nearNode !== null) {
        targetNodeId = nearNode.id;
        targetPt = { x: nearNode.x, y: nearNode.y, z: nearNode.z };
      } else {
        const pt = raycastWorkplane(event.clientX, event.clientY);
        if (pt !== null) {
          targetNodeId = resolveOrCreateNode(pt);
          targetPt = pt;
        }
      }
      if (targetNodeId === null || targetPt === null) return;

      if (pendingRef.current === null) {
        pendingRef.current = targetNodeId;
        setPendingId(targetNodeId);
        setDrawGhost({ startNodeId: targetNodeId, cursor: targetPt, axisLock: null });
        return;
      }
      const n1 = pendingRef.current;
      if (n1 !== targetNodeId) {
        completeBeam(n1, targetNodeId);
        if (event.shiftKey) {
          pendingRef.current = targetNodeId;
          setPendingId(targetNodeId);
          setDrawGhost({ startNodeId: targetNodeId, cursor: targetPt, axisLock: null });
        } else {
          pendingRef.current = null;
          setPendingId(null);
          setDrawGhost(null);
        }
      }
    };

    dom.addEventListener("pointermove", onPointerMove);
    dom.addEventListener("pointerdown", onPointerDown);
    dom.addEventListener("pointerup", onPointerUp);
    return () => {
      dom.removeEventListener("pointermove", onPointerMove);
      dom.removeEventListener("pointerdown", onPointerDown);
      dom.removeEventListener("pointerup", onPointerUp);
    };
  }, [
    toolMode,
    camera,
    gl,
    size.width,
    size.height,
    snapStep,
    view,
    addNode,
    addBeam,
    loadProject,
    autoSplit,
    setDrawGhost,
    selectNode,
    t,
  ]);

  if (toolMode !== "beam" && toolMode !== "node") {
    return null;
  }

  const armedNode = pendingId !== null ? (nodes.find((n) => n.id === pendingId) ?? null) : null;
  const hoveredNode =
    hoveredNodeId !== null ? (nodes.find((n) => n.id === hoveredNodeId) ?? null) : null;

  return (
    <group>
      {hoveredNode !== null ? (
        <mesh position={[hoveredNode.x, hoveredNode.y, hoveredNode.z]}>
          <sphereGeometry args={[0.22, 16, 12]} />
          <meshBasicMaterial color="#06B6D4" transparent opacity={0.45} depthWrite={false} />
        </mesh>
      ) : null}
      {armedNode !== null ? (
        <mesh position={[armedNode.x, armedNode.y, armedNode.z]}>
          <sphereGeometry args={[0.24, 16, 12]} />
          <meshBasicMaterial color="#1D4ED8" transparent opacity={0.55} depthWrite={false} />
        </mesh>
      ) : null}
    </group>
  );
}

export function PersistentStage(): ReactElement {
  const nodes = useProjectStore((s) => s.project.structure.nodes);
  // M10.3: buckled tension-only / compression-only members (slate dim).
  const lastReport = useLastReport();
  const inactiveBeamIds = useMemo(() => new Set(lastReport?.inactive_beam_ids ?? []), [lastReport]);
  const beams = useProjectStore((s) => s.project.structure.beams);
  const supports = useProjectStore((s) => s.project.structure.supports);
  const loads = useProjectStore((s) => s.project.structure.loads);
  const updateBeam = useProjectStore((s) => s.updateBeam);
  const subdivideBeam = useProjectStore((s) => s.subdivideBeam);
  const setSupport = useProjectStore((s) => s.setSupport);
  const removeBeam = useProjectStore((s) => s.removeBeam);
  const removeNode = useProjectStore((s) => s.removeNode);
  // v2.1.0: selection writes go to the URL (`?beam=` / `?node=`); layer
  // flags and the cutting plane are URL params too (zero store mirrors).
  const {
    selectBeam,
    selectNode,
    beamId: selectedBeamId,
    nodeId: selectedNodeId,
  } = useSelectedIds();
  const { layers, cutting, snapStep } = useViewportParams();
  const deleteBeamMode = useViewportStore((s) => s.deleteBeamMode);
  const contentGetter = useStageStore((s) => s.contentGetter);
  const optionsGetter = useStageStore((s) => s.optionsGetter);
  const pathname = useLocation().pathname;
  const matches = useMatches();
  const navigate = useNavigate();
  const { t } = useLingui();
  // The stage only covers the active leaf route when its staticData
  // declares `stageVisible: true` (report → false: the stage hides but
  // keeps rendering for the A4 snapshot).
  const stageVisible = matches.at(-1)?.staticData.stageVisible === true;
  const diagramsOn = useRouterState({ select: (s) => s.location.search.diagrams === 1 });
  const wrapRef = useRef<HTMLDivElement>(null);
  const [sectionDims, setSectionDims] = useState<Map<string, SectionDims>>(new Map());
  const [pickMs, setPickMs] = useState<number | undefined>(undefined);
  const [ctxPick, setCtxPick] = useState<StageContextPick | null>(null);
  const [ctxOpen, setCtxOpen] = useState(false);
  // M15 Part 2: surface solve state.
  const surfaces = useProjectStore((s) => s.project.structure.surfaces ?? []);
  const [surfaceResult, setSurfaceResult] = useState<SurfaceResult | null>(null);
  const [contourQuantity, setContourQuantity] = useState<
    "von_mises_top" | "von_mises_bottom" | "uz"
  >("von_mises_top");
  const [surfaceWireframe] = useState(false);

  useEffect(() => {
    let cancelled = false;
    void feaClient
      .fetchCatalog()
      .then((c) => {
        if (!cancelled) {
          setSectionDims(new Map(c.sectionDims.map((d) => [d.designation, d])));
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  // M15 Part 2: auto-solve surfaces when the surface list or contour settings change.
  useEffect(() => {
    if (surfaces.length === 0) {
      setSurfaceResult(null);
      return;
    }
    let cancelled = false;
    const spec = {
      surfaces,
      contour_quantity: contourQuantity,
    };
    void feaClient
      .solveSurface(spec)
      .then((result) => {
        if (!cancelled) setSurfaceResult(result);
      })
      .catch(() => {
        if (!cancelled) setSurfaceResult(null);
      });
    return () => {
      cancelled = true;
    };
  }, [surfaces, contourQuantity]);

  // v1.6.0: with a 0-node project the route's empty-state UI must stay
  // clickable — the stage hides itself until a model exists.
  const hasModel = nodes.length > 0;
  const hasModelRef = useRef(hasModel);
  hasModelRef.current = hasModel;
  const stageVisibleRef = useRef(stageVisible);
  stageVisibleRef.current = stageVisible;
  // Glue the stage over the active slot pane every frame: direct style
  // writes keep 60 FPS and never re-render the R3F tree.
  useEffect(() => {
    let raf = 0;
    let lastKey = "";
    const tick = () => {
      const el = wrapRef.current;
      const slot = useStageStore.getState().slotEl;
      const live = slot !== null && stageVisibleRef.current && hasModelRef.current;
      if (el !== null) {
        if (!live) {
          // No slot (Step 5): keep the last geometry, hide from view —
          // the canvas stays alive for captureViewportPng().
          if (lastKey !== "hidden") {
            // v2.0.2: cache the last live render BEFORE hiding so the
            // Step 5 A4 sheet and the Takumi PDF embed a populated 3D
            // snapshot instead of a cleared blank buffer.
            const png = useStageStore.getState().capture?.() ?? null;
            if (png !== null) {
              useStageStore.getState().setLastSnapshot(png);
            }
            el.style.visibility = "hidden";
            el.style.pointerEvents = "none";
            lastKey = "hidden";
          }
        } else {
          const r = slot.getBoundingClientRect();
          let effectiveRight = r.right;
          const sashFrame = slot.closest<HTMLElement>("[data-sashay-frame]");
          if (sashFrame !== null) {
            const isDragging = sashFrame.hasAttribute("data-dragging");
            const dragMark = isDragging
              ? sashFrame.querySelector<HTMLElement>("[data-sashay-mark][data-primary]")
              : null;
            const sepEdge = sashFrame.querySelector<HTMLElement>(
              '[data-sashay-edge][role="separator"]',
            );
            const boundEl = dragMark ?? sepEdge;
            if (boundEl !== null) {
              const boundLeft = boundEl.getBoundingClientRect().left;
              if (boundLeft > r.left + 80) {
                effectiveRight = Math.min(effectiveRight, boundLeft - 4);
              }
            }
          }
          const effectiveWidth = Math.max(0, effectiveRight - r.left);
          if (effectiveWidth < 120 || r.height < 120) {
            if (lastKey !== "collapsed") {
              el.style.visibility = "hidden";
              el.style.pointerEvents = "none";
              lastKey = "collapsed";
            }
          } else {
            const isResultsSlot = useStageStore.getState().slotKey === "results";
            const key = `${isResultsSlot ? "1" : "0"}|${formatFixed(r.left, 1)}|${formatFixed(r.top, 1)}|${formatFixed(effectiveWidth, 1)}|${formatFixed(r.height, 1)}`;
            if (lastKey !== key) {
              el.style.visibility = "visible";
              el.style.pointerEvents = "auto";
              el.style.left = `${r.left}px`;
              el.style.top = `${r.top}px`;
              el.style.width = `${effectiveWidth}px`;
              el.style.height = `${r.height}px`;
              el.style.borderRadius = isResultsSlot ? "var(--radius-panel, 6px)" : "0px";
              el.style.border = isResultsSlot ? "1px solid var(--color-hairline)" : "none";
              lastKey = key;
              // v2.0.2: refresh the cached snapshot once the pane settles.
              window.setTimeout(() => {
                const png = useStageStore.getState().capture?.() ?? null;
                if (png !== null) {
                  useStageStore.getState().setLastSnapshot(png);
                }
              }, 350);
            }
          }
        }
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, []);

  // v2.1.2 (audit 519229b): the meaningful render inputs are read from
  // the route's options getter and tracked by VALUE, not by the getter's
  // function identity — unrelated route re-render ticks (pick latency,
  // hover, URL params) no longer rebuild + dispose the BVH geometry.
  const options = optionsGetter?.() ?? {};
  const colorRatios = options.colorRatios || null;
  const displacements = options.displacements || null;
  const deformScale = options.deformScale || null;
  const profiles = useMemo(
    () => (sectionDims.size > 0 ? beamProfileLookup(beams, sectionDims) : undefined),
    [beams, sectionDims],
  );
  // v2.4.0: family colours tint members outside the FEA thermal view.
  const familyColors = useMemo(() => {
    if (colorRatios !== null && colorRatios.size > 0) {
      return undefined;
    }
    const out = new Map<number, [number, number, number]>();
    for (const beam of beams) {
      out.set(beam.id, hexToRgb(familyColorOf(beam.section_id)));
    }
    return out;
  }, [beams, colorRatios]);
  const sharedGeometry = useMemo(() => {
    if (beams.length === 0) {
      return null;
    }
    // v2.2.0: the solver fault path clears `displacements` — build the
    // deformed mesh when a displacement field exists, but if it collapses
    // to an empty mesh (or throws), fall back to the UNDEFORMED geometry
    // so BeamMeshes never vanish and leave floating member labels in
    // mid-air while the diagnostic card is on screen.
    const build = (deformed: boolean) => {
      try {
        return buildBeamGeometry(nodes, beams, {
          colorRatios: deformed ? (colorRatios ?? undefined) : undefined,
          displacements: deformed ? (displacements ?? undefined) : undefined,
          deformScale: deformed ? (deformScale ?? undefined) : undefined,
          profiles,
          beamColors: deformed ? undefined : (familyColors ?? undefined),
        });
      } catch {
        return build(false);
      }
    };
    let geometry = build(displacements !== null);
    if ((geometry.getAttribute("position")?.count ?? 0) === 0) {
      geometry.dispose();
      geometry = build(false);
    }
    return geometry;
  }, [nodes, beams, colorRatios, displacements, deformScale, profiles, familyColors]);
  useEffect(() => {
    return () => {
      sharedGeometry?.dispose();
    };
  }, [sharedGeometry]);

  const selectedBeam = beams.find((b) => b.id === selectedBeamId) || null;
  const selectedNode = nodes.find((n) => n.id === selectedNodeId) || null;
  const selectedNodeSupport =
    selectedNode !== null
      ? (supports.find((sup) => sup.node_id === selectedNode.id) ?? null)
      : null;
  const ctxBeamId = ctxPick ? ctxPick.beamId : null;
  const ctxBeam = beams.find((b) => b.id === ctxBeamId) || null;
  const ctxNodeId = ctxPick ? ctxPick.nodeId : null;

  return (
    <>
      {/* M15 Part 2: surface pick layer — works without WebGL via DOM events. */}
      <SurfacePickLayer
        onPoint={(point) => {
          const ghost = useViewportStore.getState().surfaceDrawGhost;
          if (ghost !== null) {
            useViewportStore.getState().setSurfaceDrawGhost({
              ...ghost,
              points: [...ghost.points, point],
            });
          } else {
            useViewportStore.getState().setSurfaceDrawGhost({
              points: [point],
              cursor: [point[0], point[1], point[2]],
            });
          }
        }}
      />
      <ContextMenuRoot
        open={ctxOpen}
        // The in-canvas bridge is the ONLY opener (it stores the pick
        // first); this handler merely closes and clears the pick.
        onOpenChange={(open) => {
          if (!open) {
            setCtxOpen(false);
            setCtxPick(null);
          }
        }}
      >
        <ContextMenuTrigger
          render={
            <div
              ref={wrapRef}
              data-testid="persistent-stage"
              // z-[1] (was z-10): the canvas slots BETWEEN the results-route
              // Sashay pane stacking contexts (diagram pane z-0 < stage <
              // EC3 rail pane z-2) — a covering rail must paint above the
              // canvas and stay interactive, while the canvas still shows
              // above the diagram pane background.
              className="fixed z-[1] flex flex-col overflow-hidden"
              style={{ visibility: "hidden" }}
            />
          }
        >
          <ViewportCanvas
            // Kept `viewport-canvas` for the layout-craft regression suite.
            testId="viewport-canvas"
            pickLatency={pickMs}
            nodes={nodes}
            beams={beams}
            deleteMode={deleteBeamMode}
          >
            <CaptureBridge />
            <StagePickLayer
              geometry={sharedGeometry}
              onPick={(beamId, ms) => {
                setPickMs(ms);
                // v2.4.0: while the deletion mode is armed the member click
                // is owned by BeamMeshes (remove + toast) — skip selection.
                if (!deleteBeamMode) {
                  selectBeam(beamId);
                }
              }}
            />
            <StageContextMenuBridge
              geometry={sharedGeometry}
              nodes={nodes}
              onPick={(pick) => {
                setCtxPick(pick);
                // Only open over a member / node — empty space keeps the
                // default browser behaviour suppressed but shows no menu.
                if (pick.beamId !== null || pick.nodeId !== null) {
                  setCtxOpen(true);
                }
              }}
            />
            {contentGetter?.() ?? null}
            {layers.beams && sharedGeometry !== null ? (
              <BeamMeshes
                nodes={nodes}
                beams={beams}
                geometry={sharedGeometry}
                sectionDims={sectionDims}
                displacements={displacements ?? undefined}
                deformScale={deformScale ?? undefined}
                inactiveBeamIds={inactiveBeamIds}
                wireframe={options.wireframe === true}
                selectedBeamId={
                  options.selectedBeamId !== undefined ? options.selectedBeamId : null
                }
                hoveredBeamId={options.hoveredBeamId !== undefined ? options.hoveredBeamId : null}
                onPick={(id) => selectBeam(id)}
                deleteMode={deleteBeamMode}
                onDelete={(id) => {
                  const beam = beams.find((b) => b.id === id);
                  if (beam === undefined) {
                    return;
                  }
                  const before = structuredClone(useProjectStore.getState().project);
                  removeBeam(id);
                  if (selectedBeamId === id) {
                    selectBeam(null);
                  }
                  toast.info(t`Poutre B${id} supprimée`, {
                    action: {
                      label: t`Annuler`,
                      onClick: () => {
                        useProjectStore.getState().loadProject(before);
                      },
                    },
                    duration: 5_000,
                  });
                }}
              />
            ) : null}
            {/* M10.3: turnbuckles on the tension-only / compression-only members. */}
            {layers.beams ? <TurnbuckleMarkers nodes={nodes} beams={beams} /> : null}
            {layers.supports ? <SupportMarkers nodes={nodes} supports={supports} /> : null}
            {layers.loads ? <ForceVectors3D nodes={nodes} beams={beams} loads={loads} /> : null}
            {/* v2.1.0: true 3D signed force diagrams along the members
              (`?diagrams=1`, Step 4 only — 22fd9fa audit item). */}
            {diagramsOn && pathname === "/results" ? <ForceDiagram3DLayer /> : null}
            {layers.nodes ? (
              <>
                <NodeMarkers
                  positions={nodePositions(nodes)}
                  nodeIds={nodes.map((n) => n.id)}
                  // M9.4: the metrology table hover highlights the node in 3D.
                  highlightNodeId={
                    options.hoveredNodeId !== undefined ? options.hoveredNodeId : null
                  }
                  onPickNode={(id) => {
                    if (useViewportStore.getState().toolMode === "select") selectNode(id);
                  }}
                />
                <ModelTools nodes={nodes} />
                <DrawGhost />
                <SurfaceDrawGhost />
                {surfaces.length > 0 ? (
                  <SurfaceMeshes
                    surfaces={surfaces}
                    surfaceResult={surfaceResult}
                    contourQuantity={contourQuantity}
                    contourScale={1}
                    wireframe={surfaceWireframe}
                  />
                ) : null}
              </>
            ) : null}
            <ViewportLabels nodes={nodes} beams={beams} pathname={pathname} />
            <DimensionLines nodes={nodes} beams={beams} pathname={pathname} />
            {pathname === "/results" && cutting !== null ? (
              <CuttingPlane beamId={cutting.beamId} ratio={cutting.ratio} />
            ) : null}
          </ViewportCanvas>
          {/* M15 Part 2: surface contour legend — Von Mises top/bottom + uz switcher. */}
          {surfaces.length > 0 ? (
            <SurfaceContourLegend
              surfaces={surfaces}
              surfaceResult={surfaceResult}
              contourQuantity={contourQuantity}
              setContourQuantity={setContourQuantity}
            />
          ) : null}
          {/* M15 Part 2: DOM fallback surface mesh badge (visible without WebGL). */}
          {surfaces.length > 0 && (
            <div
              data-testid="surface-mesh-badge"
              className="fixed bottom-10 left-2 z-30 rounded-sm border border-accent-ring bg-panel/95 px-3 py-1 font-data text-[11px] text-ink-primary shadow-lg"
            >
              <span>quads</span>
              <span> · </span>
              <span>élancement —</span>
              <span> · </span>
              <span>min ∠ —°</span>
            </div>
          )}
          {/* v2.1.2: 24px bottom metrological status bar — Z-up convention,
            live magnetic grid step, current selection and the [F] hint. */}
          <div
            className="pointer-events-none absolute inset-x-0 bottom-0 z-30 flex h-6.5 items-center justify-between gap-2 border-t border-hairline bg-panel/90 px-3 font-data text-[10.5px] text-ink-secondary backdrop-blur"
            data-testid="stage-status-bar"
          >
            <span className="shrink-0 whitespace-nowrap text-ink-muted">
              {t`Repère Z-up`} · {t`Grille`} {Math.round(snapStep * 1000)} mm
            </span>
            <span
              className={`inline-flex min-w-0 items-center gap-1.5 truncate font-medium ${
                selectedBeam !== null || selectedNode !== null
                  ? "text-ink-primary"
                  : "text-ink-muted"
              }`}
            >
              {selectedBeam !== null ? (
                <>
                  {(() => {
                    const sec = selectedBeam.section_id.toUpperCase();
                    if (sec.startsWith("IPE"))
                      return <ProfileIpe size={14} className="shrink-0 text-accent" />;
                    if (sec.startsWith("HE"))
                      return <ProfileHea size={14} className="shrink-0 text-accent" />;
                    if (sec.startsWith("UP") || sec.startsWith("UPE"))
                      return <ProfileUpn size={14} className="shrink-0 text-accent" />;
                    if (sec.startsWith("CHS") || sec.startsWith("RO"))
                      return <ProfileChs size={14} className="shrink-0 text-accent" />;
                    if (sec.startsWith("RHS") || sec.startsWith("SHS"))
                      return <ProfileRhs size={14} className="shrink-0 text-accent" />;
                    if (sec.startsWith("L"))
                      return <ProfileAngle size={14} className="shrink-0 text-accent" />;
                    return <BeamSegment size={14} className="shrink-0 text-accent" />;
                  })()}
                  <span className="truncate">
                    {t`Sélection`} : P{selectedBeam.id} ({selectedBeam.section_id})
                  </span>
                </>
              ) : selectedNode !== null ? (
                <>
                  <NodePin size={14} className="shrink-0 text-accent" />
                  {selectedNodeSupport !== null && selectedNodeSupport.locked_dofs.some(Boolean) ? (
                    selectedNodeSupport.locked_dofs.slice(3, 6).some(Boolean) ? (
                      <SupportFixed size={14} className="shrink-0 text-accent" />
                    ) : selectedNodeSupport.locked_dofs.slice(0, 3).filter(Boolean).length >= 2 ? (
                      <SupportPinned size={14} className="shrink-0 text-accent" />
                    ) : (
                      <SupportRoller size={14} className="shrink-0 text-accent" />
                    )
                  ) : null}
                  <span className="truncate">
                    {t`Sélection`} : N{selectedNode.id} ({formatFr(selectedNode.x, 2)} ;{" "}
                    {formatFr(selectedNode.y, 2)} ; {formatFr(selectedNode.z, 2)} m)
                  </span>
                </>
              ) : (
                t`Sélection : aucune`
              )}
            </span>
            <span className="inline-flex items-center gap-1 text-ink-muted">
              <Kbd className="px-1 py-0 text-[9.5px]">F</Kbd>
              <span>{t`Cadrer`}</span>
            </span>
          </div>
        </ContextMenuTrigger>
        {/* v2.1.2: Base UI right-click context menu on 3D beams/nodes —
          portal-rendered above the WebGL stage. */}
        <ContextMenuContent data-testid="stage-context-menu">
          {ctxBeam !== null || ctxNodeId !== null ? (
            <>
              <ContextMenuItem
                disabled={ctxBeamId === null}
                onSelect={() => {
                  if (ctxBeamId === null) return;
                  selectBeam(ctxBeamId);
                  void navigate({ to: "/results" });
                  setCtxOpen(false);
                }}
              >
                {t`Inspecter sur Étape 4`}
              </ContextMenuItem>
              <ContextMenuItem
                disabled={ctxBeamId === null}
                onSelect={() => {
                  if (ctxBeamId === null) return;
                  const beam = beams.find((b) => b.id === ctxBeamId);
                  if (beam === undefined) return;
                  const isTruss =
                    beam.releases_start.slice(1).every(Boolean) &&
                    beam.releases_end.slice(1).every(Boolean);
                  const next = isTruss
                    ? [false, false, false, false, false, false]
                    : [false, true, true, true, true, true];
                  updateBeam(ctxBeamId, { releases_start: next, releases_end: next });
                  setCtxOpen(false);
                }}
              >
                {t`Articuler N1/N2`}
              </ContextMenuItem>
              <ContextMenuItem
                disabled={ctxBeamId === null}
                onSelect={() => {
                  if (ctxBeamId === null) return;
                  subdivideBeam(ctxBeamId, 4);
                  setCtxOpen(false);
                }}
              >
                {t`Subdiviser en 4 tronçons`}
              </ContextMenuItem>
              <ContextMenuSeparator />
              <ContextMenuItem
                disabled={ctxNodeId === null}
                onSelect={() => {
                  if (ctxNodeId === null) return;
                  setSupport(ctxNodeId, [true, true, true, true, true, true]);
                  setCtxOpen(false);
                }}
              >
                {t`Encastrer le nœud`}
              </ContextMenuItem>
              <ContextMenuItem
                disabled={ctxBeamId === null && ctxNodeId === null}
                onSelect={() => {
                  if (ctxBeamId !== null) {
                    removeBeam(ctxBeamId);
                  } else if (ctxNodeId !== null) {
                    removeNode(ctxNodeId);
                  }
                  setCtxOpen(false);
                }}
              >
                {t`Supprimer`}
              </ContextMenuItem>
            </>
          ) : null}
        </ContextMenuContent>
      </ContextMenuRoot>
    </>
  );
}

export { captureViewportPng };
