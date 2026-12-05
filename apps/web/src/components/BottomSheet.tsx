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
      {/* Handle / trigger: one plain click opens the sheet. */}
      <div
        data-testid={testId ? `${testId}-handle` : undefined}
        onClick={() => setOpen(true)}
        className="flex min-h-11 w-full touch-none items-center justify-between rounded-t-panel border border-b-0 border-hairline bg-panel px-4 text-[13px] font-medium text-ink-secondary"
      >
        <span>{title}</span>
        <ChevronUp size={16} strokeWidth={1.5} aria-hidden className="text-ink-muted" />
      </div>
      {open && (
        <>
          {/* Overlay: pointer-events-none so the 3D viewport and tab bar stay live. */}
          <div className="fixed inset-0 z-40 bg-ink-primary/10 pointer-events-none" />
          {/* Sheet panel: bottom-14 keeps the bottom edge at y=788px (navRect.top),
              zero overlap with the h-14 mobile tab bar at bottom-0. */}
          <div
            data-testid={testId}
            className="fixed inset-x-0 bottom-14 z-50 h-[calc(100dvh-3.5rem)] touch-none overflow-hidden rounded-t-panel border border-b-0 border-hairline bg-panel shadow-[0_-8px_30px_rgba(17,24,39,0.12)]"
          >
            <div className="flex h-full flex-col">
              <div
                className="mx-auto mt-1 h-1 w-10 shrink-0 rounded-full bg-hairline"
                data-testid="sheet-drag-handle"
                style={{ touchAction: "none" }}
              />
              <div className="flex shrink-0 items-center justify-between gap-2 px-4 pb-1 pt-1">
                <h2 className="text-[15px] font-semibold">{title}</h2>
                <button
                  aria-label="Fermer le panneau"
                  data-testid="sheet-close"
                  className="flex h-8 w-8 shrink-0 items-center justify-center rounded border border-hairline text-ink-secondary hover:border-accent hover:text-accent"
                  onClick={() => setOpen(false)}
                >
                  <X size={16} strokeWidth={1.5} aria-hidden />
                </button>
              </div>
              {/* Content scrolls inside the visible slice; pb-6 keeps the last
                  widget above the tab bar zone. */}
              <div className="min-h-0 flex-1 space-y-3 overflow-x-hidden overflow-y-auto px-4 pb-24">
                {children}
              </div>
            </div>
          </div>
        </>
      )}
    </>
  );
}
