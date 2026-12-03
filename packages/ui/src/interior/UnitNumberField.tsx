import { useId, type ReactElement } from "react";

import { NumberFieldInput, NumberFieldRoot } from "../primitives/NumberField";
import { cn } from "../lib/cn";

/**
 * Unified labelled SI ↔ display `NumberField` (DESIGN.md §3 & §6): a single
 * source of truth replacing the 7 copy-pasted `DimRow` / `ParamNumberField` /
 * `mmField` / inline `<label> + NumberFieldRoot + NumberFieldInput` rows in
 * `ConnectionStudioModal`, `ParametricFrameModal`, `FootingStudioModal`,
 * `StudioM12Panels`, `CompositeSectionStudio`, `ClimaticLoadsModal`.
 *
 * `value` is the **stored / source** value (e.g. SI metres); the displayed
 * value is `value × scale` (e.g. `scale = 1000` for `m ↔ mm`). `min` / `max`
 * / `step` are expressed in **display** units (matching `DimRow`'s `minMm` /
 * `mmStep`); `onValueChange` receives the next **source** value.
 */
export interface UnitNumberFieldProps {
  label: string;
  /** Stored / source value (e.g. SI metres). Displayed value = `value × scale`. */
  value: number;
  /** Source → display scale (`1000` for `m ↔ mm`). Defaults to `1`. */
  scale?: number;
  /** Display unit suffix rendered after the input (`mm`, `GPa`, …). */
  unit?: string;
  /** Display-unit minimum bound. */
  min?: number;
  /** Display-unit maximum bound. */
  max?: number;
  /** Display-unit step. */
  step?: number;
  /** Receives the next **source** value (`display / scale`). */
  onValueChange: (source: number) => void;
  /** `"row"` (label left, control right) or `"stacked"` (label above). */
  layout?: "row" | "stacked";
  id?: string;
  testId?: string;
  className?: string;
  inputClassName?: string;
  disabled?: boolean;
  /** Defaults to `"decimal"` (DESIGN.md §7.2 — prevents iOS Safari auto-zoom). */
  inputMode?: "decimal" | "numeric";
}

export function UnitNumberField({
  label,
  value,
  scale,
  unit,
  min,
  max,
  step,
  onValueChange,
  layout = "row",
  id,
  testId,
  className,
  inputClassName,
  disabled,
  inputMode = "decimal",
}: UnitNumberFieldProps): ReactElement {
  const sourceScale = scale ?? 1;
  const display = value * sourceScale;
  const reactId = useId();
  const fieldId = id ?? reactId;
  return (
    <NumberFieldRoot
      value={display}
      min={min}
      max={max}
      step={step}
      disabled={disabled}
      onValueChange={(next) => {
        if (next !== null && Number.isFinite(next)) {
          onValueChange(next / sourceScale);
        }
      }}
    >
      <div
        className={cn(
          layout === "row"
            ? "flex items-center justify-between gap-2"
            : "flex flex-col gap-1",
          className,
        )}
      >
        <label htmlFor={fieldId} className="text-[12px] text-ink-secondary">
          {label}
        </label>
        <div className="flex items-center gap-1.5">
          <NumberFieldInput
            id={fieldId}
            data-testid={testId}
            inputMode={inputMode}
            className={cn(
              "font-data h-7 w-20 px-1.5 text-right text-[12px] [font-variant-numeric:tabular-nums]",
              inputClassName,
            )}
          />
          {unit !== undefined && unit !== "" ? (
            <span className="font-data text-[11px] text-ink-muted">{unit}</span>
          ) : null}
        </div>
      </div>
    </NumberFieldRoot>
  );
}
