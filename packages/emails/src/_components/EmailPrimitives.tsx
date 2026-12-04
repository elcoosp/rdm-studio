import {
  Button,
  Column,
  Heading,
  Html,
  Row,
  Text,
} from "@hyper-elements/react";

/**
 * Swiss Metrology daylight tokens for email (DESIGN.md): #F8FAFC canvas,
 * #FFFFFF panel, 1px #E2E8F0 hairlines, #0F172A ink, #1D4ED8 Deep Cobalt
 * accent. Rendered as inline styles for email-client compatibility.
 */
export const EMAIL_TOKENS = {
  canvas: "#F8FAFC",
  panel: "#FFFFFF",
  hairline: "#E2E8F0",
  inkPrimary: "#0F172A",
  inkSecondary: "#475569",
  inkMuted: "#64748B",
  accent: "#1D4ED8",
  accentTint: "#EFF6FF",
  accentBorder: "#BFDBFE",
  fontSans: "-apple-system, BlinkMacSystemFont, Inter, Segoe UI, Roboto, sans-serif",
  fontMono: "ui-monospace, SFMono-Regular, JetBrains Mono, Menlo, Monaco, Consolas, monospace",
} as const;

/**
 * Inline SVG engineering glyph markup (verbatim port of the react-email
 * `<EmailSvgIcon>` JSX — Hyper Elements validates its own element tree and
 * rejects raw host markup, so the glyphs are embedded through the `Html`
 * escape hatch exactly as they were rendered before: 24×24 viewBox,
 * `stroke-width: 1.5`, `#0F172A` ink + `var(--color-accent)`-blue lines.
 */
function svgGlyph(innerMarkup: string, size: number): string {
  return (
    `<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" ` +
    `stroke="${EMAIL_TOKENS.inkPrimary}" stroke-width="1.5" stroke-linecap="round" ` +
    `stroke-linejoin="round" style="display:block" xmlns="http://www.w3.org/2000/svg" role="img" aria-hidden="true">` +
    `${innerMarkup}</svg>`
  );
}

export function EmailSvgIcon({
  innerMarkup,
  size = 20,
}: {
  innerMarkup: string;
  size?: number;
}): React.ReactElement {
  return <Html html={svgGlyph(innerMarkup, size)} />;
}

export function EmailTitle({ children }: { children: React.ReactNode }): React.ReactElement {
  return (
    <Heading
      level={1}
      style={{
        fontSize: "21px",
        fontWeight: 600,
        lineHeight: 1.32,
        letterSpacing: "-0.315px",
        color: EMAIL_TOKENS.inkPrimary,
      }}
    >
      {children}
    </Heading>
  );
}

export function EmailSectionHeading({ children }: { children: React.ReactNode }): React.ReactElement {
  return (
    <Heading
      level={2}
      style={{
        fontSize: "12px",
        fontWeight: 600,
        letterSpacing: "0.72px",
        textTransform: "uppercase",
        color: EMAIL_TOKENS.inkPrimary,
      }}
    >
      {children}
    </Heading>
  );
}

export function EmailBodyText({
  children,
  muted = false,
  strong = false,
}: {
  children: React.ReactNode;
  muted?: boolean;
  strong?: boolean;
}): React.ReactElement {
  return (
    <Text
      style={{
        fontSize: "13.5px",
        lineHeight: 1.6,
        fontWeight: strong ? 500 : 400,
        color: strong ? EMAIL_TOKENS.inkPrimary : muted ? EMAIL_TOKENS.inkMuted : EMAIL_TOKENS.inkSecondary,
      }}
    >
      {children}
    </Text>
  );
}

/** Card block (Hyper Elements: a `Column` with a background is a card). */
export function EmailCalloutCard({
  children,
  padding = "16px",
  gap = 10,
}: {
  children: React.ReactNode;
  padding?: string;
  gap?: number;
}): React.ReactElement {
  return (
    <Column
      style={{
        backgroundColor: EMAIL_TOKENS.canvas,
        border: { width: 1, style: "solid", color: EMAIL_TOKENS.hairline },
        borderRadius: "6px",
        padding,
        gap,
      }}
    >
      {children}
    </Column>
  );
}

export function EmailIconRow({
  icon,
  badgeText,
  children,
}: {
  icon?: React.ReactNode;
  badgeText?: string;
  children: React.ReactNode;
}): React.ReactElement {
  return (
    <Row style={{ gap: 10 }}>
      <Column style={{ width: badgeText ? "38px" : "30px", padding: "2px 0 0 0" }}>
        {badgeText ? (
          <Text
            style={{
              fontFamily: EMAIL_TOKENS.fontMono,
              fontSize: "11px",
              fontWeight: 600,
              color: EMAIL_TOKENS.accent,
              backgroundColor: EMAIL_TOKENS.accentTint,
              border: { width: 1, style: "solid", color: EMAIL_TOKENS.accentBorder },
              borderRadius: "4px",
              padding: "2px 6px",
            }}
          >
            {badgeText}
          </Text>
        ) : (
          icon
        )}
      </Column>
      <Column style={{ flex: 1 }}>
        <Text
          style={{
            fontSize: "12.5px",
            lineHeight: 1.55,
            color: EMAIL_TOKENS.inkSecondary,
          }}
        >
          {children}
        </Text>
      </Column>
    </Row>
  );
}

export function EmailCtaButton({
  href,
  children,
}: {
  href: string;
  children: React.ReactNode;
}): React.ReactElement {
  return (
    <Button
      href={href}
      style={{
        backgroundColor: EMAIL_TOKENS.accent,
        color: "#FFFFFF",
        fontWeight: 600,
        fontSize: "13px",
        padding: "11px 22px",
        borderRadius: "4px",
        textDecoration: "none",
        alignSelf: "center",
      }}
    >
      {children}
    </Button>
  );
}

export function EmailKeyBox({
  label,
  value,
  icon,
}: {
  label: string;
  value: string;
  icon: React.ReactNode;
}): React.ReactElement {
  return (
    <EmailCalloutCard gap={8}>
      <Row style={{ gap: 8 }}>
        <Column style={{ width: "28px", padding: "2px 0 0 0" }}>{icon}</Column>
        <Column style={{ flex: 1 }}>
          <Text
            style={{
              fontFamily: EMAIL_TOKENS.fontMono,
              fontSize: "11px",
              fontWeight: 600,
              letterSpacing: "0.55px",
              textTransform: "uppercase",
              color: EMAIL_TOKENS.inkSecondary,
            }}
          >
            {label}
          </Text>
        </Column>
      </Row>
      {/*
        The signed licence key is one long unbroken base64 blob: classic
        Outlook never soft-wraps it, so the code line keeps the explicit
        `word-break: break-all` the react-email `CodeInline` carried. The
        `text` prop gives the plain-text part the raw key verbatim.
      */}
      <Html
        html={
          `<div style="display:block;font-family:${EMAIL_TOKENS.fontMono};font-size:12px;` +
          `color:${EMAIL_TOKENS.inkPrimary};background-color:${EMAIL_TOKENS.panel};` +
          `border:1px solid ${EMAIL_TOKENS.hairline};border-radius:4px;padding:12px;` +
          `word-break:break-all;overflow-wrap:anywhere;-ms-word-break:break-all;">${value}</div>`
        }
        text={value}
      />
    </EmailCalloutCard>
  );
}

export type EngineeringGlyph =
  | "portal-frame"
  | "timber-beam"
  | "seismic-wave"
  | "shell-mesh"
  | "command-magnet"
  | "section-cut"
  | "report-doc"
  | "steel-joint"
  | "concrete-footing"
  | "load-takedown"
  | "beam-segment"
  | "support-fixed"
  | "brand-logo-mark"
  | "exec-summary-curve"
  | "sha256-fingerprint"
  | "modal-participation"
  | "docx-export";

/**
 * Verbatim inner-SVG markup of every engineering glyph (the exact paths from
 * the react-email implementation — `stroke={accent}` became
 * `stroke="${EMAIL_TOKENS.accent}"`, `stroke={inkPrimary}` stays default).
 */
const GLYPH_MARKUP: Record<EngineeringGlyph, string> = {
  "portal-frame":
    `<polyline points="5.5,17 5.5,6.5 18.5,6.5 18.5,17" stroke="${EMAIL_TOKENS.accent}"/>` +
    `<circle cx="5.5" cy="6.5" r="1.5" fill="${EMAIL_TOKENS.inkPrimary}"/>` +
    `<circle cx="18.5" cy="6.5" r="1.5" fill="${EMAIL_TOKENS.inkPrimary}"/>` +
    `<line x1="3" y1="17" x2="8" y2="17"/>` +
    `<polygon points="18.5,17 16,20.5 21,20.5"/>`,
  "timber-beam":
    `<rect x="6" y="4.5" width="12" height="15" rx="0.75"/>` +
    `<line x1="6" y1="8.25" x2="18" y2="8.25" stroke="${EMAIL_TOKENS.accent}"/>` +
    `<line x1="6" y1="12" x2="18" y2="12" stroke="${EMAIL_TOKENS.accent}"/>` +
    `<line x1="6" y1="15.75" x2="18" y2="15.75" stroke="${EMAIL_TOKENS.accent}"/>`,
  "seismic-wave":
    `<line x1="4" y1="8.5" x2="9" y2="8.5"/>` +
    `<line x1="3" y1="12" x2="8" y2="12"/>` +
    `<line x1="4" y1="15.5" x2="9" y2="15.5"/>` +
    `<line x1="10.5" y1="12" x2="20" y2="12" stroke="${EMAIL_TOKENS.accent}"/>` +
    `<polyline points="16.5,8.5 20,12 16.5,15.5" stroke="${EMAIL_TOKENS.accent}"/>`,
  "shell-mesh":
    `<rect x="5" y="5" width="14" height="14" rx="1"/>` +
    `<line x1="5" y1="12" x2="19" y2="12" stroke="${EMAIL_TOKENS.accent}"/>` +
    `<line x1="12" y1="5" x2="12" y2="19" stroke="${EMAIL_TOKENS.accent}"/>`,
  "command-magnet":
    `<path d="M7.5 4.5v5a4.5 4.5 0 0 0 9 0v-5"/>` +
    `<line x1="6.5" y1="7" x2="8.5" y2="7" stroke="${EMAIL_TOKENS.accent}"/>` +
    `<line x1="15.5" y1="7" x2="17.5" y2="7" stroke="${EMAIL_TOKENS.accent}"/>` +
    `<line x1="12" y1="16.5" x2="12" y2="20.5" stroke="${EMAIL_TOKENS.accent}"/>`,
  "section-cut":
    `<rect x="4" y="9" width="16" height="6" rx="0.75"/>` +
    `<line x1="12" y1="4.5" x2="12" y2="19.5" stroke="${EMAIL_TOKENS.accent}" stroke-dasharray="2.5 2.5"/>`,
  "report-doc":
    `<rect x="4" y="4" width="16" height="16" rx="2"/>` +
    `<line x1="8" y1="10" x2="16" y2="10" stroke="${EMAIL_TOKENS.accent}"/>` +
    `<line x1="8" y1="14" x2="14" y2="14" stroke="${EMAIL_TOKENS.accent}"/>` +
    `<line x1="8" y1="18" x2="12" y2="18" stroke="${EMAIL_TOKENS.accent}"/>`,
  "steel-joint":
    `<line x1="7.5" y1="4.5" x2="7.5" y2="19.5"/>` +
    `<line x1="10.5" y1="6" x2="10.5" y2="18" stroke="${EMAIL_TOKENS.accent}"/>` +
    `<line x1="10.5" y1="9" x2="19.5" y2="9"/>` +
    `<line x1="10.5" y1="15" x2="19.5" y2="15"/>`,
  "concrete-footing":
    `<rect x="6" y="4.5" width="12" height="15" rx="0.75"/>` +
    `<rect x="8.25" y="6.75" width="7.5" height="10.5" stroke="${EMAIL_TOKENS.accent}" stroke-dasharray="2 2"/>` +
    `<circle cx="9" cy="16.75" r="1.25" fill="${EMAIL_TOKENS.accent}" stroke="${EMAIL_TOKENS.accent}"/>` +
    `<circle cx="15" cy="16.75" r="1.25" fill="${EMAIL_TOKENS.accent}" stroke="${EMAIL_TOKENS.accent}"/>`,
  "load-takedown":
    `<polyline points="12,6 5.5,6 10,12 5.5,18 12,18"/>` +
    `<line x1="17" y1="6" x2="17" y2="18" stroke="${EMAIL_TOKENS.accent}"/>` +
    `<polyline points="14.5,15.5 17,18 19.5,15.5" stroke="${EMAIL_TOKENS.accent}"/>`,
  "beam-segment":
    `<circle cx="5.5" cy="17.5" r="2.25"/>` +
    `<circle cx="18.5" cy="6.5" r="2.25"/>` +
    `<line x1="7.2" y1="16.05" x2="16.8" y2="7.95" stroke="${EMAIL_TOKENS.accent}"/>`,
  "support-fixed":
    `<line x1="7" y1="5" x2="7" y2="19"/>` +
    `<line x1="7" y1="12" x2="19" y2="12" stroke="${EMAIL_TOKENS.accent}"/>` +
    `<line x1="4" y1="7" x2="7" y2="5"/>` +
    `<line x1="4" y1="11" x2="7" y2="9"/>` +
    `<line x1="4" y1="15" x2="7" y2="13"/>` +
    `<line x1="4" y1="19" x2="7" y2="17"/>`,
  "brand-logo-mark":
    `<rect x="4" y="4" width="16" height="16" rx="2"/>` +
    `<line x1="8" y1="10" x2="16" y2="10" stroke="${EMAIL_TOKENS.accent}"/>` +
    `<line x1="8" y1="14" x2="14" y2="14" stroke="${EMAIL_TOKENS.accent}"/>`,
  "exec-summary-curve":
    `<line x1="4.5" y1="8" x2="19.5" y2="8" stroke="${EMAIL_TOKENS.inkMuted}" stroke-dasharray="2 2"/>` +
    `<path d="M4.5 8Q12 18.5 19.5 8" stroke="${EMAIL_TOKENS.accent}"/>` +
    `<circle cx="4.5" cy="8" r="1.5" fill="${EMAIL_TOKENS.inkPrimary}"/>` +
    `<circle cx="19.5" cy="8" r="1.5" fill="${EMAIL_TOKENS.inkPrimary}"/>`,
  "sha256-fingerprint":
    `<polygon points="4,10 13,5 20,8 20,15 11,20 4,17"/>` +
    `<polyline points="4,10 11,13 20,8" stroke="${EMAIL_TOKENS.accent}"/>` +
    `<line x1="11" y1="13" x2="11" y2="20" stroke="${EMAIL_TOKENS.accent}"/>`,
  "modal-participation":
    `<line x1="4" y1="12" x2="20" y2="12" stroke="${EMAIL_TOKENS.inkMuted}" stroke-dasharray="2 2"/>` +
    `<path d="M4 12C6.5 5 9.5 5 12 12C14.5 19 17.5 19 20 12" stroke="${EMAIL_TOKENS.accent}"/>`,
  "docx-export":
    `<rect x="5" y="5" width="14" height="14" rx="1"/>` +
    `<line x1="5" y1="12" x2="19" y2="12" stroke="${EMAIL_TOKENS.accent}"/>` +
    `<line x1="12" y1="5" x2="12" y2="19" stroke="${EMAIL_TOKENS.accent}"/>`,
};

export function EmailEngineeringIcon({
  glyph,
  size = 18,
}: {
  glyph: EngineeringGlyph;
  size?: number;
}): React.ReactElement {
  return <EmailSvgIcon innerMarkup={GLYPH_MARKUP[glyph]} size={size} />;
}
