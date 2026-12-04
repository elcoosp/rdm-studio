// apps/web/src/state/replayPatch.ts — M24 Studio Replay store restoration
// (docs/plans/rdmrec.md, subsystem 6, tab 2).
//
// Applies the serde-tagged `rdm_api::patch::Patch` JSON (exactly the shape
// recorded in `ModelPatch` frames — `{"kind":"move_node",...}`) onto the
// Zustand project store, mirroring the store's own mutation actions. The
// applier is defensive: every payload is structurally narrowed before it
// touches the store; unknown patch kinds are skipped (the timeline keeps
// stepping) because a recorded patch list only ever contains patches the
// ENGINE accepted.
import {
  useProjectStore,
  type BeamData,
  type LoadData,
  type NodeData,
  type SurfaceData,
  type SupportData,
} from "./projectStore";

function isFiniteNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

function isFiniteTriplet(value: unknown): value is [number, number, number] {
  return (
    Array.isArray(value) &&
    value.length >= 3 &&
    isFiniteNumber(value[0]) &&
    isFiniteNumber(value[1]) &&
    isFiniteNumber(value[2])
  );
}

function asNode(raw: unknown): NodeData | null {
  if (typeof raw !== "object" || raw === null) return null;
  if (!("id" in raw) || !("x" in raw) || !("y" in raw) || !("z" in raw)) return null;
  if (
    !isFiniteNumber(raw.id) ||
    !isFiniteNumber(raw.x) ||
    !isFiniteNumber(raw.y) ||
    !isFiniteNumber(raw.z)
  ) {
    return null;
  }
  return { id: raw.id, x: raw.x, y: raw.y, z: raw.z };
}

function asBeam(raw: unknown): BeamData | null {
  if (typeof raw !== "object" || raw === null) return null;
  if (!("id" in raw) || !("n1" in raw) || !("n2" in raw)) return null;
  if (!isFiniteNumber(raw.id) || !isFiniteNumber(raw.n1) || !isFiniteNumber(raw.n2)) return null;
  if (!("section_id" in raw) || typeof raw.section_id !== "string") return null;
  if (!("material_id" in raw) || typeof raw.material_id !== "string") return null;
  // The recorded beam JSON is the canonical .rdm shape the store mirrors —
  // the identity round-trip types it without a boundary cast.
  const beam: BeamData = JSON.parse(JSON.stringify(raw));
  return beam;
}

function asSupport(raw: unknown): SupportData | null {
  if (typeof raw !== "object" || raw === null) return null;
  if (!("node_id" in raw) || !isFiniteNumber(raw.node_id)) return null;
  if (
    !("locked_dofs" in raw) ||
    !Array.isArray(raw.locked_dofs) ||
    !("spring_stiffness" in raw) ||
    !Array.isArray(raw.spring_stiffness)
  ) {
    return null;
  }
  return {
    node_id: raw.node_id,
    locked_dofs: raw.locked_dofs.map((v) => v === true),
    spring_stiffness: raw.spring_stiffness.map((v) => (isFiniteNumber(v) ? v : 0)),
  };
}

function asLoad(raw: unknown): LoadData | null {
  if (typeof raw !== "object" || raw === null) return null;
  if (!("kind" in raw) || typeof raw.kind !== "string") return null;
  if (!("case" in raw) || typeof raw.case !== "string") return null;
  const load: LoadData = JSON.parse(JSON.stringify(raw));
  return load;
}

function asSurface(raw: unknown): SurfaceData | null {
  if (typeof raw !== "object" || raw === null) return null;
  if (!("id" in raw) || !isFiniteNumber(raw.id)) return null;
  if (!("polygon" in raw) || !Array.isArray(raw.polygon)) return null;
  if (!("material_id" in raw) || typeof raw.material_id !== "string") return null;
  const surface: SurfaceData = JSON.parse(JSON.stringify(raw));
  return surface;
}

/**
 * Applies one recorded patch to the live store (Studio Replay step). The
 * mutations mirror the store's own actions; `emitStorePatch` is NOT called
 * (replay inspection must not re-enter the engine mirror).
 */
export function applyPatchToStore(patch: Record<string, unknown>): boolean {
  const kind = typeof patch.kind === "string" ? patch.kind : "";
  switch (kind) {
    case "add_node": {
      const node = asNode(patch.node);
      if (node === null) return false;
      useProjectStore.setState((st) => ({
        project: {
          ...st.project,
          structure: { ...st.project.structure, nodes: [...st.project.structure.nodes, node] },
        },
      }));
      return true;
    }
    case "move_node": {
      const nodeId = patch.node_id;
      const position = patch.position;
      if (!isFiniteNumber(nodeId) || !isFiniteTriplet(position)) return false;
      const [x, y, z] = position;
      useProjectStore.setState((st) => ({
        project: {
          ...st.project,
          structure: {
            ...st.project.structure,
            nodes: st.project.structure.nodes.map((n) =>
              n.id === nodeId ? { ...n, x, y, z } : n,
            ),
          },
        },
      }));
      return true;
    }
    case "delete_node": {
      const nodeId = patch.node_id;
      if (!isFiniteNumber(nodeId)) return false;
      useProjectStore.setState((st) => ({
        project: {
          ...st.project,
          structure: {
            ...st.project.structure,
            nodes: st.project.structure.nodes.filter((n) => n.id !== nodeId),
          },
        },
      }));
      return true;
    }
    case "add_member": {
      const beam = asBeam(patch.beam);
      if (beam === null) return false;
      useProjectStore.setState((st) => ({
        project: {
          ...st.project,
          structure: { ...st.project.structure, beams: [...st.project.structure.beams, beam] },
        },
      }));
      return true;
    }
    case "delete_member": {
      const beamId = patch.beam_id;
      if (!isFiniteNumber(beamId)) return false;
      useProjectStore.setState((st) => ({
        project: {
          ...st.project,
          structure: {
            ...st.project.structure,
            beams: st.project.structure.beams.filter((b) => b.id !== beamId),
          },
        },
      }));
      return true;
    }
    case "set_member_section": {
      const beamId = patch.beam_id;
      const sectionId = patch.section_id;
      if (!isFiniteNumber(beamId) || typeof sectionId !== "string") return false;
      useProjectStore.setState((st) => ({
        project: {
          ...st.project,
          structure: {
            ...st.project.structure,
            beams: st.project.structure.beams.map((b) =>
              b.id === beamId ? { ...b, section_id: sectionId } : b,
            ),
          },
        },
      }));
      return true;
    }
    case "set_member_material": {
      const beamId = patch.beam_id;
      const materialId = patch.material_id;
      if (!isFiniteNumber(beamId) || typeof materialId !== "string") return false;
      useProjectStore.setState((st) => ({
        project: {
          ...st.project,
          structure: {
            ...st.project.structure,
            beams: st.project.structure.beams.map((b) =>
              b.id === beamId ? { ...b, material_id: materialId } : b,
            ),
          },
        },
      }));
      return true;
    }
    case "set_member_releases": {
      const beamId = patch.beam_id;
      const start = patch.releases_start;
      const end = patch.releases_end;
      if (!isFiniteNumber(beamId) || !Array.isArray(start) || !Array.isArray(end)) return false;
      useProjectStore.setState((st) => ({
        project: {
          ...st.project,
          structure: {
            ...st.project.structure,
            beams: st.project.structure.beams.map((b) =>
              b.id === beamId
                ? {
                    ...b,
                    releases_start: start.map((v) => v === true),
                    releases_end: end.map((v) => v === true),
                  }
                : b,
            ),
          },
        },
      }));
      return true;
    }
    case "add_load": {
      const load = asLoad(patch.load);
      if (load === null) return false;
      useProjectStore.setState((st) => ({
        project: {
          ...st.project,
          structure: {
            ...st.project.structure,
            loads: [...st.project.structure.loads, load],
          },
        },
      }));
      return true;
    }
    case "replace_load": {
      const loadId = patch.load_id;
      const load = asLoad(patch.load);
      if (!isFiniteNumber(loadId) || load === null) return false;
      useProjectStore.setState((st) => ({
        project: {
          ...st.project,
          structure: {
            ...st.project.structure,
            loads: st.project.structure.loads.map((existing, index) =>
              index === loadId ? load : existing,
            ),
          },
        },
      }));
      return true;
    }
    case "delete_load": {
      const loadId = patch.load_id;
      if (!isFiniteNumber(loadId)) return false;
      useProjectStore.setState((st) => ({
        project: {
          ...st.project,
          structure: {
            ...st.project.structure,
            loads: st.project.structure.loads.filter((_, index) => index !== loadId),
          },
        },
      }));
      return true;
    }
    case "add_support": {
      const support = asSupport(patch.support);
      if (support === null) return false;
      useProjectStore.setState((st) => ({
        project: {
          ...st.project,
          structure: {
            ...st.project.structure,
            supports: [
              ...st.project.structure.supports.filter((s) => s.node_id !== support.node_id),
              support,
            ],
          },
        },
      }));
      return true;
    }
    case "delete_support": {
      const nodeId = patch.node_id;
      if (!isFiniteNumber(nodeId)) return false;
      useProjectStore.setState((st) => ({
        project: {
          ...st.project,
          structure: {
            ...st.project.structure,
            supports: st.project.structure.supports.filter((s) => s.node_id !== nodeId),
          },
        },
      }));
      return true;
    }
    case "add_surface": {
      const surface = asSurface(patch.surface);
      if (surface === null) return false;
      useProjectStore.setState((st) => {
        const existing = st.project.structure.surfaces;
        const surfaces = existing !== undefined ? [...existing, surface] : [surface];
        return {
          project: {
            ...st.project,
            structure: { ...st.project.structure, surfaces },
          },
        };
      });
      return true;
    }
    case "delete_surface": {
      const surfaceId = patch.surface_id;
      if (!isFiniteNumber(surfaceId)) return false;
      useProjectStore.setState((st) => {
        const existing = st.project.structure.surfaces;
        const surfaces = existing !== undefined ? existing.filter((s) => s.id !== surfaceId) : [];
        return {
          project: {
            ...st.project,
            structure: { ...st.project.structure, surfaces },
          },
        };
      });
      return true;
    }
    default:
      // Hinge / settings patches have no dedicated store surface yet — the
      // replay timeline keeps stepping (the engine state stays consistent).
      return false;
  }
}
