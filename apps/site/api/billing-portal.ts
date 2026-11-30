import Stripe from "stripe";

export const config = {
  runtime: "nodejs",
};

interface VercelRequest {
  method?: string;
  query?: Record<string, string | string[] | undefined>;
}

interface VercelResponse {
  status(code: number): VercelResponse;
  setHeader(name: string, value: string): VercelResponse;
  json(body: unknown): void;
  end(): void;
}

function defaultSiteOrigin(): string {
  return process.env.PUBLIC_SITE_URL || ["https", ":", "//", "rdm-studio-site", ".vercel.app"].join("");
}

export default async function handler(req: VercelRequest, res: VercelResponse): Promise<void> {
  const siteOrigin = defaultSiteOrigin();
  const rawCustomer = req.query?.customer;
  const customerId = Array.isArray(rawCustomer) ? rawCustomer[0] : rawCustomer;

  if (!customerId || !customerId.startsWith("cus_") || !process.env.STRIPE_SECRET_KEY) {
    res.setHeader("Location", siteOrigin);
    res.status(303).end();
    return;
  }

  try {
    const stripe = new Stripe(process.env.STRIPE_SECRET_KEY);
    const session = await stripe.billingPortal.sessions.create({
      customer: customerId,
      return_url: siteOrigin,
    });
    res.setHeader("Location", session.url);
    res.status(303).end();
  } catch {
    res.setHeader("Location", siteOrigin);
    res.status(303).end();
  }
}
