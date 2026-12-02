import { describe, expect, it } from "vitest";
import { BeamForcesBuffer, Dof6Buffer, StridedBuffer, Vec3Buffer } from "../strides";

describe("StridedBuffer", () => {
  it("decodes a whole-multiple buffer and exposes validated access", () => {
    const buf = StridedBuffer.decode([1, 2, 3, 4, 5, 6], 3, "nodes");
    expect(buf.count).toBe(2);
    expect(buf.get(0, 2)).toBe(3);
    expect(buf.get(1, 0)).toBe(4);
  });

  it("throws on a non-multiple buffer length", () => {
    expect(() => StridedBuffer.decode([1, 2, 3, 4], 3, "nodes")).toThrow(RangeError);
  });

  it("throws on out-of-range record/component reads", () => {
    const buf = StridedBuffer.decode([1, 2, 3], 3, "nodes");
    expect(() => buf.get(1, 0)).toThrow(RangeError);
    expect(() => buf.get(0, 3)).toThrow(RangeError);
  });

  it("returns a fresh record tuple", () => {
    const buf = StridedBuffer.decode([1, 2, 3, 4, 5, 6], 3, "nodes");
    expect(buf.record(1)).toEqual([4, 5, 6]);
  });
});

describe("Vec3Buffer", () => {
  it("decodes xyz triples", () => {
    const buf = Vec3Buffer.decode([0, 0, 0, 1, 2, 3], "coords");
    expect(buf.count).toBe(2);
    expect(buf.xyz(1)).toEqual([1, 2, 3]);
  });

  it("rejects a non-3 stride", () => {
    expect(() => new Vec3Buffer(StridedBuffer.decode([1, 2, 3, 4], 2, "x"))).toThrow(RangeError);
  });
});

describe("Dof6Buffer", () => {
  it("decodes 6-DOF tuples", () => {
    const buf = Dof6Buffer.decode([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12], "displ");
    expect(buf.count).toBe(2);
    expect(buf.dofs(0)).toEqual([1, 2, 3, 4, 5, 6]);
    expect(buf.dofs(1)).toEqual([7, 8, 9, 10, 11, 12]);
  });
});

describe("BeamForcesBuffer", () => {
  it("splits end-i and end-j forces", () => {
    const data = Array.from({ length: 12 }, (_, k) => k + 1);
    const buf = BeamForcesBuffer.decode(data, "forces");
    expect(buf.count).toBe(1);
    expect(buf.endI(0)).toEqual([1, 2, 3, 4, 5, 6]);
    expect(buf.endJ(0)).toEqual([7, 8, 9, 10, 11, 12]);
  });

  it("throws on out-of-range beam index instead of fabricating zero", () => {
    const buf = BeamForcesBuffer.decode(
      Array.from({ length: 12 }, () => 0),
      "forces",
    );
    expect(() => buf.endI(5)).toThrow(RangeError);
  });
});
