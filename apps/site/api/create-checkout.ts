import type { APIRoute } from "@oxide-fw/core";
import Stripe from "stripe";

const STRIPE_SECRET_KEY = process.env.STRIPE_SECRET_KEY;
// Open-Core Entitlements pricing: Pro (monthly/annual) + Team (monthly).
// STRIPE_PRICE_ID_BET_PRO is the legacy single-tier price, kept as a Pro
// monthly fallback so a partial env still resolves a checkout.
const STRIPE_PRICE_ID_PRO_MONTHLY =
  process.env.STRIPE_PRICE_ID_PRO_MONTHLY || process.env.STRIPE_PRICE_ID_BET_PRO;
const STRIPE_PRICE_ID_PRO_ANNUAL = process.env.STRIPE_PRICE_ID_PRO_ANNUAL;
const STRIPE_PRICE_ID_TEAM_MONTHLY = process.env.STRIPE_PRICE_ID_TEAM_MONTHLY;
const SITE_URL = process.env.PUBLIC_SITE_URL || "https://rdm-studio-site.vercel.app";

const ALLOWED_META_KEYS = [
  "utm_source",
  "utm_medium",
  "utm_campaign",
  "utm_term",
  "utm_content",
  "ref",
  "landing_path",
] as const;

function sanitizeUtmMetadata(raw: unknown): Record<string, string> {
  if (!raw || typeof raw !== "object") return {};
  const out: Record<string, string> = {};
  for (const key of ALLOWED_META_KEYS) {
    const val = (raw as Record<string, unknown>)[key];
    if (typeof val === "string" && val.trim().length > 0) {
      out[key] = val.trim().slice(0, 200);
    }
  }
  return out;
}

type Plan = "pro" | "team";
type Cycle = "monthly" | "annual";

/// Resolves the Stripe price id for a (plan, cycle) pair (`null` if unconfigured).
function resolvePriceId(plan: Plan, cycle: Cycle): string | null {
  if (plan === "team") return STRIPE_PRICE_ID_TEAM_MONTHLY || null;
  return cycle === "annual"
    ? STRIPE_PRICE_ID_PRO_ANNUAL || null
    : STRIPE_PRICE_ID_PRO_MONTHLY || null;
}

export const POST: APIRoute = async ({ request }) => {
  try {
    const body = await request.json().catch(() => ({}));
    const locale =
      typeof body.locale === "string" && ["fr", "en", "de", "es"].includes(body.locale)
        ? body.locale
        : "fr";
    const utmMeta = sanitizeUtmMetadata(body.utm);
    const plan: Plan = body.plan === "team" ? "team" : "pro";
    const cycle: Cycle = body.cycle === "annual" ? "annual" : "monthly";
    // Team seats floor at 3 (the included seat count); Pro is always 1 seat.
    const seats = plan === "team" ? Math.max(3, Math.floor(Number(body.seats)) || 3) : 1;
    const priceId = resolvePriceId(plan, cycle);

    if (!STRIPE_SECRET_KEY || !priceId) {
      return new Response(JSON.stringify({ url: null, fallback: true }), {
        status: 200,
        headers: { "Content-Type": "application/json" },
      });
    }

    const stripe = new Stripe(STRIPE_SECRET_KEY, { apiVersion: "2024-06-20" });
    const localePrefix = locale !== "fr" ? `/${locale}` : "";
    // The plan/cycle/seats travel in session + subscription metadata so the
    // webhook can mint the matching v2 licence key without a price lookup.
    const metadata = { locale, plan, cycle, seats: String(seats), ...utmMeta };

    const session = await stripe.checkout.sessions.create({
      mode: "subscription",
      line_items: [{ price: priceId, quantity: seats }],
      locale: locale as Stripe.Checkout.SessionCreateParams.Locale,
      success_url: `${SITE_URL}${localePrefix}/?checkout=success&session_id={CHECKOUT_SESSION_ID}`,
      cancel_url: `${SITE_URL}${localePrefix}/#tarifs`,
      metadata,
      subscription_data: { metadata },
      allow_promotion_codes: true,
      billing_address_collection: "required",
      customer_creation: "always",
    });

    return new Response(JSON.stringify({ url: session.url }), {
      status: 200,
      headers: { "Content-Type": "application/json" },
    });
  } catch (err) {
    console.error("create-checkout error:", err);
    return new Response(JSON.stringify({ url: null, fallback: true, error: "Stripe error" }), {
      status: 200,
      headers: { "Content-Type": "application/json" },
    });
  }
};
