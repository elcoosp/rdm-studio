/**
 * Canonical Swiss Metrology number & TSV formatters (DESIGN.md §3 & §7.5):
 * French decimal comma, non-breaking space before units, and safe "—"
 * fallback for non-finite values.
 */

export function formatFrNumber(value: number | null | undefined, digits = 2): string {
  if (value === null || value === undefined || !Number.isFinite(value)) {
    return "—";
  }
  return value.toFixed(digits).replace(".", ",");
}

export function formatFrWithUnit(
  value: number | null | undefined,
  unit: string,
  digits = 2,
): string {
  const num = formatFrNumber(value, digits);
  return num === "—" || unit === "" ? num : `${num}\u00A0${unit}`;
}

export function formatTsv(rows: ReadonlyArray<ReadonlyArray<string | number>>): string {
  return rows
    .map((r) =>
      r
        .map((cell) =>
          typeof cell === "number"
            ? Number.isFinite(cell)
              ? String(cell).replace(".", ",")
              : "—"
            : cell.replace(/[\t\r\n]+/g, " "),
        )
        .join("\t"),
    )
    .join("\n");
}
