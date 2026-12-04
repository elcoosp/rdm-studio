// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import { composeStories } from "@storybook/react-vite";

vi.mock("@react-three/drei", async () => {
  const { createElement } = await import("react");
  return new Proxy({}, { get: (_t, name) => name === "__esModule" ? true : (p: Record<string, unknown>) => createElement("div", { "data-testid": `mocked-drei-${String(name)}` }) });
});
vi.mock("@number-flow/react", async () => {
  const { createElement } = await import("react");
  return { default: (p: Record<string, unknown>) => createElement("span", { "data-value": String(p.value ?? "") }) };
});

const modules = import.meta.glob("./**/*.stories.tsx", { eager: true }) as Record<string, Record<string, unknown>>;
const composed: Array<[string, Record<string, unknown>]> = Object.entries(modules).map(([path, mod]) => [path, composeStories(mod as never)]);

describe("probeE drei+flow mocks", () => {
  it("composed all", () => {
    console.log("composed:", composed.length);
    expect(composed.length).toBeGreaterThan(10);
  });
});
