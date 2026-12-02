import type { ForwardRefExoticComponent, HTMLAttributes, RefAttributes } from "react";
import { cn } from "../lib/cn";

export interface CardProps extends HTMLAttributes<HTMLDivElement> {
  variant?: "default" | "panel" | "overlay";
  padding?: "none" | "sm" | "md" | "lg";
}

const cardVariants = {
  default: "rounded-lg border border-hairline bg-panel",
  panel: "rounded-md border border-hairline bg-panel",
  overlay: "rounded-lg border border-hairline bg-panel shadow-floating",
};

const cardPaddings = {
  none: "",
  sm: "p-2",
  md: "p-3",
  lg: "p-4",
};

export const Card = Object.assign(
  (({
    className,
    variant = "default",
    padding = "md",
    children,
    ...props
  }: CardProps) => (
    <div
      className={cn(
        cardVariants[variant],
        cardPaddings[padding],
        className,
      )}
      {...props}
    >
      {children}
    </div>
  )) as ForwardRefExoticComponent<CardProps & RefAttributes<HTMLDivElement>>,
  { displayName: "Card" },
);
/** Section title inside a card (M19 design sync: the app-side pair). */
export function CardTitle({ className, ...props }: HTMLAttributes<HTMLHeadingElement>) {
  return <h3 className={cn("text-title-sm font-semibold text-ink-primary", className)} {...props} />;
}

/** Card body padding block (M19 design sync: the app-side pair). */
export function CardBody({ className, ...props }: HTMLAttributes<HTMLDivElement>) {
  return <div className={cn("px-4 py-3", className)} {...props} />;
}
