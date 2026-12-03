import type { ComponentProps } from "react";
import { cn } from "../lib/cn";

/** shadcn/ui Table primitives (tabular figures via .font-data on cells). */
export function Table({ className, ...props }: ComponentProps<"table">) {
  return (
    <table
      className={cn("w-full caption-bottom text-[13px]", className)}
      data-slot="table"
      {...props}
    />
  );
}

export function TableHeader({ className, ...props }: ComponentProps<"thead">) {
  return (
    <thead
      className={cn(
        "sticky top-0 z-10 border-b border-hairline bg-panel text-left text-[11px] text-ink-muted",
        className,
      )}
      {...props}
    />
  );
}

export function TableBody({ className, ...props }: ComponentProps<"tbody">) {
  return <tbody className={cn("font-data", className)} {...props} />;
}

export function TableRow({ className, ...props }: ComponentProps<"tr">) {
  return <tr className={cn("border-t border-hairline", className)} {...props} />;
}

export function TableHead({ className, ...props }: ComponentProps<"th">) {
  return <th className={cn("py-1 font-normal", className)} {...props} />;
}

export function TableCell({ className, ...props }: ComponentProps<"td">) {
  return <td className={cn("py-1 pr-2 align-middle", className)} {...props} />;
}

/** Shared Swiss Metrology sticky header & footer primitives for all listings. */
export function ListingTableHead({
  className,
  ...props
}: React.HTMLAttributes<HTMLTableSectionElement>) {
  return (
    <thead
      className={cn(
        "sticky top-0 z-10 bg-panel text-left font-sans text-[11px] font-medium tracking-[0.01em] text-ink-muted",
        className,
      )}
      {...props}
    />
  );
}

export function ListingTh({ className, ...props }: React.ThHTMLAttributes<HTMLTableCellElement>) {
  return (
    <th
      className={cn(
        "border-b border-hairline bg-panel py-1.5 pr-2 font-sans text-[11px] font-medium tracking-[0.01em] text-ink-muted select-none",
        className,
      )}
      {...props}
    />
  );
}

export function ListingTfoot({
  className,
  ...props
}: React.HTMLAttributes<HTMLTableSectionElement>) {
  return (
    <tfoot
      className={cn(
        "sticky bottom-0 z-10 bg-panel font-data text-[11px] text-ink-secondary",
        className,
      )}
      {...props}
    />
  );
}
