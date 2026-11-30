/**
 * Minimal structural aliases for the patch-bridge tests — the store's
 * canonical `.rdm` shapes (snake_case, SI) without importing the store
 * (which pulls in zustand + idb side effects).
 */

/** Store beam record (the subset the patch vocabulary consumes). */
export interface BeamData {
  id: number;
  n1: number;
  n2: number;
  section_id: string;
  material_id: string;
  roll_angle_rad: number;
  releases_start: boolean[];
  releases_end: boolean[];
  k_buckling_y: number;
  k_buckling_z: number;
}

/** Store support record. */
export interface SupportDataLike {
  node_id: number;
  locked_dofs: boolean[];
  spring_stiffness: number[];
}

/** Store load record. */
export interface LoadDataLike {
  case: string;
  kind: string;
  node_id: number;
  forces: { fx: number; fy: number; fz: number; mx: number; my: number; mz: number };
}
