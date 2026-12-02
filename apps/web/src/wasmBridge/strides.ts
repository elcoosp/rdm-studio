/**
 * `strides.ts` — validated structure-of-arrays (SoA) buffer accessors.
 *
 * M22-audit R2 / S0-4: the WASM engine returns flat `Float64Array` /
 * `number[]` contract buffers (node coordinates `[x0,y0,z0, x1,y1,z1, ...]`,
 * beam end forces `[n,vy,vz,mx,my,mz] × 2 per beam`, displacements
 * `[ux,uy,uz,rx,ry,rz] per node`). The codebase appeases
 * `noUncheckedIndexedAccess` with `?? 0` fallbacks that fabricate the
 * origin / zero force when the buffer is short — in a Eurocode checker that
 * makes an unverified structure verify.
 *
 * This module validates the length **once** at decode and exposes typed
 * tuple accessors that return a value or an explicit `RangeError`, so a short
 * buffer surfaces at the boundary instead of silently producing zeros.
 */

/**
 * A flat buffer whose stride (entries per record) and record count have been
 * validated once at construction. Indexing is total over the validated range.
 */
export class StridedBuffer {
  private readonly data: ArrayLike<number>;
  /** Entries per record (e.g. 3 for xyz, 6 for 6-DOF). */
  readonly stride: number;
  /** Number of validated records. */
  readonly count: number;

  private constructor(data: ArrayLike<number>, stride: number, count: number) {
    this.data = data;
    this.stride = stride;
    this.count = count;
  }

  /**
   * Validates and wraps a flat buffer of `stride` entries per record.
   * Throws when the buffer length is not a whole multiple of the stride.
   */
  static decode(data: ArrayLike<number>, stride: number, label: string): StridedBuffer {
    if (!Number.isInteger(stride) || stride < 1) {
      throw new RangeError(`strides: invalid stride ${stride} for "${label}"`);
    }
    if (data.length % stride !== 0) {
      throw new RangeError(
        `strides: "${label}" buffer length ${data.length} is not a multiple of stride ${stride}`,
      );
    }
    return new StridedBuffer(data, stride, data.length / stride);
  }

  /** Reads the `component`-th entry (0-based) of record `index`. */
  get(index: number, component: number): number {
    if (index < 0 || index >= this.count) {
      throw new RangeError(`strides: record index ${index} out of range (count=${this.count})`);
    }
    if (component < 0 || component >= this.stride) {
      throw new RangeError(`strides: component ${component} out of range (stride=${this.stride})`);
    }
    const value = this.data[index * this.stride + component];
    // The count/stride validation above guarantees the index is in range;
    // the guard converts the `noUncheckedIndexedAccess` `number | undefined`
    // into a runtime fault if a malformed `ArrayLike` ever under-reports.
    if (value === undefined) {
      throw new RangeError(`strides: validated index returned undefined (data length mismatch)`);
    }
    return value;
  }

  /** Reads the full record `index` as a fresh tuple array. */
  record(index: number): number[] {
    if (index < 0 || index >= this.count) {
      throw new RangeError(`strides: record index ${index} out of range (count=${this.count})`);
    }
    const out: number[] = new Array(this.stride);
    const base = index * this.stride;
    for (let k = 0; k < this.stride; k += 1) {
      out[k] = this.get(index, k);
      // `get` validates `index`/`k`; `base` kept for readability below.
      void base;
    }
    return out;
  }
}

/** A 3-stride buffer (xyz node coordinates or a 3-vector field). */
export class Vec3Buffer {
  private readonly buf: StridedBuffer;
  constructor(buf: StridedBuffer) {
    if (buf.stride !== 3) {
      throw new RangeError(`Vec3Buffer: expected stride 3, got ${buf.stride}`);
    }
    this.buf = buf;
  }
  static decode(data: ArrayLike<number>, label: string): Vec3Buffer {
    return new Vec3Buffer(StridedBuffer.decode(data, 3, label));
  }
  get count(): number {
    return this.buf.count;
  }
  xyz(index: number): readonly [number, number, number] {
    return [this.buf.get(index, 0), this.buf.get(index, 1), this.buf.get(index, 2)];
  }
}

/** A 6-stride buffer (6-DOF displacements / reactions per node). */
export class Dof6Buffer {
  private readonly buf: StridedBuffer;
  constructor(buf: StridedBuffer) {
    if (buf.stride !== 6) {
      throw new RangeError(`Dof6Buffer: expected stride 6, got ${buf.stride}`);
    }
    this.buf = buf;
  }
  static decode(data: ArrayLike<number>, label: string): Dof6Buffer {
    return new Dof6Buffer(StridedBuffer.decode(data, 6, label));
  }
  get count(): number {
    return this.buf.count;
  }
  /** [ux, uy, uz, rx, ry, rz] for node `index`. */
  dofs(index: number): readonly [number, number, number, number, number, number] {
    return [
      this.buf.get(index, 0),
      this.buf.get(index, 1),
      this.buf.get(index, 2),
      this.buf.get(index, 3),
      this.buf.get(index, 4),
      this.buf.get(index, 5),
    ];
  }
}

/** A 12-stride buffer (beam end forces: [n,vy,vz,mx,my,mz] at end i then end j). */
export class BeamForcesBuffer {
  private readonly buf: StridedBuffer;
  constructor(buf: StridedBuffer) {
    if (buf.stride !== 12) {
      throw new RangeError(`BeamForcesBuffer: expected stride 12, got ${buf.stride}`);
    }
    this.buf = buf;
  }
  static decode(data: ArrayLike<number>, label: string): BeamForcesBuffer {
    return new BeamForcesBuffer(StridedBuffer.decode(data, 12, label));
  }
  get count(): number {
    return this.buf.count;
  }
  /** End-i forces [n,vy,vz,mx,my,mz] for beam `index`. */
  endI(index: number): readonly [number, number, number, number, number, number] {
    return [
      this.buf.get(index, 0),
      this.buf.get(index, 1),
      this.buf.get(index, 2),
      this.buf.get(index, 3),
      this.buf.get(index, 4),
      this.buf.get(index, 5),
    ];
  }
  /** End-j forces [n,vy,vz,mx,my,mz] for beam `index`. */
  endJ(index: number): readonly [number, number, number, number, number, number] {
    return [
      this.buf.get(index, 6),
      this.buf.get(index, 7),
      this.buf.get(index, 8),
      this.buf.get(index, 9),
      this.buf.get(index, 10),
      this.buf.get(index, 11),
    ];
  }
}
