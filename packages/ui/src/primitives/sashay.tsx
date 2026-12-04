import { Pane, Sashay } from "@vcarl/sashay/react";
import "@vcarl/sashay/style.css";

import type { PaneProps, SashayProps, SashayHandle } from "@vcarl/sashay/react";

import { cn } from "../lib/cn";

/**
 * Swiss Metrology sliding-pane layout (multi-pane studio surfaces).
 *
 * `@vcarl/sashay` provides the strictly-smarter layout engine for surfaces
 * that outgrow the locked `DesktopSplit` contract: divider edges snap to
 * simple fractions (denominator ≤ 6, `opensTo`), resize with `←`/`→` on a
 * focused `role="separator"` edge carrying `aria-valuenow` (WCAG 2.1 AA),
 * encode the whole arrangement into a short layout code that fits a URL
 * (`?layout=`), and collapse to accessible edge tabs below `compactBelow`
 * (390×844 phones). Adopt ONLY where those capabilities earn their keep —
 * simple modals and 1-column forms stay on standard layout.
 *
 * Styling comes from `@rdm-studio/ui/sashay.css` (`.metrology-sashay`),
 * which maps every `--sashay-*` hook onto the Swiss Metrology Daylight
 * tokens (`#F8FAFC` canvas, `#FFFFFF` panes, `1px #E2E8F0` hairlines,
 * `#1D4ED8` Deep Cobalt accent, zero drop shadows).
 */

export type MetrologySashayProps = SashayProps;
export type MetrologyPaneProps = PaneProps;
export type { SashayHandle, SashayProps, PaneProps };

/**
 * Fraction-snapping pane frame. The `layout` prop accepts a saved code
 * (say from the route's `?layout=` search param) — invalid input falls
 * back to `defaultLayout` — and `onLayoutChange` hands the code back on
 * release / click / keypress / pane-list change (never during drag).
 */
export function MetrologySashay({ className, ...props }: SashayProps) {
  return <Sashay className={cn("metrology-sashay", className)} {...props} />;
}

/**
 * One pane of a `MetrologySashay` frame. `title` names the edge, the
 * compact tab and the accessible names; `focus` is the fraction the pane
 * opens to; `opensTo` snaps the divider on reveal; `bar` adds an
 * expandable bottom strip (filters / settings / table of contents).
 */
export function MetrologyPane(props: PaneProps) {
  return <Pane {...props} />;
}
