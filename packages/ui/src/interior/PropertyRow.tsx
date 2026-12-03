import type { ReactNode } from "react"
import { cn } from "../lib/cn"
import { formatTsv } from "../lib/format"
import { CopyButton, type CopyButtonProps } from "./CopyButton"

/**
 * Horizontal Property Row (DESIGN.md §6):
 * Left label (Inter 12px, #475569), right value/control (JetBrains Mono 12px,
 * #0F172A) + optional unit suffix (#94A3B8), separated by 1px solid #F1F5F9.
 */
export interface PropertyRowProps {
  label: ReactNode
  unit?: string
  htmlFor?: string
  children: ReactNode
  className?: string
  divider?: boolean
}

export function PropertyRow({
  label,
  unit,
  htmlFor,
  children,
  className,
  divider = true,
}: PropertyRowProps): React.ReactElement {
  return (
    <div
      className={cn(
        "flex min-h-8 items-center justify-between gap-2 py-1 text-[12px]",
        divider && "border-b border-panel-subtle last:border-b-0",
        className,
      )}
    >
      {htmlFor !== undefined ? (
        <label htmlFor={htmlFor} className="min-w-0 text-ink-secondary">
          {label}
        </label>
      ) : (
        <span className="min-w-0 text-ink-secondary">{label}</span>
      )}
      <div className="flex shrink-0 items-center gap-1.5">
        <div className="font-data text-[12px] text-ink-primary [font-variant-numeric:tabular-nums]">
          {children}
        </div>
        {unit !== undefined && unit !== "" ? (
          <span className="font-data w-8 text-right text-[11px] text-ink-muted">
            {unit}
          </span>
        ) : null}
      </div>
    </div>
  )
}

/**
 * 1-Click Excel / LibreOffice TSV Table Copy (DESIGN.md §7.5):
 * Formats rows with French decimal commas and tab delimiters.
 */
export function TsvCopyButton({
  rows,
  label = "Copier pour Excel",
  ...props
}: Omit<CopyButtonProps, "value"> & {
  rows: ReadonlyArray<ReadonlyArray<string | number>>
}): React.ReactElement {
  return <CopyButton value={formatTsv(rows)} label={label} {...props} />
}
