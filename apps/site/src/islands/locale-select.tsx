import { useEffect, useRef, useState } from "react";
import { Check, ChevronDown, Globe } from "lucide-react";
import { SITE_LOCALES, type SiteLocale } from "@rdm-studio/ui/deeplinks";
import { localeFromPath, pairedRoute } from "../lib/i18nRoutes";
import { trackLocaleSwitched } from "../lib/productTelemetry";

const LOCALE_META: Record<SiteLocale, { code: string; native: string }> = {
  fr: { code: "FR", native: "Français" },
  en: { code: "EN", native: "English" },
  de: { code: "DE", native: "Deutsch" },
  es: { code: "ES", native: "Español" },
};

export interface LocaleSelectProps {
  locale: SiteLocale;
  currentPath: string;
  ariaLabel: string;
}

export default function LocaleSelectIsland({
  locale,
  currentPath,
  ariaLabel,
}: LocaleSelectProps): React.ReactElement {
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  const effectiveLocale =
    typeof window !== "undefined" ? localeFromPath(window.location.pathname) : locale;
  const active = LOCALE_META[effectiveLocale];

  return (
    <div ref={rootRef} className="relative" data-testid="locale-switcher">
      <button
        type="button"
        aria-label={`${LOCALE_META[locale].code} · ${ariaLabel}`}
        aria-expanded={open}
        aria-haspopup="listbox"
        onClick={() => setOpen((v) => !v)}
        className="flex h-8 items-center gap-1.5 rounded-sm border border-hairline bg-panel px-2 text-[12px] font-medium text-ink-secondary hover:bg-panel-subtle hover:text-ink-primary"
      >
        <Globe size={13} strokeWidth={1.6} className="text-ink-muted" aria-hidden />
        <span className="font-data text-[11px] font-semibold text-ink-primary">{active.code}</span>
        <ChevronDown
          size={12}
          strokeWidth={1.75}
          className={
            open
              ? "rotate-180 text-ink-muted transition-transform"
              : "text-ink-muted transition-transform"
          }
          aria-hidden
        />
      </button>

      {open && (
        <div
          role="listbox"
          aria-label={ariaLabel}
          className="absolute right-0 top-full z-50 mt-1.5 w-40 rounded-md border border-hairline bg-panel p-1 shadow-md"
        >
          {SITE_LOCALES.map((code) => {
            const meta = LOCALE_META[code];
            const isActive = code === effectiveLocale;
            const href = pairedRoute(
              typeof window !== "undefined" ? window.location.pathname : currentPath,
              code,
            );
            return (
              <a
                key={code}
                href={href}
                role="option"
                aria-selected={isActive}
                onClick={(e) => {
                  setOpen(false);
                  if (!isActive) {
                    e.preventDefault();
                    void trackLocaleSwitched(locale, code);
                    window.location.assign(href);
                  }
                }}
                className={
                  isActive
                    ? "flex items-center justify-between rounded-sm bg-accent-tint px-2 py-1.5 text-[12px] font-medium text-accent"
                    : "flex items-center justify-between rounded-sm px-2 py-1.5 text-[12px] text-ink-secondary hover:bg-panel-subtle hover:text-ink-primary"
                }
              >
                <span className="flex items-center gap-2">
                  <span className="font-data w-5 text-[11px] font-semibold uppercase">
                    {meta.code}
                  </span>
                  <span>{meta.native}</span>
                </span>
                {isActive && (
                  <Check size={13} strokeWidth={2} className="text-accent" aria-hidden />
                )}
              </a>
            );
          })}
        </div>
      )}
    </div>
  );
}
