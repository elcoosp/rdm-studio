import type { ReactElement, ReactNode } from "react"

import { cn } from "../lib/cn"

/**
 * Standardized sticky-header tabular data table for read-only engineering
 * readouts (DESIGN.md §3 & §6): `font-mono text-[11px]`, tabular numbers on
 * the body, a sticky hairline header, and hover / selected row tokens.
 * Replaces the duplicated `<table className="w-full font-mono text-[11px]">`
 * recipe in `FoundationTablePanel`, `DynamicsLensModal`, `ScenarioCompareModal`,
 * `OptimizerModal`, `AdvancedPanels`, and `M14Panels`.
 */
export interface MetrologyColumn {
  header: ReactNode
  align?: "left" | "right"
  className?: string
}

export interface MetrologyTableProps {
  columns: readonly MetrologyColumn[]
  /** Positional rows of pre-formatted cells (numbers go through `formatFr`). */
  rows: readonly readonly ReactNode[][]
  /** Index of the selected row (renders the selected token). */
  selectedRowIndex?: number
  /** When provided, rows become clickable and gain the hover token. */
  onRowClick?: (index: number) => void
  caption?: ReactNode
  emptyMessage?: ReactNode
  className?: string
  testId?: string
  bodyTestId?: string
}

export function MetrologyTable({
  columns,
  rows,
  selectedRowIndex,
  onRowClick,
  caption,
  emptyMessage,
  className,
  testId,
  bodyTestId,
}: MetrologyTableProps): ReactElement {
  return (
    <div className={cn("overflow-auto", className)} data-testid={testId}>
      <table className="w-full font-mono text-[11px]">
        <thead className="sticky top-0 z-10 border-b border-hairline bg-panel text-left text-ink-muted">
          <tr>
            {columns.map((col, i) => (
              <th
                key={i}
                className={cn(
                  "py-1 pr-2 font-normal select-none",
                  col.align === "right" && "text-right",
                  col.className,
                )}
              >
                {col.header}
              </th>
            ))}
          </tr>
        </thead>
        <tbody
          data-testid={bodyTestId}
          className="font-data [font-variant-numeric:tabular-nums]"
        >
          {rows.map((row, r) => {
            const selected = selectedRowIndex === r
            return (
              <tr
                key={r}
                onClick={
                  onRowClick !== undefined ? () => onRowClick(r) : undefined
                }
                className={cn(
                  "border-t border-hairline transition-colors",
                  selected
                    ? "bg-accent-tint"
                    : onRowClick !== undefined
                      ? "hover:bg-canvas"
                      : undefined,
                )}
              >
                {row.map((cell, c) => (
                  <td
                    key={c}
                    className={cn(
                      "py-0.5 pr-2 align-middle",
                      columns[c]?.align === "right" && "text-right",
                    )}
                  >
                    {cell}
                  </td>
                ))}
              </tr>
            )
          })}
          {rows.length === 0 && emptyMessage !== undefined ? (
            <tr className="border-t border-hairline">
              <td colSpan={columns.length} className="py-2 text-ink-muted">
                {emptyMessage}
              </td>
            </tr>
          ) : null}
        </tbody>
        {caption !== undefined ? (
          <caption className="caption-bottom text-[10px] text-ink-muted">
            {caption}
          </caption>
        ) : null}
      </table>
    </div>
  )
}
