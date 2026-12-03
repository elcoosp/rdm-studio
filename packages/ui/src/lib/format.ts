/**
 * Locale-scalable engineering number & TSV formatters powered by native
 * `Intl.NumberFormat` (DESIGN.md §3 & §7.5):
 * - Cached `Intl.NumberFormat` instances (sub-microsecond per call)
 * - `useGrouping: false` so tabular columns & Excel/LibreOffice TSV exports
 *   never break on non-breaking thin group spaces
 * - Safe "—" fallback for `null`, `undefined`, `NaN`, and `±Infinity`
 */

const formatterCache = new Map<string, Intl.NumberFormat>();

function resolveLocale(locale?: string): string {
  if (locale !== undefined && locale !== "") return locale;
  if (typeof window !== "undefined") {
    const stored = window.localStorage.getItem("rdm-locale");
    if (stored === "en") return "en-US";
    if (stored === "fr") return "fr-FR";
  }
  return "fr-FR";
}

function getFormatter(digits: number, locale?: string): Intl.NumberFormat {
  const loc = resolveLocale(locale);
  const key = `${loc}:${digits}`;
  let fmt = formatterCache.get(key);
  if (fmt === undefined) {
    fmt = new Intl.NumberFormat(loc, {
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
      useGrouping: false,
    });
    formatterCache.set(key, fmt);
  }
  return fmt;
}

export function formatNumber(
  value: number | null | undefined,
  digits = 2,
  locale?: string,
): string {
  if (value === null || value === undefined || !Number.isFinite(value)) {
    return "—";
  }
  return getFormatter(digits, locale).format(value);
}

/**
 * French-locale engineering formatter with a configurable fallback for
 * `null` / `undefined` / `NaN` / `±Infinity` (DESIGN.md §3 & §7.5). The single
 * replacement for the 11+ copy-pasted `formatNumber(v, d).replace(".", ",")`
 * helpers across `apps/web` (`CompositeSectionStudio`, `ConnectionStudioModal`,
 * `DynamicsLensModal`, `FootingStudioModal`, `FoundationTablePanel`,
 * `MovingLoadPanel`, `ClimaticLoadsModal`, `M14Panels`, `WhyDrawer`,
 * `csvExport`, `footingReportChapter`).
 */
export function formatFr(
  value: number | null | undefined,
  digits = 2,
  fallback = "—",
): string {
  if (value === null || value === undefined || !Number.isFinite(value)) {
    return fallback;
  }
  return getFormatter(digits, "fr-FR").format(value);
}

/** Legacy alias of `formatFr(value, digits)` (kept for existing call sites). */
export function formatFrNumber(value: number | null | undefined, digits = 2): string {
  return formatFr(value, digits);
}

export function formatNumberWithUnit(
  value: number | null | undefined,
  unit: string,
  digits = 2,
  locale?: string,
): string {
  const num = formatNumber(value, digits, locale);
  return num === "—" || unit === "" ? num : `${num}\u00A0${unit}`;
}

export function formatTsv(
  rows: ReadonlyArray<ReadonlyArray<string | number>>,
  locale?: string,
): string {
  const loc = resolveLocale(locale);
  const rawFmt = new Intl.NumberFormat(loc, {
    maximumFractionDigits: 12,
    useGrouping: false,
  });
  return rows
    .map((r) =>
      r
        .map((cell) =>
          typeof cell === "number"
            ? Number.isFinite(cell)
              ? rawFmt.format(cell)
              : "—"
            : cell.replace(/[\t\r\n]+/g, " "),
        )
        .join("\t"),
    )
    .join("\n");
}
