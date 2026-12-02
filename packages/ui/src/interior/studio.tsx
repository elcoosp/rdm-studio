import { Component, useEffect, useState, type ErrorInfo, type ReactNode } from "react";
import { createPortal } from "react-dom";

import { cn } from "../lib/cn";
import { Button } from "../primitives/Button";

// ── M19 design sync — the 8 flexible composed components ─────────────────
// The studio surfaces (18 modals, 5 studio routes, panels) were measured
// duplicating hand-styled modals / KPI strips / metrology tables / SVG
// frames; these eight components are the single implementation every
// surface composes from now on. Every visual decision resolves from the
// DESIGN.md tokens of `@rdm-studio/ui/tokens.css`.

/**
 * The studio modal chrome: titled header (icon + optional normative badge),
 * scrollable body, footer with left/right action slots. Sizes step through
 * the canonical radius/spacing scale; `size="full"` covers the sheet.
 */
export interface StudioModalProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  subtitle?: string;
  icon?: ReactNode;
  /** Normative reference badge (`EN 1993-1-1 §6.2.5`). */
  normBadge?: string;
  size?: "sm" | "md" | "lg" | "xl" | "full";
  headerExtra?: ReactNode;
  footerLeft?: ReactNode;
  footerRight?: ReactNode;
  bodyClassName?: string;
  closeTestId?: string;
  testId?: string;
  children: ReactNode;
}

const modalSizes = {
  sm: "max-w-md rounded-lg",
  md: "max-w-2xl rounded-lg",
  lg: "max-w-4xl rounded-lg",
  xl: "max-w-6xl rounded-lg",
  full: "h-[calc(100dvh-2rem)] max-w-[calc(100vw-2rem)] rounded-lg",
};


class ModalErrorBoundary extends Component<
  { children: ReactNode; onClose: () => void },
  { error: Error | null }
> {
  override state: { error: Error | null } = { error: null };

  static getDerivedStateFromError(error: Error): { error: Error } {
    return { error };
  }

  override componentDidCatch(error: Error, info: ErrorInfo): void {
    console.error("[StudioModal] isolated render error:", error, info.componentStack);
  }

  override render(): ReactNode {
    if (this.state.error !== null) {
      return (
        <div
          className="flex min-h-[220px] flex-col items-center justify-center gap-3 rounded-md border border-fail-border bg-fail-bg/50 px-6 py-8 text-center"
          data-testid="modal-error-card"
        >
          <p className="text-[14px] font-semibold text-ink-primary">
            Cet outil a rencontré une erreur d&apos;affichage.
          </p>
          <p className="font-data max-w-md break-all text-[11px] leading-4 text-ink-secondary">
            {this.state.error.message}
          </p>
          <p className="max-w-md text-[12px] text-ink-secondary">
            Votre modèle et l&apos;atelier derrière restent intacts et sauvegardés en local.
          </p>
          <div className="mt-1 flex items-center gap-2">
            <Button
              type="button"
              variant="secondary"
              size="sm"
              onClick={() => this.setState({ error: null })}
            >
              Réessayer
            </Button>
            <Button
              type="button"
              variant="primary"
              size="sm"
              onClick={this.props.onClose}
            >
              Fermer l&apos;outil
            </Button>
          </div>
        </div>
      );
    }
    return this.props.children;
  }
}

export function StudioModal({
  open,
  onOpenChange,
  title,
  subtitle,
  icon,
  normBadge,
  size = "md",
  headerExtra,
  footerLeft,
  footerRight,
  bodyClassName,
  closeTestId,
  testId,
  children,
}: StudioModalProps) {
  useEffect(() => {
    if (!open) return;
    const handler = (event: KeyboardEvent) => {
      if (event.key === "Escape") onOpenChange(false);
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [open, onOpenChange]);
  if (!open || typeof document === "undefined") {
    return null;
  }
  return createPortal(
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-ink-primary/35 p-4 backdrop-blur-[2px]"
      role="presentation"
      onClick={(event) => {
        if (event.target === event.currentTarget) {
          onOpenChange(false);
        }
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label={title}
        data-testid={testId}
        className={cn(
          "flex max-h-[min(90dvh,880px)] w-full flex-col overflow-hidden border border-hairline bg-panel shadow-[0_20px_50px_rgba(15,23,42,0.16)]",
          modalSizes[size],
        )}
      >
        <header className="flex shrink-0 items-center gap-3 border-b border-hairline bg-panel px-5 py-3.5">
          {icon !== undefined && (
            <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-hairline bg-panel-subtle text-accent">
              {icon}
            </span>
          )}
          <div className="min-w-0 flex-1">
            <h2 className="truncate text-[14px] font-semibold tracking-tight text-ink-primary">
              {title}
            </h2>
            {subtitle !== undefined && (
              <p className="truncate text-[12px] text-ink-muted">{subtitle}</p>
            )}
          </div>
          {normBadge !== undefined && (
            <span className="font-data shrink-0 rounded-xs border border-hairline bg-panel-subtle px-2 py-0.5 text-[11px] font-medium text-ink-secondary">
              {normBadge}
            </span>
          )}
          {headerExtra}
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="Fermer"
            data-testid={closeTestId}
            onClick={() => onOpenChange(false)}
          >
            <svg viewBox="0 0 24 24" className="h-4 w-4" aria-hidden="true">
              <path
                d="M6 6l12 12M18 6L6 18"
                stroke="currentColor"
                strokeWidth="1.6"
                strokeLinecap="round"
                fill="none"
              />
            </svg>
          </Button>
        </header>
        <div className={cn("min-h-0 flex-1 overflow-y-auto px-5 py-4", bodyClassName)}>
          <ModalErrorBoundary onClose={() => onOpenChange(false)}>{children}</ModalErrorBoundary>
        </div>
        {(footerLeft !== undefined || footerRight !== undefined) && (
          <footer className="flex shrink-0 items-center justify-between gap-3 border-t border-hairline bg-panel-subtle/60 px-5 py-3">
            <div className="flex items-center gap-2">{footerLeft}</div>
            <div className="flex items-center gap-2">{footerRight}</div>
          </footer>
        )}
      </div>
    </div>,
    document.body,
  );
}

/** Surface tones (DESIGN.md §2 daylight surfaces + status tones). */
export type SurfaceTone =
  | "panel"
  | "canvas"
  | "subtle"
  | "accent"
  | "pass"
  | "warn"
  | "fail";

const surfaceTones: Record<SurfaceTone, string> = {
  panel: "bg-panel border-hairline",
  canvas: "bg-canvas border-hairline",
  subtle: "bg-panel-subtle border-hairline",
  accent: "bg-accent-tint border-accent-ring",
  pass: "bg-pass-bg border-pass-border",
  warn: "bg-warn-bg border-warn-border",
  fail: "bg-fail-bg border-fail-border",
};

const surfacePaddings = {
  none: "",
  xs: "p-2",
  sm: "p-3",
  md: "p-4",
};

/** The metrology surface panel: one tone + padding + radius step for the
 * 297 measured `border-hairline` card duplications. */
export function SurfacePanel({
  tone = "panel",
  padding = "sm",
  radius = "sm",
  className,
  testId,
  children,
}: {
  tone?: SurfaceTone;
  padding?: "none" | "xs" | "sm" | "md";
  radius?: "sm" | "md" | "lg";
  className?: string;
  testId?: string;
  children: ReactNode;
}) {
  return (
    <section
      data-testid={testId}
      className={cn(
        "border",
        surfaceTones[tone],
        surfacePaddings[padding],
        radius === "sm" && "rounded-sm",
        radius === "md" && "rounded-md",
        radius === "lg" && "rounded-lg",
        className,
      )}
    >
      {children}
    </section>
  );
}

/** KPI value tone (neutral measurement, pass/warn/fail verdict). */
export type KpiTone = "neutral" | "pass" | "warn" | "fail";

const kpiTones: Record<KpiTone, string> = {
  neutral: "text-ink-primary",
  pass: "text-pass-text",
  warn: "text-warn-text",
  fail: "text-fail-text",
};

function formatKpiValue(value: number, precision: number): string {
  return value.toLocaleString("fr-FR", {
    minimumFractionDigits: precision,
    maximumFractionDigits: precision,
  });
}

/** One KPI tile: label + tabular-numeral value + optional unit. */
export function KpiTile({
  label,
  value,
  unit,
  tone = "neutral",
  precision = 2,
  compact = false,
  testId,
}: {
  label: string;
  value: number;
  unit?: string;
  tone?: KpiTone;
  precision?: number;
  compact?: boolean;
  testId?: string;
}) {
  return (
    <div
      data-testid={testId}
      className={cn(
        "border border-hairline bg-panel",
        compact ? "px-2 py-1.5" : "px-3 py-2",
        "rounded-sm",
      )}
    >
      <div className="text-caption uppercase tracking-wide text-ink-muted">
        {label}
      </div>
      <div
        className={cn(
          "font-data tabular-nums leading-tight",
          compact ? "text-body" : "text-kpi",
          kpiTones[tone],
        )}
      >
        {formatKpiValue(value, precision)}
        {unit !== undefined && (
          <span className="ml-1 text-caption text-ink-muted">{unit}</span>
        )}
      </div>
    </div>
  );
}

/** A horizontal strip of KPI tiles (results headers, report summaries). */
export function KpiStrip({
  items,
  compact = false,
  className,
}: {
  items: {
    label: string;
    value: number;
    unit?: string;
    tone?: KpiTone;
    precision?: number;
    testId?: string;
  }[];
  compact?: boolean;
  className?: string;
}) {
  return (
    <div className={cn("grid gap-2", className)} role="group" aria-label="Indicateurs">
      {items.map((item) => (
        <KpiTile key={item.label} compact={compact} {...item} />
      ))}
    </div>
  );
}

/** Collapsible inspector section (title + badge + actions + body). */
export function InspectorSection({
  title,
  badge,
  actions,
  collapsible = true,
  defaultOpen = true,
  children,
}: {
  title: string;
  badge?: ReactNode;
  actions?: ReactNode;
  collapsible?: boolean;
  defaultOpen?: boolean;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(defaultOpen);
  return (
    <section className="border-b border-hairline last:border-b-0">
      <div className="flex items-center gap-2 px-3 py-2">
        <button
          type="button"
          disabled={!collapsible}
          aria-expanded={open}
          className="flex min-w-0 flex-1 items-center gap-2 text-left"
          onClick={() => {
            if (collapsible) {
              setOpen((v) => !v);
            }
          }}
        >
          {collapsible && (
            <svg
              viewBox="0 0 24 24"
              className={cn(
                "h-3.5 w-3.5 text-ink-muted transition-transform",
                open && "rotate-90",
              )}
              aria-hidden="true"
            >
              <path d="M9 6l6 6-6 6" stroke="currentColor" strokeWidth="1.5" fill="none" />
            </svg>
          )}
          <span className="text-body font-semibold text-ink-primary">{title}</span>
          {badge}
        </button>
        {actions}
      </div>
      {open && <div className="px-3 pb-3">{children}</div>}
    </section>
  );
}

/** A metrology table row shape (generic row payload + stable row id). */
export interface MetrologyColumn<Row> {
  key: string;
  header: string;
  align?: "left" | "right" | "center";
  mono?: boolean;
  render?: (row: Row) => ReactNode;
  /** Raw numeric accessor for the footer summary. */
  summary?: (rows: Row[]) => number;
  unit?: string;
}

/**
 * The metrology table: sticky mono header, hairline rows, keyboard-
 * selectable rows, footer summary of the `summary` columns. Replaces the
 * 30 measured hand-styled `<table>` implementations.
 */
export function MetrologyTable<Row>({
  columns,
  rows,
  getRowId,
  selectedId,
  onSelectRow,
  emptyState,
  footerSummary,
  compact = false,
  testId,
}: {
  columns: MetrologyColumn<Row>[];
  rows: Row[];
  getRowId: (row: Row) => string;
  selectedId?: string;
  onSelectRow?: (row: Row) => void;
  emptyState?: ReactNode;
  footerSummary?: boolean;
  compact?: boolean;
  testId?: string;
}) {
  const alignClass = (align: MetrologyColumn<Row>["align"]) =>
    align === "right" ? "text-right" : align === "center" ? "text-center" : "text-left";
  if (rows.length === 0 && emptyState !== undefined) {
    return <div className="px-3 py-6 text-caption text-ink-muted">{emptyState}</div>;
  }
  return (
    <div className="overflow-x-auto" data-testid={testId}>
      <table className="w-full border-collapse">
        <thead>
          <tr className="border-b border-hairline-strong bg-panel-subtle">
            {columns.map((column) => (
              <th
                key={column.key}
                scope="col"
                className={cn(
                  "font-data px-2 py-1.5 text-caption font-semibold uppercase tracking-wide text-ink-secondary",
                  alignClass(column.align),
                )}
              >
                {column.header}
                {column.unit !== undefined && (
                  <span className="ml-1 font-normal text-ink-muted">[{column.unit}]</span>
                )}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => {
            const id = getRowId(row);
            const selected = selectedId === id;
            return (
              <tr
                key={id}
                data-testid={testId !== undefined ? `${testId}-row-${id}` : undefined}
                aria-selected={selected}
                className={cn(
                  "border-b border-hairline transition-colors",
                  selected ? "bg-accent-tint" : "hover:bg-panel-subtle",
                )}
                onClick={() => onSelectRow?.(row)}
              >
                {columns.map((column) => (
                  <td
                    key={column.key}
                    className={cn(
                      compact ? "px-2 py-1" : "px-2 py-1.5",
                      "text-body-sm text-ink-primary",
                      column.mono !== false && "font-data tabular-nums",
                      alignClass(column.align),
                    )}
                  >
                    {column.render !== undefined
                      ? column.render(row)
                      : String((row as Record<string, unknown>)[column.key] ?? "—")}
                  </td>
                ))}
              </tr>
            );
          })}
        </tbody>
        {footerSummary === true && (
          <tfoot>
            <tr className="border-t border-hairline-strong bg-panel-subtle">
              {columns.map((column, index) => (
                <td
                  key={column.key}
                  className={cn(
                    "font-data px-2 py-1 text-caption text-ink-secondary",
                    alignClass(column.align),
                  )}
                >
                  {index === 0
                    ? "Σ"
                    : column.summary !== undefined
                      ? `${formatKpiValue(column.summary(rows), 2)}${column.unit !== undefined ? ` ${column.unit}` : ""}`
                      : ""}
                </td>
              ))}
            </tr>
          </tfoot>
        )}
      </table>
    </div>
  );
}

/** Preset chip item (label + optional value + shortcut). */
export interface PresetChipItem {
  id: string;
  label: string;
  value?: string;
  shortcut?: string;
}

/** The preset chip group (loads / combinations / spectra presets). */
export function PresetChipGroup({
  items,
  value,
  onSelect,
  size = "sm",
  wrap = true,
  testId,
}: {
  items: PresetChipItem[];
  value?: string;
  onSelect: (id: string) => void;
  size?: "xs" | "sm";
  wrap?: boolean;
  testId?: string;
}) {
  return (
    <div
      role="radiogroup"
      aria-label="Presets"
      data-testid={testId}
      className={cn("flex gap-1.5", wrap ? "flex-wrap" : "overflow-x-auto")}
    >
      {items.map((item) => {
        const selected = value === item.id;
        return (
          <Button
            key={item.id}
            variant={selected ? "subtle" : "secondary"}
            size={size === "xs" ? "xs" : "sm"}
            active={selected}
            aria-pressed={selected}
            data-testid={testId !== undefined ? `${testId}-${item.id}` : undefined}
            onClick={() => onSelect(item.id)}
            shortcut={item.shortcut}
          >
            {item.label}
            {item.value !== undefined && (
              <span className="font-data text-caption text-ink-muted">{item.value}</span>
            )}
          </Button>
        );
      })}
    </div>
  );
}

/** The SVG diagram frame: titled, legend-able, action-able container for
 * the engineering SVGs (BMD/SFD, sections, details). */
export function SvgDiagramFrame({
  title,
  subtitle,
  legend,
  actions,
  minHeight = 200,
  testId,
  children,
}: {
  title?: string;
  subtitle?: string;
  legend?: ReactNode;
  actions?: ReactNode;
  minHeight?: number;
  testId?: string;
  children: ReactNode;
}) {
  return (
    <figure
      data-testid={testId}
      className="border border-hairline bg-panel"
      style={{ minHeight }}
    >
      {(title !== undefined || actions !== undefined) && (
        <figcaption className="flex items-center justify-between gap-2 border-b border-hairline px-3 py-2">
          <div className="min-w-0">
            {title !== undefined && (
              <div className="text-body-sm font-semibold text-ink-primary">{title}</div>
            )}
            {subtitle !== undefined && (
              <div className="text-caption text-ink-muted">{subtitle}</div>
            )}
          </div>
          <div className="flex items-center gap-1.5">{actions}</div>
        </figcaption>
      )}
      <div className="px-3 py-2">{children}</div>
      {legend !== undefined && (
        <div className="flex flex-wrap items-center gap-3 border-t border-hairline px-3 py-1.5 text-caption text-ink-muted">
          {legend}
        </div>
      )}
    </figure>
  );
}

/** Export formats (the download buttons of results / report). */
export type ExportFormat = "pdf" | "json" | "csv" | "dxf" | "bim" | "html";

const exportIcons: Record<ExportFormat, ReactNode> = {
  pdf: (
    <svg viewBox="0 0 24 24" className="h-4 w-4" aria-hidden="true">
      <path d="M7 3h7l4 4v14H7z" stroke="currentColor" strokeWidth="1.5" fill="none" />
      <path d="M14 3v4h4" stroke="currentColor" strokeWidth="1.5" fill="none" />
    </svg>
  ),
  json: (
    <svg viewBox="0 0 24 24" className="h-4 w-4" aria-hidden="true">
      <path d="M9 4H6v6l-2 2 2 2v6h3M15 4h3v6l2 2-2 2v6h-3" stroke="currentColor" strokeWidth="1.5" fill="none" />
    </svg>
  ),
  csv: (
    <svg viewBox="0 0 24 24" className="h-4 w-4" aria-hidden="true">
      <path d="M4 6h16M4 12h16M4 18h16" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  ),
  dxf: (
    <svg viewBox="0 0 24 24" className="h-4 w-4" aria-hidden="true">
      <rect x="4" y="4" width="16" height="16" stroke="currentColor" strokeWidth="1.5" fill="none" />
      <path d="M4 4l16 16" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  ),
  bim: (
    <svg viewBox="0 0 24 24" className="h-4 w-4" aria-hidden="true">
      <path d="M3 10l9-6 9 6-9 6z" stroke="currentColor" strokeWidth="1.5" fill="none" />
      <path d="M7 12v5l5 3 5-3v-5" stroke="currentColor" strokeWidth="1.5" fill="none" />
    </svg>
  ),
  html: (
    <svg viewBox="0 0 24 24" className="h-4 w-4" aria-hidden="true">
      <path d="M8 8l-4 4 4 4M16 8l4 4-4 4" stroke="currentColor" strokeWidth="1.5" fill="none" />
    </svg>
  ),
};

/** The export action button (format icon + label + loading state). */
export function ExportActionButton({
  format,
  label,
  onClick,
  loading = false,
  disabled = false,
  testId,
}: {
  format: ExportFormat;
  label: string;
  onClick: () => void;
  loading?: boolean;
  disabled?: boolean;
  testId?: string;
}) {
  return (
    <Button
      variant="secondary"
      size="sm"
      onClick={onClick}
      loading={loading}
      disabled={disabled}
      leadingIcon={exportIcons[format]}
      data-testid={testId}
    >
      {label}
    </Button>
  );
}

