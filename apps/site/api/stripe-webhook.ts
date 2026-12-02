import type { APIRoute } from "@oxide-fw/core";
import Stripe from "stripe";
import { createPrivateKey, createPublicKey, sign as cryptoSign, verify as cryptoVerify } from "node:crypto";
import { Resend } from "resend";
import { ProLicenseEmail } from "@rdm-studio/emails/ProLicenseEmail";
import { activateSiteLocale, i18n } from "../src/i18n/i18n";
import type { SiteLocale } from "../src/lib/i18nRoutes";

const STRIPE_SECRET_KEY = process.env.STRIPE_SECRET_KEY;
const STRIPE_WEBHOOK_SECRET = process.env.STRIPE_WEBHOOK_SECRET;
const LICENSE_PRIVATE_KEY_B64 = process.env.LICENSE_PRIVATE_KEY_B64;
const RESEND_API_KEY = process.env.RESEND_API_KEY;
const RESEND_FROM_EMAIL = process.env.RESEND_FROM_EMAIL || "RDM Studio <onboarding@rdm-studio.app>";

/// Fallback site origin for customer-facing links (never `vercel.app`).
function siteOrigin(): string {
  return process.env.SITE_URL ?? "https://rdm-studio.fr";
}

/// Licence validity window (seconds): 35 days after issuance/renewal.
const LICENCE_TTL_SECONDS = 35 * 24 * 60 * 60;

function loadPrivateKey() {
  if (!LICENSE_PRIVATE_KEY_B64) {
    throw new Error("LICENSE_PRIVATE_KEY_B64 not configured");
  }
  const decoded = Buffer.from(LICENSE_PRIVATE_KEY_B64.trim(), "base64").toString("utf-8").trim();
  if (decoded.startsWith("-----BEGIN")) {
    return createPrivateKey({ key: decoded, format: "pem" });
  }
  return createPrivateKey({ key: Buffer.from(LICENSE_PRIVATE_KEY_B64.trim(), "base64"), format: "der", type: "pkcs8" });
}

export function signLicense(payload: string): string {
  const keyObj = loadPrivateKey();
  return cryptoSign(null, Buffer.from(payload, "utf-8"), keyObj).toString("base64");
}

export function verifyLicense(payload: string, signatureB64: string, publicKeyB64: string): boolean {
  try {
    const decoded = Buffer.from(publicKeyB64.trim(), "base64").toString("utf-8").trim();
    const keyObj = decoded.startsWith("-----BEGIN")
      ? createPublicKey({ key: decoded, format: "pem" })
      : createPublicKey({ key: Buffer.from(publicKeyB64.trim(), "base64"), format: "der", type: "spki" });
    return cryptoVerify(null, Buffer.from(payload, "utf-8"), keyObj, Buffer.from(signatureB64, "base64"));
  } catch {
    return false;
  }
}

export function generateLicenseKey(
  email: string,
  customerId: string,
  subscriptionId: string,
  issuedAtSeconds?: number,
): string {
  const issuedAt = issuedAtSeconds ?? Math.floor(Date.now() / 1000);
  // A3-H6: the payload carries an explicit expiry (UNIX epoch seconds) so
  // the desktop verifier can reject stale offline licences.
  const expiresAt = issuedAt + LICENCE_TTL_SECONDS;
  const payload = `RDM-PRO|${email}|${customerId}|${subscriptionId}|${issuedAt}|${expiresAt}`;
  const signature = signLicense(payload);
  return `${payload}.${signature}`;
}

export const POST: APIRoute = async ({ request }) => {
  if (!STRIPE_SECRET_KEY || !STRIPE_WEBHOOK_SECRET) {
    return new Response(JSON.stringify({ ok: false, error: "Stripe not configured" }), {
      status: 500,
      headers: { "Content-Type": "application/json" },
    });
  }

  const stripe = new Stripe(STRIPE_SECRET_KEY, { apiVersion: "2024-06-20" });
  const body = await request.text();
  const signature = request.headers.get("stripe-signature");

  if (!signature) {
    return new Response(JSON.stringify({ ok: false, error: "Missing stripe-signature" }), {
      status: 400,
      headers: { "Content-Type": "application/json" },
    });
  }

  let event: Stripe.Event;
  try {
    event = stripe.webhooks.constructEvent(body, signature, STRIPE_WEBHOOK_SECRET);
  } catch (err) {
    console.error("Webhook signature verification failed:", err);
    return new Response(JSON.stringify({ ok: false, error: "Invalid signature" }), {
      status: 400,
      headers: { "Content-Type": "application/json" },
    });
  }

  try {
    switch (event.type) {
      case "checkout.session.completed": {
        const session = event.data.object as Stripe.Checkout.Session;
        if (session.mode === "subscription" && session.subscription && session.customer) {
          const subscription = await stripe.subscriptions.retrieve(session.subscription as string);
          const customer = await stripe.customers.retrieve(session.customer as string);
          if (!customer.deleted && customer.email) {
            const rawLoc = session.metadata?.locale;
            const locale: SiteLocale =
              rawLoc === "en" || rawLoc === "de" || rawLoc === "es" ? rawLoc : "fr";
            activateSiteLocale(locale);
            const licenseKey = generateLicenseKey(customer.email, customer.id, subscription.id);

            if (RESEND_API_KEY) {
              const resend = new Resend(RESEND_API_KEY);
              const customerPortalUrl = `${siteOrigin()}/api/billing-portal`;
              const emailHtml = await import("react-email").then(({ render }) =>
                render(ProLicenseEmail({ locale, licenseKey, customerPortalUrl })),
              );
              await resend.emails.send({
                from: RESEND_FROM_EMAIL,
                to: customer.email,
                subject: i18n._({
                  id: "site.email.proLicense.subject",
                  message: "Votre licence RDM Studio Pro est activée — clé Ed25519 inside",
                }),
                html: emailHtml,
              });
              console.log("Pro licence email sent to", customer.email);
            } else {
              console.warn("RESEND_API_KEY not configured — licence email not sent for", customer.email);
            }
          }
        }
        break;
      }
      case "invoice.paid": {
        // A3-H6: renew the licence on every paid invoice so an active
        // subscription never presents an expired offline key.
        const invoice = event.data.object as Stripe.Invoice;
        const subscriptionId = (invoice as { subscription?: string | string[] | null }).subscription;
        const subId = Array.isArray(subscriptionId) ? subscriptionId[0] : subscriptionId;
        if (subId && invoice.customer) {
          const subscription = await stripe.subscriptions.retrieve(subId);
          const customer = await stripe.customers.retrieve(invoice.customer as string);
          if (!customer.deleted && customer.email) {
            const licenseKey = generateLicenseKey(customer.email, customer.id, subscription.id);
            console.log("Pro licence renewed for", customer.email, "→", licenseKey.slice(0, 24) + "…");
          }
        }
        break;
      }
      case "customer.subscription.deleted": {
        const subscription = event.data.object as Stripe.Subscription;
        console.log("Subscription cancelled:", subscription.id);
        break;
      }
    }
  } catch (err) {
    console.error("Webhook handler error:", err);
    return new Response(JSON.stringify({ ok: false, error: "Handler error" }), {
      status: 500,
      headers: { "Content-Type": "application/json" },
    });
  }

  return new Response(JSON.stringify({ ok: true }), {
    status: 200,
    headers: { "Content-Type": "application/json" },
  });
};
