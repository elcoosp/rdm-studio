import type { APIRoute } from "@oxide-fw/core";
import { Resend } from "resend";
import { StarterKitEmail, templateHint } from "@rdm-studio/emails/StarterKitEmail";
import { BetSampleNoteEmail } from "@rdm-studio/emails/BetSampleNoteEmail";
import { ProductDiscoveryEmail } from "@rdm-studio/emails/ProductDiscoveryEmail";
import { activateSiteLocale, i18n } from "../src/i18n/i18n";
import type { SiteLocale } from "../src/lib/i18nRoutes";
import { BRAND, BRAND_URLS, formatFromHeader } from "@rdm-studio/ui/brand";

const STARTER_BUNDLE = {
  kit: `${BRAND.name} Eurocode Starter Pack v2.7.0`,
  standards: [
    "EN 1990",
    "EN 1991-1-1 / 1-3 / 1-4",
    "EN 1993-1-1 / 1-8",
    "EN 1995-1-1",
    "EN 1997-1",
    "EN 1998-1",
  ],
  templates: [
    {
      slug: "portal-frame",
      name: "Portique industriel IPE 300 — ELU / ELS / Flambement",
      norm: "EN 1993-1-1 §6.3",
      project: {
        schema_version: "1.0",
        name: "Portique industriel 18 m (EC3)",
        structure: {
          nodes: [
            { id: 1, x: 0, y: 0, z: 0 },
            { id: 2, x: 0, y: 0, z: 6 },
            { id: 3, x: 18, y: 0, z: 6 },
            { id: 4, x: 18, y: 0, z: 0 },
          ],
          beams: [
            { id: 1, n1: 1, n2: 2, section_id: "HEA 200", material_id: "S235JR" },
            { id: 2, n1: 2, n2: 3, section_id: "IPE 300", material_id: "S235JR" },
            { id: 3, n1: 3, n2: 4, section_id: "HEA 200", material_id: "S235JR" },
          ],
          supports: [
            { node_id: 1, ux: true, uy: true, uz: true, rx: true, ry: true, rz: true },
            { node_id: 4, ux: true, uy: true, uz: true, rx: true, ry: true, rz: true },
          ],
          loads: [
            { kind: "Distributed", beam_id: 2, case: "G", qx: 0, qy: 0, qz: -6000 },
            { kind: "Distributed", beam_id: 2, case: "Q", qx: 0, qy: 0, qz: -9000 },
          ],
          self_weight_enabled: true,
          national_annex: "FR",
        },
      },
    },
    {
      slug: "warren-truss",
      name: "Treillis Warren 12 m — Flèche & barres comprimées",
      norm: "EN 1993-1-1 §6.2",
      project: {
        schema_version: "1.0",
        name: "Treillis Warren 12 m (EC3)",
        structure: {
          nodes: [
            { id: 1, x: 0, y: 0, z: 0 },
            { id: 2, x: 4, y: 0, z: 0 },
            { id: 3, x: 8, y: 0, z: 0 },
            { id: 4, x: 12, y: 0, z: 0 },
            { id: 5, x: 2, y: 0, z: 2 },
            { id: 6, x: 6, y: 0, z: 2 },
            { id: 7, x: 10, y: 0, z: 2 },
          ],
          beams: [
            { id: 1, n1: 1, n2: 2, section_id: "HEA 160", material_id: "S235JR" },
            { id: 2, n1: 2, n2: 3, section_id: "HEA 160", material_id: "S235JR" },
            { id: 3, n1: 3, n2: 4, section_id: "HEA 160", material_id: "S235JR" },
            { id: 4, n1: 5, n2: 6, section_id: "HEA 160", material_id: "S235JR" },
            { id: 5, n1: 6, n2: 7, section_id: "HEA 160", material_id: "S235JR" },
            { id: 6, n1: 1, n2: 5, section_id: "CHS 114.3x4", material_id: "S235JR" },
            { id: 7, n1: 5, n2: 2, section_id: "CHS 114.3x4", material_id: "S235JR" },
            { id: 8, n1: 2, n2: 6, section_id: "CHS 114.3x4", material_id: "S235JR" },
            { id: 9, n1: 6, n2: 3, section_id: "CHS 114.3x4", material_id: "S235JR" },
            { id: 10, n1: 3, n2: 7, section_id: "CHS 114.3x4", material_id: "S235JR" },
            { id: 11, n1: 7, n2: 4, section_id: "CHS 114.3x4", material_id: "S235JR" },
          ],
          supports: [
            { node_id: 1, ux: true, uy: true, uz: true, rx: true, ry: false, rz: true },
            { node_id: 4, ux: false, uy: true, uz: true, rx: true, ry: false, rz: true },
          ],
          loads: [
            { kind: "Nodal", node_id: 5, case: "Q", fx: 0, fy: 0, fz: -25000, mx: 0, my: 0, mz: 0 },
            { kind: "Nodal", node_id: 6, case: "Q", fx: 0, fy: 0, fz: -25000, mx: 0, my: 0, mz: 0 },
            { kind: "Nodal", node_id: 7, case: "Q", fx: 0, fy: 0, fz: -25000, mx: 0, my: 0, mz: 0 },
          ],
          self_weight_enabled: true,
          national_annex: "FR",
        },
      },
    },
    {
      slug: "continuous-beam",
      name: "Poutre continue 3 travées — Enveloppes & convoi LM1",
      norm: "EN 1991-2",
      project: {
        schema_version: "1.0",
        name: "Poutre continue 3x6 m (IPE 300)",
        structure: {
          nodes: [
            { id: 1, x: 0, y: 0, z: 0 },
            { id: 2, x: 6, y: 0, z: 0 },
            { id: 3, x: 12, y: 0, z: 0 },
            { id: 4, x: 18, y: 0, z: 0 },
          ],
          beams: [
            { id: 1, n1: 1, n2: 2, section_id: "IPE 300", material_id: "S235JR" },
            { id: 2, n1: 2, n2: 3, section_id: "IPE 300", material_id: "S235JR" },
            { id: 3, n1: 3, n2: 4, section_id: "IPE 300", material_id: "S235JR" },
          ],
          supports: [
            { node_id: 1, ux: true, uy: true, uz: true, rx: true, ry: false, rz: true },
            { node_id: 2, ux: false, uy: true, uz: true, rx: true, ry: false, rz: true },
            { node_id: 3, ux: false, uy: true, uz: true, rx: true, ry: false, rz: true },
            { node_id: 4, ux: false, uy: true, uz: true, rx: true, ry: false, rz: true },
          ],
          loads: [
            { kind: "Distributed", beam_id: 1, case: "Q", qx: 0, qy: 0, qz: -12000 },
            { kind: "Distributed", beam_id: 2, case: "Q", qx: 0, qy: 0, qz: -12000 },
            { kind: "Distributed", beam_id: 3, case: "Q", qx: 0, qy: 0, qz: -12000 },
          ],
          self_weight_enabled: true,
          national_annex: "FR",
        },
      },
    },
    {
      slug: "cantilever",
      name: "Console encastrée — Déversement & contrôle flèche L/250",
      norm: "EN 1993-1-1 §6.3.2",
      project: {
        schema_version: "1.0",
        name: "Console encastree 4 m (HEA 200)",
        structure: {
          nodes: [
            { id: 1, x: 0, y: 0, z: 0 },
            { id: 2, x: 4, y: 0, z: 0 },
          ],
          beams: [{ id: 1, n1: 1, n2: 2, section_id: "HEA 200", material_id: "S355JR" }],
          supports: [{ node_id: 1, ux: true, uy: true, uz: true, rx: true, ry: true, rz: true }],
          loads: [
            { kind: "Nodal", node_id: 2, case: "Q", fx: 0, fy: 0, fz: -18000, mx: 0, my: 0, mz: 0 },
          ],
          self_weight_enabled: true,
          national_annex: "FR",
        },
      },
    },
    {
      slug: "naval-cradle",
      name: "Berceau de levage naval — Combinaisons dynamiques",
      norm: "EN 1990 / EC3",
      project: {
        schema_version: "1.0",
        name: "Berceau de levage 2.4 m (IPE 200 S355)",
        structure: {
          nodes: [
            { id: 1, x: 0, y: 0, z: 0 },
            { id: 2, x: 1.2, y: 0, z: 0 },
            { id: 3, x: 2.4, y: 0, z: 0 },
          ],
          beams: [
            { id: 1, n1: 1, n2: 2, section_id: "IPE 200", material_id: "S355J2" },
            { id: 2, n1: 2, n2: 3, section_id: "IPE 200", material_id: "S355J2" },
          ],
          supports: [
            { node_id: 1, ux: true, uy: true, uz: true, rx: true, ry: false, rz: true },
            { node_id: 3, ux: false, uy: true, uz: true, rx: true, ry: false, rz: true },
          ],
          loads: [
            {
              kind: "Nodal",
              node_id: 2,
              case: "Q",
              fx: 0,
              fy: 23500,
              fz: -76500,
              mx: 0,
              my: 0,
              mz: 0,
            },
          ],
          self_weight_enabled: true,
          national_annex: "FR",
        },
      },
    },
  ],
};

function validatePayload(
  body: unknown,
): { ok: true; data: LeadPayload } | { ok: false; error: string } {
  if (!body || typeof body !== "object") return { ok: false, error: "Invalid JSON body" };
  const b = body as Record<string, unknown>;
  const email = typeof b.email === "string" ? b.email.trim() : "";
  const role = typeof b.role === "string" ? b.role : "";
  const orgType = typeof b.orgType === "string" ? b.orgType : "";
  const currentTool = typeof b.currentTool === "string" ? b.currentTool : "";
  const locale = typeof b.locale === "string" ? b.locale : "";
  const sourcePath = typeof b.sourcePath === "string" ? b.sourcePath : "";
  const referrer = typeof b.referrer === "string" ? b.referrer : "";

  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) return { ok: false, error: "Invalid email" };
  if (!["steel_ec3", "timber_ec5", "seismic_ec8", "shells_fem"].includes(role))
    return { ok: false, error: "Invalid role" };
  if (!["bet", "freelance", "contractor", "student_research"].includes(orgType))
    return { ok: false, error: "Invalid orgType" };
  if (
    !["none", "robot", "scia", "advance_design", "rfem", "rdm6_excel", "other"].includes(
      currentTool,
    )
  )
    return { ok: false, error: "Invalid currentTool" };
  if (!["fr", "en", "de", "es"].includes(locale)) return { ok: false, error: "Invalid locale" };

  return {
    ok: true,
    data: { email, role, orgType, currentTool, locale, sourcePath, referrer },
  };
}

type LeadPayload = {
  email: string;
  role: "steel_ec3" | "timber_ec5" | "seismic_ec8" | "shells_fem";
  orgType: "bet" | "freelance" | "contractor" | "student_research";
  currentTool: "none" | "robot" | "scia" | "advance_design" | "rfem" | "rdm6_excel" | "other";
  locale: SiteLocale;
  sourcePath: string;
  referrer: string;
};

const RESEND_API_KEY = process.env.RESEND_API_KEY;
const RESEND_FROM_EMAIL = process.env.RESEND_FROM_EMAIL || formatFromHeader();
const RESEND_AUDIENCE_ID = process.env.RESEND_AUDIENCE_ID;
const FOUNDER_NOTIFY_EMAIL = process.env.FOUNDER_NOTIFY_EMAIL;

function studioTemplateHref(template: string, lang: SiteLocale): string {
  const base = process.env.PUBLIC_APP_URL || BRAND_URLS.app;
  return `${base}/geometry?template=${template}&lang=${lang}`;
}

function brandingHref(lang: SiteLocale): string {
  const base = process.env.PUBLIC_APP_URL || BRAND_URLS.app;
  return `${base}/settings/branding?lang=${lang}`;
}

export const POST: APIRoute = async ({ request }) => {
  try {
    const body = await request.json();
    const validation = validatePayload(body);
    if (!validation.ok) {
      return new Response(JSON.stringify({ ok: false, error: validation.error }), {
        status: 400,
        headers: { "Content-Type": "application/json" },
      });
    }

    const { email, role, orgType, currentTool, locale, sourcePath, referrer } = validation.data;
    activateSiteLocale(locale);

    if (!RESEND_API_KEY) {
      return new Response(JSON.stringify({ ok: true, mode: "dry-run" }), {
        status: 200,
        headers: { "Content-Type": "application/json" },
      });
    }

    const resend = new Resend(RESEND_API_KEY);

    try {
      if (RESEND_AUDIENCE_ID) {
        await resend.contacts.create({
          email,
          audienceId: RESEND_AUDIENCE_ID,
          unsubscribed: false,
          firstName: email.split("@")[0],
          lastName: "",
        });
      }
    } catch {
      // Contact may already exist — try update
      if (RESEND_AUDIENCE_ID) {
        await resend.contacts
          .update({
            email,
            audienceId: RESEND_AUDIENCE_ID,
            firstName: email.split("@")[0],
          })
          .catch(() => undefined);
      }
    }

    const starterEmailHtml = await import("react-email").then(({ render }) =>
      render(
        StarterKitEmail({
          locale,
          role,
          studioTemplateUrl: studioTemplateHref(templateHint(role), locale),
        }),
      ),
    );

    await resend.emails.send({
      from: RESEND_FROM_EMAIL,
      to: email,
      subject: i18n._({
        id: "site.email.starterKit.subject",
        message: "Kit Eurocodes débloqué : aide-mémoire + 5 modèles .rdm",
      }),
      html: starterEmailHtml,
      attachments: [
        {
          filename: `${BRAND.slug}-eurocode-starter-kit.json`,
          content: Buffer.from(JSON.stringify(STARTER_BUNDLE, null, 2)),
        },
      ],
      headers: {
        "X-Entity-Ref-ID": `lead-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`,
      },
    });

    const j3 = new Date(Date.now() + 3 * 86400_000).toISOString();
    const j7 = new Date(Date.now() + 7 * 86400_000).toISOString();

    const betSampleHtml = await import("react-email").then(({ render }) =>
      render(BetSampleNoteEmail({ locale, brandingUrl: brandingHref(locale) })),
    );

    await resend.emails.send({
      from: RESEND_FROM_EMAIL,
      to: email,
      subject: i18n._({
        id: "site.email.betSample.subject",
        message: "Note de calcul prête pour contrôleur (Socotec / Apave) — démo branding BET",
      }),
      html: betSampleHtml,
      scheduledAt: j3,
      headers: {
        "X-Entity-Ref-ID": `lead-j3-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`,
      },
    });

    const productDiscoveryHtml = await import("react-email").then(({ render }) =>
      render(
        ProductDiscoveryEmail({ locale, replyTo: FOUNDER_NOTIFY_EMAIL || BRAND.founderEmail }),
      ),
    );

    await resend.emails.send({
      from: RESEND_FROM_EMAIL,
      to: email,
      subject: i18n._({
        id: "site.email.productDiscovery.subject",
        message: "Une question rapide sur votre quotidien d'ingénieur structure",
      }),
      html: productDiscoveryHtml,
      scheduledAt: j7,
      replyTo: FOUNDER_NOTIFY_EMAIL || BRAND.founderEmail,
      headers: {
        "X-Entity-Ref-ID": `lead-j7-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`,
      },
    });

    if (FOUNDER_NOTIFY_EMAIL && (orgType === "bet" || orgType === "freelance")) {
      const alertHtml = `
        <div style="font-family: system-ui; font-size: 14px; line-height: 1.5; color: #0f172a;">
          <p><strong>Nouveau lead qualifié</strong></p>
          <ul>
            <li>Email: ${email}</li>
            <li>Rôle: ${role}</li>
            <li>Profil: ${orgType}</li>
            <li>Outil actuel: ${currentTool}</li>
            <li>Locale: ${locale}</li>
            <li>Source: ${sourcePath}</li>
            <li>Referrer: ${referrer || "(direct)"}</li>
          </ul>
        </div>
      `;
      await resend.emails.send({
        from: RESEND_FROM_EMAIL,
        to: FOUNDER_NOTIFY_EMAIL,
        subject: `[${BRAND.name}] Lead qualifié — ${orgType} (${role})`,
        html: alertHtml,
      });
    }

    return new Response(JSON.stringify({ ok: true }), {
      status: 200,
      headers: { "Content-Type": "application/json" },
    });
  } catch (err) {
    console.error("lead-magnet error:", err);
    return new Response(JSON.stringify({ ok: false, error: "Internal server error" }), {
      status: 500,
      headers: { "Content-Type": "application/json" },
    });
  }
};
