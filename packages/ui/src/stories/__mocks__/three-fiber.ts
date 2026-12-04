/**
 * jsdom stubs for the 3D viewport stories (no WebGL in the smoke-test
 * environment): the story code and args execute, the canvas renders as a
 * placeholder div.
 */
import { createElement, type ReactElement } from "react";

export function Canvas(_props: Record<string, unknown>): ReactElement {
  return createElement("div", { "data-testid": "mocked-webgl-canvas" });
}
export function useFrame(_cb: unknown): void {}
export function useThree(): Record<string, unknown> {
  return { invalidate: () => undefined, camera: {}, gl: {} };
}
export function extend(_defs: unknown): void {}
export default { Canvas, useFrame, useThree, extend };
