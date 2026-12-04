import type { APIRoute } from "@oxide-fw/core";
import Stripe from "stripe";
import {
  createHmac,
  createPrivateKey,
  createPublicKey,
  sign as cryptoSign,
  verify as cryptoVerify,
} from "node:crypto";
import { Resend } from "resend";
import { ProLicenseEmail } from "@rdm-studio/emails/ProLicenseEmail";
import { activateSiteLocale, i18n } from "../src/i18n/i18n";
import type { SiteLocale } from "../src/lib/i18nRoutes";
import { BRAND, formatFromHeader } from "@rdm-studio/ui/brand";

const STRIPE_SECRET_KEY = process.env.STRIPE_SECRET_KEY;
const STRIPE_WEBHOOK_SECRET = process.env.STRIPE_WEBHOOK_SECRET;
const LICENSE_PRIVATE_KEY_B64 = process.env.LICENSE_PRIVATE_KEY_B64;
const RESEND_API_KEY = process.env.RESEND_API_KEY;
const RESEND_FROM_EMAIL = process.env.RESEND_FROM_EMAIL || formatFromHeader();

/// Fallback site origin for customer-facing links (never `vercel.app`).
function siteOrigin(): string {
  return process.env.SITE_URL ?? `https://${BRAND.domain}`;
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
  return createPrivateKey({
    key: Buffer.from(LICENSE_PRIVATE_KEY_B64.trim(), "base64"),
    format: "der",
    type: "pkcs8",
  });
}

export function signLicense(payload: string): string {
  const keyObj = loadPrivateKey();
  return cryptoSign(null, Buffer.from(payload, "utf-8"), keyObj).toString("base64");
}

export function verifyLicense(
  payload: string,
  signatureB64: string,
  publicKeyB64: string,
): boolean {
  try {
    const decoded = Buffer.from(publicKeyB64.trim(), "base64").toString("utf-8").trim();
    const keyObj = decoded.startsWith("-----BEGIN")
      ? createPublicKey({ key: decoded, format: "pem" })
      : createPublicKey({
          key: Buffer.from(publicKeyB64.trim(), "base64"),
          format: "der",
          type: "spki",
        });
    return cryptoVerify(
      null,
      Buffer.from(payload, "utf-8"),
      keyObj,
      Buffer.from(signatureB64, "base64"),
    );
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
  // Canonical `RDM-LIC2` licence key (the sole supported format — the legacy
  // `RDM-PRO|…` pipe key was removed). The wire layout is exactly
  // `rdm-desktop-core::license::sign_licence`: `RDM-LIC2` magic + 64-byte
  // Ed25519 signature over the canonical JSON payload. The Stripe customer +
  // subscription ids are retained by the calling site for the portal token +
  // email; the licence key itself carries plan + dates (not Stripe ids).
  const payload = {
    plan: "pro",
    extra_features: [],
    issued_at: issuedAt,
    expires_at: expiresAt,
    seats: 1,
    firm_name: email,
    grace_period_days: 7,
    machine_hash: null,
  };
  const payloadBytes = Buffer.from(JSON.stringify(payload), "utf-8");
  const signature = cryptoSign(null, payloadBytes, loadPrivateKey());
  const magic = Buffer.from("RDM-LIC2", "utf-8");
  const binary = Buffer.concat([magic, signature, payloadBytes]);
  void customerId;
  void subscriptionId;
  return binary.toString("base64");
}

function mintPortalToken(customerId: string): string | null {
  const secret = process.env.LICENSE_SIGNING_SECRET || process.env.STRIPE_WEBHOOK_SECRET || null;
  if (!secret) return null;
  const body = Buffer.from(
    JSON.stringify({
      customer: customerId,
      exp: Math.floor(Date.now() / 1000) + LICENCE_TTL_SECONDS,
    }),
    "utf8",
  ).toString("base64url");
  const sig = createHmac("sha256", secret).update(body, "utf8").digest("hex");
  return `${body}.${sig}`;
}

async function deliverProLicenseEmail(
  email: string,
  customerId: string,
  licenseKey: string,
  rawLoc?: string | null,
): Promise<void> {
  if (!RESEND_API_KEY) {
    console.warn("RESEND_API_KEY not configured — licence email not sent for", email);
    return;
  }
  const locale: SiteLocale = rawLoc === "en" || rawLoc === "de" || rawLoc === "es" ? rawLoc : "fr";
  activateSiteLocale(locale);
  const token = mintPortalToken(customerId);
  const customerPortalUrl = token
    ? `${siteOrigin()}/api/billing-portal?token=${encodeURIComponent(token)}`
    : `${siteOrigin()}/api/billing-portal`;
  const resend = new Resend(RESEND_API_KEY);
  const { render } = await import("@rdm-studio/emails");
  const emailHtml = (await render(ProLicenseEmail({ locale, licenseKey, customerPortalUrl }))).html;
  await resend.emails.send({
    from: RESEND_FROM_EMAIL,
    to: email,
    subject: i18n._({
      id: "site.email.proLicense.subject",
      message: `Votre licence ${BRAND.name} Pro est activée — clé Ed25519 inside`,
    }),
    html: emailHtml,
  });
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
            const licenseKey = generateLicenseKey(customer.email, customer.id, subscription.id);
            await deliverProLicenseEmail(
              customer.email,
              customer.id,
              licenseKey,
              session.metadata?.locale,
            );
            console.log("Pro licence email processed for", customer.email);
          }
        }
        break;
      }
      case "invoice.paid": {
        // A3-H6: renew the licence on every paid invoice so an active
        // subscription never presents an expired offline key.
        const invoice = event.data.object as Stripe.Invoice;
        const subscriptionId = (invoice as { subscription?: string | string[] | null })
          .subscription;
        const subId = Array.isArray(subscriptionId) ? subscriptionId[0] : subscriptionId;
        if (subId && invoice.customer) {
          const subscription = await stripe.subscriptions.retrieve(subId);
          const customer = await stripe.customers.retrieve(invoice.customer as string);
          if (
            !customer.deleted &&
            customer.email &&
            invoice.billing_reason !== "subscription_create"
          ) {
            const licenseKey = generateLicenseKey(customer.email, customer.id, subscription.id);
            await deliverProLicenseEmail(
              customer.email,
              customer.id,
              licenseKey,
              subscription.metadata?.locale,
            );
            console.log("Pro licence renewed & emailed for", customer.email);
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
