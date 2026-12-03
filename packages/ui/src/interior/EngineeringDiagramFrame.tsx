import {
  createContext,
  useContext,
  useId,
  type ReactElement,
  type ReactNode,
} from "react";

import { cn } from "../lib/cn";

/**
 * Engineering diagram frame (DESIGN.md §5): a `<figure>` + `<svg>` +
 * `<figcaption>` wrapper that injects the shared dimension-arrow marker
 * `<defs>` and the canvas / hairline tokens once, so every cross-section,
 * connection, footing, and report diagram composes a single chrome. The
 * active marker id is shared via context so nested `<SvgDimensionLine />`
 * instances resolve it without a prop drill.
 */
const DiagramMarkerContext = createContext<string | undefined>(undefined);

export interface EngineeringDiagramFrameProps {
  /** Optional `<figcaption>` content (label + units + clause). */
  caption?: ReactNode;
  viewBox: string;
  /** SVG inner content (geometry + `<SvgDimensionLine />` instances). */
  children?: ReactNode;
  /** Extra `<defs>` (extra markers / gradients) merged after the shared marker. */
  defs?: ReactNode;
  /** When set, the `<svg>` becomes `role="img"` with this accessible name. */
  ariaLabel?: string;
  testId?: string;
  className?: string;
  svgClassName?: string;
}

export function EngineeringDiagramFrame({
  caption,
  viewBox,
  children,
  defs,
  ariaLabel,
  testId,
  className,
  svgClassName,
}: EngineeringDiagramFrameProps): ReactElement {
  const uid = useId();
  const markerId = `rdm-dim-${uid.replace(/[:]/g, "")}`;
  return (
    <figure
      data-testid={testId}
      className={cn("flex flex-col rounded-lg border border-hairline bg-canvas p-2", className)}
    >
      <svg
        viewBox={viewBox}
        role={ariaLabel !== undefined ? "img" : undefined}
        aria-label={ariaLabel}
        className={cn("w-full", svgClassName)}
      >
        <defs>
          <marker
            id={markerId}
            viewBox="0 0 10 10"
            refX="5"
            refY="5"
            markerWidth="6"
            markerHeight="6"
            orient="auto-start-reverse"
          >
            <circle cx="5" cy="5" r="2.5" fill="var(--color-svg-ink-muted)" />
          </marker>
          {defs}
        </defs>
        <DiagramMarkerContext.Provider value={markerId}>
          {children}
        </DiagramMarkerContext.Provider>
      </svg>
      {caption !== undefined ? (
        <figcaption className="font-data mt-1 flex flex-wrap items-center justify-between gap-2 text-[12px] font-medium text-ink-primary">
          {caption}
        </figcaption>
      ) : null}
    </figure>
  );
}

export interface SvgDimensionLineProps {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  /** Dimension label rendered at the line midpoint (offset by `labelDx/Dy`). */
  label?: ReactNode;
  labelDx?: number;
  labelDy?: number;
  /** Override the frame's shared marker id (defaults to the frame context). */
  markerId?: string;
  stroke?: string;
  className?: string;
}

export function SvgDimensionLine({
  x1,
  y1,
  x2,
  y2,
  label,
  labelDx = 0,
  labelDy = 0,
  markerId,
  stroke = "var(--color-svg-ink-muted)",
  className,
}: SvgDimensionLineProps): ReactElement {
  const contextMarker = useContext(DiagramMarkerContext);
  const resolved = markerId ?? contextMarker;
  const markerRef = resolved !== undefined ? `url(#${resolved})` : undefined;
  const midX = (x1 + x2) / 2 + labelDx;
  const midY = (y1 + y2) / 2 + labelDy;
  return (
    <g className={className}>
      <line
        x1={x1}
        y1={y1}
        x2={x2}
        y2={y2}
        stroke={stroke}
        strokeWidth="0.75"
        markerStart={markerRef}
        markerEnd={markerRef}
      />
      {label !== undefined ? (
        <text
          x={midX}
          y={midY}
          className="font-data"
          fontSize="10"
          fill="var(--color-svg-ink)"
          textAnchor="middle"
        >
          {label}
        </text>
      ) : null}
    </g>
  );
}
