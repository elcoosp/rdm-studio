import { BRAND } from "@rdm-studio/ui/brand";
import Stripe from "stripe";
import { createHmac, timingSafeEqual } from "node:crypto";

export const config = {
  runtime: "nodejs",
};

interface VercelRequest {
  method?: string;
  headers?: Record<string, string | string[] | undefined>;
  query?: Record<string, string | string[] | undefined>;
}

interface VercelResponse {
  status(code: number): VercelResponse;
  setHeader(name: string, value: string): VercelResponse;
  json(body: unknown): void;
  end(): void;
}

const STRIPE_API_VERSION = "2024-06-20" as const;

function defaultSiteOrigin(): string {
  return process.env.PUBLIC_SITE_URL || `https://${BRAND.domain}`;
}

function signingSecret(): string | null {
  return process.env.LICENSE_SIGNING_SECRET || process.env.STRIPE_WEBHOOK_SECRET || null;
}

interface SessionClaims {
  customer: string;
  exp: number;
}

function hmacHex(payload: string, secret: string): string {
  return createHmac("sha256", secret).update(payload, "utf8").digest("hex");
}

function verifyToken(token: string, secret: string): SessionClaims | null {
  const dot = token.indexOf(".");
  if (dot <= 0 || dot === token.length - 1) return null;
  const body = token.slice(0, dot);
  const signature = token.slice(dot + 1);
  const expected = hmacHex(body, secret);
  // Constant-time signature comparison (guards against timing oracles).
  const a = Buffer.from(signature, "hex");
  const b = Buffer.from(expected, "hex");
  if (a.length !== b.length || !timingSafeEqual(a, b)) return null;
  let claims: SessionClaims;
  try {
    claims = JSON.parse(Buffer.from(body, "base64url").toString("utf8")) as SessionClaims;
  } catch {
    return null;
  }
  if (!claims || typeof claims.customer !== "string" || !claims.customer.startsWith("cus_")) {
    return null;
  }
  if (typeof claims.exp !== "number" || claims.exp <= Math.floor(Date.now() / 1000)) {
    return null;
  }
  return claims;
}

function bearerToken(req: VercelRequest): string | null {
  const raw = req.headers?.authorization ?? req.headers?.Authorization;
  const value = Array.isArray(raw) ? raw[0] : raw;
  if (typeof value !== "string") return null;
  const match = /^Bearer\s+(.+)$/i.exec(value.trim());
  return match ? match[1]!.trim() : null;
}

export default async function handler(req: VercelRequest, res: VercelResponse): Promise<void> {
  const siteOrigin = defaultSiteOrigin();
  const secret = signingSecret();
  const qTok = req.query?.token;
  const token =
    bearerToken(req) ??
    (typeof qTok === "string"
      ? qTok.trim()
      : Array.isArray(qTok)
        ? (qTok[0]?.trim() ?? null)
        : null);

  // A3-C3: the customer is derived ONLY from a verified HMAC token — the
  // raw `?customer=cus_...` query trust is removed (IDOR fix).
  const claims = secret && token ? verifyToken(token, secret) : null;
  if (!claims || !process.env.STRIPE_SECRET_KEY) {
    res.status(401).json({ ok: false, error: "unauthorized" });
    return;
  }

  try {
    const stripe = new Stripe(process.env.STRIPE_SECRET_KEY, { apiVersion: STRIPE_API_VERSION });
    const session = await stripe.billingPortal.sessions.create({
      customer: claims.customer,
      return_url: siteOrigin,
    });
    res.setHeader("Location", session.url);
    res.status(303).end();
  } catch {
    res.setHeader("Location", siteOrigin);
    res.status(303).end();
  }
}
