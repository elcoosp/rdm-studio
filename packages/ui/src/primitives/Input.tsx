import { forwardRef, type InputHTMLAttributes, type ReactNode } from "react";

import { cn } from "../lib/cn";

/** Input sizes (M19 design sync): dense tables → inspector → forms. */
const inputSizes = {
  xs: "h-6 px-1.5 text-body-sm",
  sm: "h-7 px-2 text-body-sm",
  md: "h-8 px-2 text-body-sm",
};

export interface InputProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "size"> {
  /** Density step (`xs` for dense tables, `md` the form default). */
  size?: "xs" | "sm" | "md";
  /** JetBrains Mono data font for numeric/technical values (default on). */
  mono?: boolean;
  /** Trailing unit chip (`kN`, `MPa`, … — never a hardcoded conversion). */
  unit?: string;
  /** Leading adornment (icon / prefix). */
  leadingAdornment?: ReactNode;
  /** Optional class override for the outer flex container (e.g. `w-12 shrink-0`). */
  wrapperClassName?: string;
}

/** Text input (DESIGN.md §6): hairline border, mono data font, canonical
 * radius. The M19 design sync adds the size scale, the unit chip and the
 * leading adornment so the 28 hand-styled call sites collapse onto it. */
export const Input = forwardRef<HTMLInputElement, InputProps>(
  function Input(
    { className, wrapperClassName, size = "md", mono = true, unit, leadingAdornment, ...props },
    ref,
  ) {
    return (
      <div
        className={cn(
          "relative inline-flex w-full min-w-0 items-center",
          wrapperClassName,
        )}
      >
        {leadingAdornment !== undefined && (
          <span
            aria-hidden="true"
            className="pointer-events-none absolute left-2 text-ink-muted"
          >
            {leadingAdornment}
          </span>
        )}
        <input
          ref={ref}
          data-mono={mono || undefined}
          className={cn(
            "w-full min-w-0 rounded-sm border border-hairline bg-panel text-ink-primary placeholder:text-ink-muted focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent-ring disabled:opacity-40",
            inputSizes[size],
            mono && "font-data tabular-nums",
            leadingAdornment !== undefined && "pl-7",
            unit !== undefined && "pr-10",
            className,
          )}
          {...props}
        />
        {unit !== undefined && (
          <span
            aria-hidden="true"
            className="font-data pointer-events-none absolute right-2 text-caption text-ink-muted"
          >
            {unit}
          </span>
        )}
      </div>
    );
  },
);
