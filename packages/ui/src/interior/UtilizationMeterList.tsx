import type { ReactElement } from "react"

import { UtilizationProgress } from "../primitives/Progress"
import { formatFr } from "../lib/format"
import { cn } from "../lib/cn"

/**
 * Standardized Eurocode utilization bar list (DESIGN.md §6): a `<dl>` of
 * `{ clause, label, ratio }` meters, each with a 4px tiered track (emerald
 * ≤ 0,80, amber ≤ 1,00, crimson above — via `UtilizationProgress`) and a
 * right-aligned tabular `%`. Replaces the duplicated inline meter markup in
 * `ConnectionStudioModal` and `FootingStudioModal`.
 */
export interface UtilizationMeter {
  /** Eurocode clause id (e.g. `EN 1993-1-1:6.3.2`). */
  clause?: string
  /** Check label (e.g. `Flambement y`). */
  label: string
  /** Utilization ratio η (capped visually at 100 % by the track). */
  ratio: number
}

export interface UtilizationMeterListProps {
  meters: readonly UtilizationMeter[]
  className?: string
  /** Decimal digits for the right-aligned `%` (default `1`). */
  digits?: number
}

export function UtilizationMeterList({
  meters,
  className,
  digits = 1,
}: UtilizationMeterListProps): ReactElement {
  return (
    <dl className={cn("grid gap-x-4 gap-y-1", className)}>
      {meters.map((meter) => {
        // The displayed % is the true ratio (not capped) so overstress reads
        // as `125,0 %`; only the track fill is visually clamped to 100 %.
        const pct = meter.ratio * 100
        const tone =
          meter.ratio > 1
            ? "text-fail-text"
            : meter.ratio > 0.8
              ? "text-warn-text"
              : "text-pass-text"
        return (
          <div
            key={`${meter.clause ?? ""}-${meter.label}`}
            className="flex items-center gap-2"
          >
            <dt className="flex min-w-0 flex-1 flex-col">
              <span className="truncate text-[11px] text-ink-secondary">
                {meter.label}
              </span>
              {meter.clause !== undefined && meter.clause !== "" ? (
                <span className="font-data text-[10px] text-ink-muted">
                  {meter.clause}
                </span>
              ) : null}
            </dt>
            <UtilizationProgress
              value={meter.ratio}
              aria-label={`${meter.label}${
                meter.clause ? ` (${meter.clause})` : ""
              }`}
              className="h-1.5 w-24"
            />
            <dd
              className={cn(
                "font-data w-16 shrink-0 text-right text-[11px] [font-variant-numeric:tabular-nums]",
                tone,
              )}
            >
              {formatFr(pct, digits)} %
            </dd>
          </div>
        )
      })}
    </dl>
  )
}
