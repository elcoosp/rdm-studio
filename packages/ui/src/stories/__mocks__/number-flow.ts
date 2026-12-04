/** jsdom stub for @number-flow/react (Shadow-DOM custom element). */
import { createElement, type ReactElement } from "react";

export default function NumberFlow(_props: Record<string, unknown>): ReactElement {
  return createElement("span", { "data-value": String(_props.value ?? "") });
}
