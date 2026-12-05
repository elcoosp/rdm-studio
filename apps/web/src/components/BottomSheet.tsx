import { useEffect, useState, type ReactNode } from "react";
import { ChevronUp, X } from "lucide-react";
import { useMediaQuery } from "@/hooks/useMediaQuery";

/**
 * Unified responsive inspector shell (v1.5.0, DESIGN.md §4):
 *
 * - **`md+` (≥ 768 px, including 860 px split-screen desktop windows):**
 *   the inspector renders as an inline LEFT-DOCKED `320px` `<aside>` —
 *   full height, hairline right border, zero drawer chrome, zero
 *   "Fermer" button. The mobile drawer no longer hijacks half-screen
 *   desktop windows (the old `(max-width: 1023px)` threshold forced a
 *   broken bottom sheet between 800–1023 px).
 * - **`< 768 px` (true phones, v2.0.1):** a non-blocking fixed-position
 *   panel — closed by default so the rendered `inspector-sheet-handle`
 *   trigger opens it with one plain click on both Chromium and Firefox.
 *   The panel sits at `bottom-14` (56px above the viewport bottom), ending
 *   exactly at `y = 788px` = the mobile tab bar's top edge, so sheet
 *   content never overlaps the h-14 tab bar.
 */
export function BottomSheet({
  title,
  children,
  testId,
}: {
  title: ReactNode;
  children: ReactNode;
  testId?: string;
}) {
  const isMobile = useMediaQuery("(max-width: 767px)");
  // v2.0.1: closed by default on phones — the handle click opens it.
  const [open, setOpen] = useState(false);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open]);

  if (!isMobile) {
    return (
      <aside
        data-testid={testId}
        className="h-full w-80 shrink-0 space-y-3 overflow-x-hidden overflow-y-auto border-r border-hairline bg-panel p-3"
      >
        <h2 className="text-[15px] font-semibold">{title}</h2>
        {children}
      </aside>
    );
  }
  return (
    <>
      {/* Handle / trigger: clean iOS/Swiss bottom-sheet bar above the h-14 tab bar. */}
      <button
        type="button"
        data-testid={testId ? `${testId}-handle` : undefined}
        onClick={() => setOpen(true)}
        className="relative z-20 flex w-full shrink-0 touch-none flex-col items-center rounded-t-2xl border-t border-hairline bg-panel px-4 pt-1.5 pb-2.5 text-left shadow-[0_-6px_18px_rgba(15,23,42,0.07)] transition-colors active:bg-panel-subtle"
      >
        <span
          className="mb-1.5 h-1 w-9 rounded-full bg-ink-muted/30"
          aria-hidden
        />
        <span className="flex w-full items-center justify-between gap-2 text-[13px] font-semibold text-ink-primary">
          <span className="truncate">{title}</span>
          <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-panel-subtle text-ink-secondary">
            <ChevronUp size={15} strokeWidth={1.75} aria-hidden />
          </span>
        </span>
      </button>
      {open && (
        <>
          {/* Tappable dimmed backdrop above the bottom tab bar */}
          <div
            aria-hidden
            onClick={() => setOpen(false)}
            className="fixed inset-x-0 top-0 bottom-14 z-40 bg-ink-primary/25 backdrop-blur-[1px]"
          />
          {/* Sheet panel: bottom-14 keeps the bottom edge flush above the h-14 mobile tab bar */}
          <div
            data-testid={testId}
            className="fixed inset-x-0 bottom-14 z-50 h-[82dvh] max-h-[calc(100dvh-3.5rem)] touch-none overflow-hidden rounded-t-2xl border-t border-hairline bg-panel shadow-[0_-12px_36px_rgba(15,23,42,0.18)]"
          >
            <div className="flex h-full flex-col">
              <div
                className="mx-auto mt-2 h-1 w-9 shrink-0 rounded-full bg-ink-muted/30"
                data-testid="sheet-drag-handle"
                style={{ touchAction: "none" }}
              />
              <div className="flex shrink-0 items-center justify-between gap-2 border-b border-hairline px-4 py-2.5">
                <h2 className="text-[15px] font-semibold text-ink-primary">{title}</h2>
                <button
                  type="button"
                  aria-label="Fermer le panneau"
                  data-testid="sheet-close"
                  className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-panel-subtle text-ink-secondary transition-colors hover:bg-accent-tint hover:text-accent"
                  onClick={() => setOpen(false)}
                >
                  <X size={16} strokeWidth={1.75} aria-hidden />
                </button>
              </div>
              {/* Content scrolls inside the visible slice */}
              <div className="min-h-0 flex-1 space-y-3 overflow-x-hidden overflow-y-auto px-4 pt-3 pb-10">
                {children}
              </div>
            </div>
          </div>
        </>
      )}
    </>
  );
}
