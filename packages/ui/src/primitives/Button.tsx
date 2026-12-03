import type {
  ButtonHTMLAttributes,
  ForwardRefExoticComponent,
  ReactNode,
  RefAttributes,
} from "react"
import { Slot } from "@radix-ui/react-slot"
import { cn } from "../lib/cn"
import { Kbd } from "./Kbd"

export interface ButtonProps
  extendsButtonHTMLAttributes<HTMLButtonElement> {
  /** Toggle-style pressed state (MetrologyTable row actions, chip groups). */
  /** Keyboard shortcut hint rendered as a trailing `<Kbd>`. */
  /** Leading icon slot (24px grid, inherits currentColor). */
  variant?: "primary" | "secondary" | "outline" | "ghost" | "danger" | "subtle"
  size?: "xs" | "sm" | "md" | "icon-xs" | "icon-sm" | "lg"
  asChild?: boolean
  loading?: boolean
  active?: boolean
  shortcut?: string
  leadingIcon?: ReactNode
}

const buttonVariants = {
  primary:
    "bg-accent text-white hover:bg-accent-hover active:bg-accent-strong focus:ring-2 focus:ring-accent-ring focus:ring-offset-2",
  // `secondary` (M19 design sync): the panel-toned default for dense toolbars.
  secondary:
    "bg-panel-subtle text-ink-primary border border-hairline hover:bg-panel hover:border-hairline-strong focus:ring-2 focus:ring-accent-ring focus:ring-offset-2",
  outline:
    "border border-hairline bg-transparent hover:bg-panel-subtle hover:text-accent focus:ring-2 focus:ring-accent-ring focus:ring-offset-2",
  ghost:
    "bg-transparent hover:bg-panel-subtle focus:ring-2 focus:ring-accent-ring focus:ring-offset-2",
  danger:
    "bg-fail-bg text-fail-text border border-fail-border hover:bg-fail-border focus:ring-2 focus:ring-fail-border focus:ring-offset-2",
  subtle:
    "bg-accent-tint text-accent hover:bg-accent-ring/30 focus:ring-2 focus:ring-accent-ring focus:ring-offset-2",
  // Legacy alias kept for the v2 call sites.
  destructive:
    "bg-fail-bg text-fail-text border border-fail-border hover:bg-fail-border focus:ring-2 focus:ring-fail-border focus:ring-offset-2",
}

const buttonSizes = {
  xs: "h-6 px-2 text-body-sm", // chip groups / table row actions
  sm: "h-7 px-2.5 text-body-sm", // toolbar buttons
  md: "h-8 px-3 text-body", // inspector buttons
  lg: "h-9 px-4 text-body font-semibold", // primary CTAs
  "icon-xs": "h-6 w-6 p-0 text-body-sm", // square icon-only (dense toolbars)
  "icon-sm": "h-7 w-7 p-0 text-body-sm", // square icon-only (toolbars)
}

export const Button = Object.assign(
  (({
    className,
    variant = "primary",
    size = "md",
    asChild = false,
    loading = false,
    active = false,
    shortcut,
    leadingIcon,
    disabled,
    children,
    ...props
  }: ButtonProps) => {
    const cls = cn(
      "inline-flex items-center justify-center gap-1.5 rounded-sm font-semibold transition-colors duration-150 ease-[cubic-bezier(0.22,1,0.36,1)]",
      "disabled:opacity-40 disabled:pointer-events-none",
      "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent-ring focus-visible:ring-offset-2",
      buttonVariants[variant],
      buttonSizes[size],
      active && "ring-2 ring-accent-ring bg-accent-tint text-accent",
      className,
    )
    if (asChild) {
      // Radix Slot accepts EXACTLY ONE element child: rendering the loading
      // spinner as a sibling (`{loading && <svg />}{children}`) makes
      // Children.count() === 2 and Slot throws ("Slot failed to slot onto
      // its children"). asChild + loading therefore omits the spinner —
      // the single child keeps full control of its content.
      return (
        <Slot
          className={cls}
          aria-disabled={disabled || loading}
          aria-busy={loading}
          {...props}
        >
          {children}
        </Slot>
      )
    }
    return (
      <button
        className={cls}
        disabled={disabled || loading}
        aria-busy={loading}
        data-active={active || undefined}
        {...props}
      >
        {leadingIcon}
        {loading && (
          <svg
            className="animate-spin h-4 w-4"
            xmlns="http://www.w3.org/2000/svg"
            fill="none"
            viewBox="0 0 24 24"
            strokeWidth={2}
            stroke="currentColor"
            aria-hidden="true"
          >
            <circle
              className="opacity-25"
              cx="12"
              cy="12"
              r="10"
              stroke="currentColor"
            />
            <path
              className="opacity-75"
              fill="currentColor"
              d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4zm2 5.291A7.962 7.962 0 014 12H0c0 3.042 1.135 5.824 3 7.938l3-2.647z"
            />
          </svg>
        )}
        {children}
        {shortcut !== undefined && <Kbd>{shortcut}</Kbd>}
      </button>
    )
  }) as ForwardRefExoticComponent<ButtonProps & RefAttributes<HTMLButtonElement>>,
  {
    displayName: "Button",
  },
)
