/** jsdom stubs for @react-three/drei helpers used by the viewport stories. */
import { createElement, type ReactElement } from "react";

function stub(name: string) {
  return function Stub(_props: Record<string, unknown>): ReactElement {
    return createElement("div", { "data-testid": `mocked-drei-${name}` });
  };
}

export const Grid = stub("Grid");
export const OrbitControls = stub("OrbitControls");
export default { Grid, OrbitControls };
