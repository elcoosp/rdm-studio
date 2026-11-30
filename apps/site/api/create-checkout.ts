import type { APIRoute } from "@oxide-fw/core";
import Stripe from "stripe";

const STRIPE_SECRET_KEY = process.env.STRIPE_SECRET_KEY;
const STRIPE_PRICE_ID_BET_PRO = process.env.STRIPE_PRICE_ID_BET_PRO;
const SITE_URL = process.env.PUBLIC_SITE_URL || "https://rdm-studio-site.vercel.app";

export const POST: APIRoute = async ({ request }) => {
  try {
    const body = await request.json().catch(() => ({}));
    const locale = typeof body.locale === "string" && ["fr", "en", "de", "es"].includes(body.locale) ? body.locale : "fr";

    if (!STRIPE_SECRET_KEY || !STRIPE_PRICE_ID_BET_PRO) {
      return new Response(JSON.stringify({ url: null, fallback: true }), {
        status: 200,
        headers: { "Content-Type": "application/json" },
      });
    }

    const stripe = new Stripe(STRIPE_SECRET_KEY, { apiVersion: "2024-06-20" });

    const session = await stripe.checkout.sessions.create({
      mode: "subscription",
      line_items: [{ price: STRIPE_PRICE_ID_BET_PRO, quantity: 1 }],
      locale: locale as Stripe.Checkout.SessionCreateParams.Locale,
      success_url: `${SITE_URL}/${locale !== "fr" ? locale + "/" : ""}pro/success?session_id={CHECKOUT_SESSION_ID}`,
      cancel_url: `${SITE_URL}/${locale !== "fr" ? locale + "/" : ""}pricing`,
      metadata: { locale },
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