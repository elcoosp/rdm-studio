import { Section, Row, Column, Heading, Text, Button, CodeInline } from "react-email";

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

export function EmailSvgIcon({
  children,
  size = 20,
}: {
  children: React.ReactNode;
  size?: number;
}): React.ReactElement {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke={EMAIL_TOKENS.inkPrimary}
      strokeWidth={1.5}
      strokeLinecap="round"
      strokeLinejoin="round"
      style={{ display: "block" }}
    >
      {children}
    </svg>
  );
}

export function EmailTitle({ children }: { children: React.ReactNode }): React.ReactElement {
  return (
    <Heading
      as="h1"
      style={{
        fontSize: "21px",
        fontWeight: 600,
        lineHeight: "1.32",
        letterSpacing: "-0.015em",
        color: EMAIL_TOKENS.inkPrimary,
        margin: "0 0 14px 0",
      }}
    >
      {children}
    </Heading>
  );
}

export function EmailSectionHeading({ children }: { children: React.ReactNode }): React.ReactElement {
  return (
    <Heading
      as="h2"
      style={{
        fontSize: "12px",
        fontWeight: 600,
        letterSpacing: "0.06em",
        textTransform: "uppercase",
        color: EMAIL_TOKENS.inkPrimary,
        margin: "0 0 12px 0",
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
  marginBottom = 14,
}: {
  children: React.ReactNode;
  muted?: boolean;
  strong?: boolean;
  marginBottom?: number;
}): React.ReactElement {
  return (
    <Text
      style={{
        fontSize: "13.5px",
        lineHeight: "1.6",
        fontWeight: strong ? 500 : 400,
        color: strong ? EMAIL_TOKENS.inkPrimary : muted ? EMAIL_TOKENS.inkMuted : EMAIL_TOKENS.inkSecondary,
        margin: `0 0 ${marginBottom}px 0`,
      }}
    >
      {children}
    </Text>
  );
}

export function EmailCalloutCard({
  children,
  padding = "16px",
  marginBottom = 16,
}: {
  children: React.ReactNode;
  padding?: string;
  marginBottom?: number;
}): React.ReactElement {
  return (
    <Section
      style={{
        backgroundColor: EMAIL_TOKENS.canvas,
        border: `1px solid ${EMAIL_TOKENS.hairline}`,
        borderRadius: "6px",
        padding,
        marginBottom: `${marginBottom}px`,
      }}
    >
      {children}
    </Section>
  );
}

export function EmailIconRow({
  icon,
  badgeText,
  children,
  isLast = false,
}: {
  icon?: React.ReactNode;
  badgeText?: string;
  children: React.ReactNode;
  isLast?: boolean;
}): React.ReactElement {
  return (
    <Row style={{ marginBottom: isLast ? "0px" : "10px" }}>
      <Column style={{ width: badgeText ? "38px" : "30px", verticalAlign: "top", paddingTop: "2px" }}>
        {badgeText ? (
          <Text
            style={{
              fontFamily: EMAIL_TOKENS.fontMono,
              fontSize: "11px",
              fontWeight: 600,
              color: EMAIL_TOKENS.accent,
              backgroundColor: EMAIL_TOKENS.accentTint,
              border: `1px solid ${EMAIL_TOKENS.accentBorder}`,
              borderRadius: "4px",
              padding: "2px 6px",
              margin: 0,
              display: "inline-block",
            }}
          >
            {badgeText}
          </Text>
        ) : (
          icon
        )}
      </Column>
      <Column style={{ verticalAlign: "top" }}>
        <Text
          style={{
            fontSize: "12.5px",
            lineHeight: "1.55",
            color: EMAIL_TOKENS.inkSecondary,
            margin: 0,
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
    <Section style={{ textAlign: "center", margin: "24px 0" }}>
      <Button
        href={href}
        style={{
          backgroundColor: EMAIL_TOKENS.accent,
          color: "#FFFFFF",
          fontWeight: 600,
          fontSize: "13px",
          padding: "11px 22px",
          borderRadius: "4px",
          display: "inline-block",
          textDecoration: "none",
        }}
      >
        {children}
      </Button>
    </Section>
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
    <EmailCalloutCard marginBottom={22}>
      <Row style={{ marginBottom: "8px" }}>
        <Column style={{ width: "28px", verticalAlign: "middle" }}>{icon}</Column>
        <Column style={{ verticalAlign: "middle" }}>
          <Text
            style={{
              fontFamily: EMAIL_TOKENS.fontMono,
              fontSize: "11px",
              fontWeight: 600,
              letterSpacing: "0.05em",
              textTransform: "uppercase",
              color: EMAIL_TOKENS.inkSecondary,
              margin: 0,
            }}
          >
            {label}
          </Text>
        </Column>
      </Row>
      <CodeInline
        style={{
          display: "block",
          fontFamily: EMAIL_TOKENS.fontMono,
          fontSize: "12px",
          color: EMAIL_TOKENS.inkPrimary,
          backgroundColor: EMAIL_TOKENS.panel,
          border: `1px solid ${EMAIL_TOKENS.hairline}`,
          borderRadius: "4px",
          padding: "12px",
          wordBreak: "break-all",
        }}
      >
        {value}
      </CodeInline>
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
  | "support-fixed";

export function EmailEngineeringIcon({
  glyph,
  size = 18,
}: {
  glyph: EngineeringGlyph;
  size?: number;
}): React.ReactElement {
  switch (glyph) {
    case "portal-frame":
      return (
        <EmailSvgIcon size={size}>
          <polyline points="5.5,17 5.5,6.5 18.5,6.5 18.5,17" stroke={EMAIL_TOKENS.accent} />
          <circle cx="5.5" cy="6.5" r="1.5" fill={EMAIL_TOKENS.inkPrimary} />
          <circle cx="18.5" cy="6.5" r="1.5" fill={EMAIL_TOKENS.inkPrimary} />
          <line x1="3" y1="17" x2="8" y2="17" />
          <polygon points="18.5,17 16,20.5 21,20.5" />
        </EmailSvgIcon>
      );
    case "timber-beam":
      return (
        <EmailSvgIcon size={size}>
          <rect x="6" y="4.5" width="12" height="15" rx="0.75" />
          <line x1="6" y1="8.25" x2="18" y2="8.25" stroke={EMAIL_TOKENS.accent} />
          <line x1="6" y1="12" x2="18" y2="12" stroke={EMAIL_TOKENS.accent} />
          <line x1="6" y1="15.75" x2="18" y2="15.75" stroke={EMAIL_TOKENS.accent} />
        </EmailSvgIcon>
      );
    case "seismic-wave":
      return (
        <EmailSvgIcon size={size}>
          <line x1="4" y1="8.5" x2="9" y2="8.5" />
          <line x1="3" y1="12" x2="8" y2="12" />
          <line x1="4" y1="15.5" x2="9" y2="15.5" />
          <line x1="10.5" y1="12" x2="20" y2="12" stroke={EMAIL_TOKENS.accent} />
          <polyline points="16.5,8.5 20,12 16.5,15.5" stroke={EMAIL_TOKENS.accent} />
        </EmailSvgIcon>
      );
    case "shell-mesh":
      return (
        <EmailSvgIcon size={size}>
          <rect x="5" y="5" width="14" height="14" rx="1" />
          <line x1="5" y1="12" x2="19" y2="12" stroke={EMAIL_TOKENS.accent} />
          <line x1="12" y1="5" x2="12" y2="19" stroke={EMAIL_TOKENS.accent} />
        </EmailSvgIcon>
      );
    case "command-magnet":
      return (
        <EmailSvgIcon size={size}>
          <path d="M7.5 4.5v5a4.5 4.5 0 0 0 9 0v-5" />
          <line x1="6.5" y1="7" x2="8.5" y2="7" stroke={EMAIL_TOKENS.accent} />
          <line x1="15.5" y1="7" x2="17.5" y2="7" stroke={EMAIL_TOKENS.accent} />
          <line x1="12" y1="16.5" x2="12" y2="20.5" stroke={EMAIL_TOKENS.accent} />
        </EmailSvgIcon>
      );
    case "section-cut":
      return (
        <EmailSvgIcon size={size}>
          <rect x="4" y="9" width="16" height="6" rx="0.75" />
          <line x1="12" y1="4.5" x2="12" y2="19.5" stroke={EMAIL_TOKENS.accent} strokeDasharray="2.5 2.5" />
        </EmailSvgIcon>
      );
    case "report-doc":
      return (
        <EmailSvgIcon size={size}>
          <rect x="4" y="4" width="16" height="16" rx="2" />
          <line x1="8" y1="10" x2="16" y2="10" stroke={EMAIL_TOKENS.accent} />
          <line x1="8" y1="14" x2="14" y2="14" stroke={EMAIL_TOKENS.accent} />
          <line x1="8" y1="18" x2="12" y2="18" stroke={EMAIL_TOKENS.accent} />
        </EmailSvgIcon>
      );
    case "steel-joint":
      return (
        <EmailSvgIcon size={size}>
          <line x1="7.5" y1="4.5" x2="7.5" y2="19.5" />
          <line x1="10.5" y1="6" x2="10.5" y2="18" stroke={EMAIL_TOKENS.accent} />
          <line x1="10.5" y1="9" x2="19.5" y2="9" />
          <line x1="10.5" y1="15" x2="19.5" y2="15" />
        </EmailSvgIcon>
      );
    case "concrete-footing":
      return (
        <EmailSvgIcon size={size}>
          <rect x="6" y="4.5" width="12" height="15" rx="0.75" />
          <rect x="8.25" y="6.75" width="7.5" height="10.5" stroke={EMAIL_TOKENS.accent} strokeDasharray="2 2" />
          <circle cx="9" cy="16.75" r="1.25" fill={EMAIL_TOKENS.accent} stroke={EMAIL_TOKENS.accent} />
          <circle cx="15" cy="16.75" r="1.25" fill={EMAIL_TOKENS.accent} stroke={EMAIL_TOKENS.accent} />
        </EmailSvgIcon>
      );
    case "load-takedown":
      return (
        <EmailSvgIcon size={size}>
          <polyline points="12,6 5.5,6 10,12 5.5,18 12,18" />
          <line x1="17" y1="6" x2="17" y2="18" stroke={EMAIL_TOKENS.accent} />
          <polyline points="14.5,15.5 17,18 19.5,15.5" stroke={EMAIL_TOKENS.accent} />
        </EmailSvgIcon>
      );
    case "beam-segment":
      return (
        <EmailSvgIcon size={size}>
          <circle cx="5.5" cy="17.5" r="2.25" />
          <circle cx="18.5" cy="6.5" r="2.25" />
          <line x1="7.2" y1="16.05" x2="16.8" y2="7.95" stroke={EMAIL_TOKENS.accent} />
        </EmailSvgIcon>
      );
    case "support-fixed":
      return (
        <EmailSvgIcon size={size}>
          <line x1="7" y1="5" x2="7" y2="19" />
          <line x1="7" y1="12" x2="19" y2="12" stroke={EMAIL_TOKENS.accent} />
          <line x1="4" y1="7" x2="7" y2="5" />
          <line x1="4" y1="11" x2="7" y2="9" />
          <line x1="4" y1="15" x2="7" y2="13" />
          <line x1="4" y1="19" x2="7" y2="17" />
        </EmailSvgIcon>
      );
  }
}

