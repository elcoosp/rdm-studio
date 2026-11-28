import { describe, expect, it } from "vitest";
import { encodeProject, parseProject, readSharedPayload } from "./urlShare";
import { demoProject } from "@/state/projectStore";

describe("url share (.rdm via lz-string)", () => {
  it("round-trips the demo project", () => {
    const payload = encodeProject(demoProject());
    const parsed = parseProject(payload);
    expect(parsed.ok).toBe(true);
    if (parsed.ok) {
      expect(parsed.project.name).toBe("Poutre démo");
      expect(parsed.project.structure.nodes).toHaveLength(3);
    }
  });
  it("rejects corrupted payloads with a clean error", () => {
    const parsed = parseProject("not-a-valid-payload!!!");
    expect(parsed.ok).toBe(false);
  });

  // M14.0: the Zero-Bytes-Cloud contract — the shared payload lives in
  // the URL hash fragment, with a legacy `?p=` fallback.
  it("reads the payload from the #p= hash fragment first", () => {
    const payload = encodeProject(demoProject());
    expect(readSharedPayload(`#p=${payload}`, "")).toBe(payload);
    expect(readSharedPayload(`#view=iso&p=${payload}`, "?x=1")).toBe(payload);
  });
  it("falls back to the legacy ?p= query parameter", () => {
    const payload = encodeProject(demoProject());
    expect(readSharedPayload("", `?p=${payload}`)).toBe(payload);
    expect(readSharedPayload("#view=iso", `?p=${payload}&view=iso`)).toBe(payload);
  });
  it("returns null when neither location carries a payload", () => {
    expect(readSharedPayload("", "")).toBeNull();
    expect(readSharedPayload("#view=iso", "?view=iso")).toBeNull();
  });
  it("hash payload wins over the legacy query payload", () => {
    const fresh = encodeProject(demoProject());
    expect(readSharedPayload(`#p=${fresh}`, "?p=legacy")).toBe(fresh);
  });
  it("parse rejects a hash-extracted corrupted payload", () => {
    const extracted = readSharedPayload("#p=not-a-valid-payload!!!", "");
    expect(extracted).not.toBeNull();
    const parsed = parseProject(extracted as string);
    expect(parsed.ok).toBe(false);
  });
});
