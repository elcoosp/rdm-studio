import type { ReactElement, ReactNode } from "react"

import { cn } from "../lib/cn"

/**
 * Standardized metrology key-value `<dl>` readout (DESIGN.md §3 & §6):
 * `font-data` + `[font-variant-numeric:tabular-nums]`, `11px` muted `dt`
 * labels + right-aligned primary `dd` values. Replaces the duplicated spec
 * lists in `CompositeSectionStudio`, `ConnectionStudioModal`,
 * `FootingStudioModal`, `ClimaticLoadsModal`, and `DynamicsLensModal`.
 */
export interface MetrologySpecItem {
  label: string
  value: ReactNode
  unit?: string
}

export interface MetrologySpecListProps {
  items: readonly MetrologySpecItem[]
  columns?: 2 | 3
  className?: string
}

export function MetrologySpecList({
  items,
  columns = 2,
  className,
}: MetrologySpecListProps): ReactElement {
  return (
    <dl
      className={cn(
        "font-data grid gap-x-3 gap-y-0.5 text-[11px] [font-variant-numeric:tabular-nums] text-ink-secondary",
        columns === 2 ? "grid-cols-2" : "grid-cols-3",
        className,
      )}
    >
      {items.map((item) => (
        <div
          key={item.label}
          className="flex items-baseline justify-between gap-2"
        >
          <dt className="text-ink-muted">{item.label}</dt>
          <dd className="text-right text-ink-primary">
            {item.value}
            {item.unit !== undefined && item.unit !== "" ? (
              <span className="ml-0.5 text-ink-muted"> {item.unit}</span>
            ) : null}
          </dd>
        </div>
      ))}
    </dl>
  )
}

/**
 * Standardized summary stat tiles (DESIGN.md §6): `font-data` +
 * `[font-variant-numeric:tabular-nums]`, `10px` muted labels + `11px`
 * primary values inside `rounded-panel` hairline tiles. Replaces the
 * duplicated `grid-cols-N gap-2` stat grids in `ConnectionStudioModal`,
 * `FootingStudioModal`, and `DynamicsLensModal`.
 */
export interface MetrologyStat {
  label: string
  value: ReactNode
  unit?: string
}

export interface MetrologyStatGridProps {
  stats: readonly MetrologyStat[]
  columns?: 2 | 3 | 4
  className?: string
}

export function MetrologyStatGrid({
  stats,
  columns = 3,
  className,
}: MetrologyStatGridProps): ReactElement {
  return (
    <div
      className={cn(
        "font-data grid gap-2 text-[11px] [font-variant-numeric:tabular-nums]",
        columns === 2
          ? "grid-cols-2"
          : columns === 3
            ? "grid-cols-3"
            : "grid-cols-4",
        className,
      )}
    >
      {stats.map((stat) => (
        <div
          key={stat.label}
          className="rounded-panel border border-hairline bg-panel px-2 py-1.5"
        >
          <p className="text-[10px] text-ink-muted">{stat.label}</p>
          <p className="text-right text-[11px] text-ink-primary">
            {stat.value}
            {stat.unit !== undefined && stat.unit !== "" ? (
              <span className="ml-0.5 text-ink-muted"> {stat.unit}</span>
            ) : null}
          </p>
        </div>
      ))}
    </div>
  )
}
