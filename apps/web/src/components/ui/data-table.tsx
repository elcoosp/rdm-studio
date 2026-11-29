import { useRef, useState } from "react";
import {
  flexRender,
  getCoreRowModel,
  getSortedRowModel,
  useReactTable,
  type ColumnDef,
  type RowSelectionState,
  type SortingState,
} from "@tanstack/react-table";

import { cn } from "@/lib/cn";

export function DataTable<T>({
  columns,
  data,
  rowSelection,
  onRowSelectionChange,
  enableRowSelection = false,
  onRowClick,
  onRowHover,
  onRowDelete,
  isRowActive,
  rowClassName,
  footer,
  className,
}: {
  columns: ColumnDef<T, unknown>[];
  data: T[];
  rowSelection?: RowSelectionState;
  onRowSelectionChange?: (next: RowSelectionState) => void;
  enableRowSelection?: boolean;
  onRowClick?: (row: T, event: React.MouseEvent<HTMLTableRowElement>) => void;
  onRowHover?: (row: T | null) => void;
  onRowDelete?: (row: T) => void;
  isRowActive?: (row: T) => boolean;
  rowClassName?: (row: T) => string | undefined;
  footer?: React.ReactNode;
  className?: string;
}) {
  const [sorting, setSorting] = useState<SortingState>([]);
  const hostRef = useRef<HTMLDivElement>(null);

  const table = useReactTable({
    data,
    columns,
    state: {
      sorting,
      ...(rowSelection === undefined ? {} : { rowSelection }),
    },
    onSortingChange: setSorting,
    onRowSelectionChange:
      onRowSelectionChange === undefined
        ? undefined
        : (updater) => {
            const next = typeof updater === "function" ? updater(rowSelection ?? {}) : updater;
            onRowSelectionChange(next);
          },
    enableRowSelection,
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
  });

  const rows = table.getRowModel().rows;

  const handleKeyDown = (event: React.KeyboardEvent<HTMLDivElement>): void => {
    const target = event.target as HTMLElement | null;
    if (
      target !== null &&
      (target.tagName === "INPUT" ||
        target.tagName === "TEXTAREA" ||
        target.tagName === "SELECT" ||
        target.isContentEditable)
    ) {
      return;
    }
    if (rows.length === 0) {
      return;
    }
    const activeIdx =
      isRowActive === undefined ? -1 : rows.findIndex((r) => isRowActive(r.original));

    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const delta = event.key === "ArrowDown" ? 1 : -1;
      const nextIdx =
        activeIdx === -1
          ? delta > 0
            ? 0
            : rows.length - 1
          : Math.max(0, Math.min(rows.length - 1, activeIdx + delta));
      const nextRow = rows[nextIdx];
      if (nextRow !== undefined) {
        onRowClick?.(nextRow.original, event as unknown as React.MouseEvent<HTMLTableRowElement>);
        onRowHover?.(nextRow.original);
        const tr = hostRef.current?.querySelectorAll("tbody tr")[nextIdx];
        tr?.scrollIntoView({ block: "nearest" });
      }
      return;
    }

    if ((event.key === "Delete" || event.key === "Backspace") && activeIdx !== -1 && onRowDelete) {
      const current = rows[activeIdx];
      if (current !== undefined) {
        event.preventDefault();
        onRowDelete(current.original);
      }
    }
  };

  return (
    <div
      ref={hostRef}
      tabIndex={0}
      onKeyDown={handleKeyDown}
      className={cn(
        "overflow-auto focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-accent/40",
        className,
      )}
    >
      <table className="w-full border-separate border-spacing-0 text-[13px]">
        <thead className="sticky top-0 z-10 border-b border-hairline bg-panel text-left text-[11px] text-ink-muted">
          {table.getHeaderGroups().map((headerGroup) => (
            <tr key={headerGroup.id}>
              {headerGroup.headers.map((header) => {
                const canSort = header.column.getCanSort();
                const sorted = header.column.getIsSorted();
                const isNumeric =
                  header.column.columnDef.meta !== undefined &&
                  (header.column.columnDef.meta as { numeric?: boolean }).numeric === true;
                return (
                  <th
                    key={header.id}
                    className="border-b border-hairline bg-panel py-1.5 pr-2 font-normal select-none"
                  >
                    {canSort ? (
                      <button
                        type="button"
                        onClick={header.column.getToggleSortingHandler()}
                        className={cn(
                          "inline-flex items-center gap-1 rounded px-0.5 py-0.5 text-left transition-colors hover:text-ink-primary",
                          isNumeric && "font-data",
                          sorted !== false && "font-medium text-accent",
                        )}
                      >
                        {flexRender(header.column.columnDef.header, header.getContext())}
                        <span className="text-[9px] opacity-75" aria-hidden>
                          {sorted === "asc" ? "▲" : sorted === "desc" ? "▼" : "⇅"}
                        </span>
                      </button>
                    ) : isNumeric ? (
                      <span className="font-data">
                        {flexRender(header.column.columnDef.header, header.getContext())}
                      </span>
                    ) : (
                      flexRender(header.column.columnDef.header, header.getContext())
                    )}
                  </th>
                );
              })}
            </tr>
          ))}
        </thead>
        <tbody className="font-data">
          {rows.map((row) => (
            <tr
              key={row.id}
              data-testid={`data-row-${row.id}`}
              className={cn(
                "border-t border-hairline transition-colors",
                row.getIsSelected() ? "bg-accent-tint" : "hover:bg-canvas",
                rowClassName?.(row.original),
              )}
              onClick={(event) => {
                onRowClick?.(row.original, event);
                if (!enableRowSelection) {
                  return;
                }
                if (event.shiftKey) {
                  const next = { ...rowSelection };
                  next[row.id] = true;
                  onRowSelectionChange?.(next);
                } else {
                  onRowSelectionChange?.({ [row.id]: !row.getIsSelected() });
                }
              }}
              onMouseEnter={() => onRowHover?.(row.original)}
              onMouseLeave={() => onRowHover?.(null)}
            >
              {row.getVisibleCells().map((cell) => (
                <td key={cell.id} className="py-1 pr-2">
                  {flexRender(cell.column.columnDef.cell, cell.getContext())}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
        {footer !== undefined ? (
          <tfoot className="sticky bottom-0 z-10 border-t border-hairline bg-panel font-data text-[11px] text-ink-secondary">
            <tr>
              <td
                colSpan={Math.max(1, table.getVisibleLeafColumns().length)}
                className="border-t border-hairline bg-panel py-1 pr-2"
              >
                {footer}
              </td>
            </tr>
          </tfoot>
        ) : null}
      </table>
    </div>
  );
}
