// @vitest-environment jsdom
import { describe, expect, it } from "vitest";

const modules = import.meta.glob("./**/*.stories.tsx", { eager: true });

describe("probeB eager glob", () => {
  it("imports all modules", () => {
    expect(Object.keys(modules).length).toBeGreaterThan(10);
    console.log("modules:", Object.keys(modules).length);
  });
});
