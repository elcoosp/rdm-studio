// packages/ui/src/brand.ts — Single source of truth for all customer-facing
// brand identity, domains, emails, bundle IDs and asset paths.
//
// The canonical data lives in the repository root `brand.config.json`
// (embedded here at module scope). Nothing in apps/web, apps/site,
// packages/emails, apps/docs or packages/ui may hardcode a brand name,
// domain, sender address or logo path — import `BRAND` (or one of the typed
// helpers below) instead. `scripts/sync-brand.mjs` propagates the config to
// the non-TS artifacts (Tauri manifest, index.html, robots/llms, brand-studio)
// and `scripts/check-brand.mjs` fails CI on any drift.

import brandConfigJson from "../../../brand.config.json" with { type: "json" };

/** Shape of the root `brand.config.json` manifest. */
export interface BrandConfig {
  /** Full customer-facing product name (e.g. used in headers, PDFs, emails). */
  name: string;
  /** Short name used in compact UI surfaces (PWA short_name, mobile header). */
  shortName: string;
  /** URL-safe slug used for derived host names and asset file stems. */
  slug: string;
  /** Desktop bundle identifier (Tauri `identifier`, app-data directory). */
  bundleId: string;
  /** Publisher of record for installers and store listings. */
  publisher: string;
  /** Legal copyright holder rendered in installer/About screens. */
  copyrightHolder: string;
  /** Copyright year for installer/About screens. */
  copyrightYear: string;
  /** Marketing site apex domain (fr). */
  domain: string;
  /** Application apex domain (app). */
  appDomain: string;
  /** Application deployment URL (overridable per environment). */
  appUrl: string;
  /** Marketing site deployment URL (overridable per environment). */
  siteUrl: string;
  /** Documentation deployment URL (overridable per environment). */
  docsUrl: string;
  /** Anonymous audience analytics origin (Umami). */
  analyticsUrl: string;
  /** GitHub repository slug (`owner/repo`). */
  githubRepo: string;
  /** Support inbox shown in help/legal surfaces. */
  supportEmail: string;
  /** Transactional sender address (Resend verified domain). */
  senderEmail: string;
  /** Founder contact used as reply-to on discovery emails. */
  founderEmail: string;
  /** Public logo asset path served from every app's `/public` root. */
  logoPath: string;
  /** Canonical project file extension. */
  projectExtension: string;
  /** Encrypted project file extension. */
  encryptedExtension: string;
  /** Pro license key prefix (e.g. `RDM-PRO-…`). */
  licensePrefix: string;
}

/** The resolved brand manifest (compile-time JSON import of `brand.config.json`). */
export const BRAND = brandConfigJson satisfies BrandConfig;

export type Brand = typeof BRAND;

/**
 * Runtime white-label overrides for B2B firm/partner branding ("Branding
 * Bureau d'Études" tier). Everything is optional: absent fields fall back to
 * the canonical `BRAND` identity, so a tenant config can override as little
 * as the firm name on a calculation note.
 */
export interface TenantBranding {
  /** Firm name replacing the platform name on customer-facing deliverables. */
  firmName?: string;
  /** Inline SVG logo markup for the tenant (rendered in-app, notes, reports). */
  logoSvg?: string;
  /** Data-URI logo (png/jpeg) for contexts that cannot inline SVG (PDF, email). */
  logoDataUrl?: string;
  /** Accent hex overriding the Deep Cobalt `#1D4ED8` for tenant theming. */
  accentHex?: string;
  /** Legal footer line replacing the default platform credit on exports. */
  legalFooter?: string;
  /** Hide the platform credit watermark entirely (full white-label). */
  hidePlatformCredit?: boolean;
}

/** Resolve the effective display name for a (possibly white-labeled) tenant. */
export function brandDisplayName(tenant?: TenantBranding | null): string {
  return tenant?.firmName ?? BRAND.name;
}

/** Resolve the effective accent hex for a tenant (`#1D4ED8` default). */
export function brandAccentHex(tenant?: TenantBranding | null): string {
  return tenant?.accentHex ?? "#1D4ED8";
}

/** Resolve the effective legal footer line for a tenant. */
export function brandLegalFooter(
  tenant: TenantBranding | null | undefined,
  fallback: string,
): string {
  if (tenant?.legalFooter) return tenant.legalFooter;
  if (tenant?.hidePlatformCredit) return "";
  return fallback;
}

/**
 * Build an RFC 5322 `From` header value from the canonical sender identity
 * (`publisher <senderEmail>` by default).
 */
export function formatFromHeader(overrides?: { name?: string; email?: string }): string {
  const name = overrides?.name ?? BRAND.publisher;
  const email = overrides?.email ?? BRAND.senderEmail;
  return `${name} <${email}>`;
}

const UTM_KEYS = ["utm_source", "utm_medium", "utm_campaign", "utm_content", "utm_term"] as const;

export interface UtmParams {
  utmSource: string;
  utmMedium: string;
  utmCampaign?: string;
  utmContent?: string;
  utmTerm?: string;
}

/**
 * Append deterministic `utm_*` query parameters to a URL (idempotent: existing
 * params win over the provided ones so stored UTMs are never clobbered).
 */
export function buildUtmUrl(baseUrl: string, utms: UtmParams): string {
  const url = new URL(baseUrl);
  const mapping: Record<keyof UtmParams, (typeof UTM_KEYS)[number]> = {
    utmSource: "utm_source",
    utmMedium: "utm_medium",
    utmCampaign: "utm_campaign",
    utmContent: "utm_content",
    utmTerm: "utm_term",
  };
  for (const paramKey of Object.keys(mapping) as Array<keyof UtmParams>) {
    const queryKey = mapping[paramKey];
    const value = utms[paramKey];
    if (queryKey && value && !url.searchParams.has(queryKey)) {
      url.searchParams.set(queryKey, value);
    }
  }
  return url.toString();
}

/**
 * Deployment hosts derived from the brand slug. The three apps are deployed
 * as separate Vercel projects; `brand.config.json` carries the apex/custom
 * domains (`domain`, `appDomain`) and the per-env overrides come from
 * `PUBLIC_*` env vars in each app.
 */
export const BRAND_HOSTS = {
  site: `${BRAND.slug}-site.vercel.app`,
  app: `${BRAND.slug}-app.vercel.app`,
  docs: `${BRAND.slug}-docs.vercel.app`,
} as const;

/** Derived deployment URLs matching `BRAND_HOSTS`. */
export const BRAND_URLS = {
  site: `https://${BRAND_HOSTS.site}`,
  app: `https://${BRAND_HOSTS.app}`,
  docs: `https://${BRAND_HOSTS.docs}`,
  analyticsScript: `https://umami.${new URL(BRAND.analyticsUrl).hostname}/umami.js`,
} as const;

/** GitHub repository URL built from `BRAND.githubRepo`. */
export const BRAND_GITHUB_URL = `https://github.com/${BRAND.githubRepo}`;
