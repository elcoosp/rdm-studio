import { BRAND_URLS } from "@rdm-studio/ui/brand";

const STORAGE_KEY = "rdm-utm-attribution";
const UTM_KEYS = [
  "utm_source",
  "utm_medium",
  "utm_campaign",
  "utm_term",
  "utm_content",
  "ref",
] as const;

export type UtmParams = Partial<Record<(typeof UTM_KEYS)[number], string>> & {
  landing_path?: string;
};

/** Capture UTM parameters from window.location.search on landing and persist in sessionStorage. */
export function captureUtmParams(): UtmParams {
  if (typeof window === "undefined") return {};
  try {
    const existingRaw = window.sessionStorage.getItem(STORAGE_KEY);
    const existing: UtmParams = existingRaw ? (JSON.parse(existingRaw) as UtmParams) : {};
    const params = new URLSearchParams(window.location.search);
    let found = false;
    const next: UtmParams = { ...existing };

    for (const key of UTM_KEYS) {
      const val = params.get(key)?.trim();
      if (val) {
        next[key] = val.slice(0, 120);
        found = true;
      }
    }
    if (found && !next.landing_path) {
      next.landing_path = window.location.pathname.slice(0, 160);
    }
    if (found) {
      window.sessionStorage.setItem(STORAGE_KEY, JSON.stringify(next));
    }
    return next;
  } catch {
    return {};
  }
}

/** Read persisted UTM attribution for the current browser session. */
export function getStoredUtms(): UtmParams {
  if (typeof window === "undefined") return {};
  try {
    const raw = window.sessionStorage.getItem(STORAGE_KEY);
    return raw ? (JSON.parse(raw) as UtmParams) : captureUtmParams();
  } catch {
    return {};
  }
}

/** Append persisted UTM params to an outbound Studio URL (without overwriting existing query params). */
export function appendUtmsToUrl(url: string): string {
  const utms = getStoredUtms();
  const entries = Object.entries(utms).filter(([, v]) => typeof v === "string" && v.length > 0);
  if (entries.length === 0) return url;
  try {
    const parsed = new URL(
      url,
      typeof window !== "undefined" ? window.location.origin : BRAND_URLS.app,
    );
    for (const [k, v] of entries) {
      if (!parsed.searchParams.has(k) && v) {
        parsed.searchParams.set(k, v);
      }
    }
    return parsed.toString();
  } catch {
    return url;
  }
}
