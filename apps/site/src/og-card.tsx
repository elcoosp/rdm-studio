import { i18n } from "@lingui/core";
import { messages as messagesFr } from "./i18n/locales/fr";
import { messages as messagesEn } from "./i18n/locales/en";
import { messages as messagesDe } from "./i18n/locales/de";
import { messages as messagesEs } from "./i18n/locales/es";

interface OgCardProps {
  title?: string;
  subtitle?: string;
  description?: string;
  brand?: string;
  locale: string;
  path?: string;
  width?: number;
  height?: number;
  config?: Record<string, unknown>;
}

i18n.load({ fr: messagesFr, en: messagesEn, de: messagesDe, es: messagesEs });

const rootStyles: React.CSSProperties = {
  width: "1200px",
  height: "630px",
  display: "flex",
  flexDirection: "column",
  backgroundColor: "#F8FAFC",
  color: "#0F172A",
  fontFamily: "Inter",
  padding: "56px 64px",
  boxSizing: "border-box",
  borderTop: "8px solid #1D4ED8",
};

const topRowStyles: React.CSSProperties = {
  display: "flex",
  alignItems: "center",
  justifyContent: "space-between",
  marginBottom: "32px",
};

const badgeStyles: React.CSSProperties = {
  display: "flex",
  alignItems: "center",
  padding: "6px 14px",
  borderRadius: "4px",
  fontSize: "14px",
  fontWeight: 700,
  letterSpacing: "0.06em",
  textTransform: "uppercase",
  backgroundColor: "#EFF6FF",
  color: "#1D4ED8",
  border: "1px solid #93C5FD",
};

const normPillStyles: React.CSSProperties = {
  display: "flex",
  alignItems: "center",
  padding: "6px 12px",
  borderRadius: "4px",
  fontSize: "13px",
  fontWeight: 600,
  fontFamily: "JetBrains Mono",
  backgroundColor: "#FFFFFF",
  color: "#475569",
  border: "1px solid #CBD5E1",
};

const titleStyles: React.CSSProperties = {
  display: "flex",
  fontSize: "48px",
  lineHeight: 1.15,
  fontWeight: 700,
  margin: "0 0 20px 0",
  color: "#0F172A",
  fontFamily: "Inter",
};

const descriptionStyles: React.CSSProperties = {
  display: "flex",
  fontSize: "24px",
  lineHeight: 1.45,
  margin: "0 0 32px 0",
  color: "#475569",
  fontFamily: "Inter",
  maxWidth: "960px",
};

const featuresStyles: React.CSSProperties = {
  display: "flex",
  flexDirection: "row",
  gap: "14px",
  marginTop: "auto",
  marginBottom: "28px",
};

const featureStyles: React.CSSProperties = {
  display: "flex",
  alignItems: "center",
  gap: "8px",
  padding: "10px 16px",
  borderRadius: "6px",
  fontSize: "15px",
  fontWeight: 600,
  backgroundColor: "#FFFFFF",
  border: "1px solid #CBD5E1",
  color: "#0F172A",
  fontFamily: "Inter",
};

const footerStyles: React.CSSProperties = {
  display: "flex",
  flexDirection: "row",
  alignItems: "center",
  justifyContent: "space-between",
  fontSize: "14px",
  fontWeight: 600,
  color: "#526071",
  fontFamily: "JetBrains Mono",
  borderTop: "1px solid #CBD5E1",
  paddingTop: "18px",
};

export default function OgCard({
  title,
  description,
  brand,
  locale,
  path,
  width = 1200,
  height = 630,
}: OgCardProps) {
  i18n.activate(locale);

  const cta = i18n._({ id: "site.og.cta", message: "Essayer gratuitement →" });
  const badgeText = i18n._({ id: "site.og.localFirst", message: "100% local-first · Zéro cloud" });
  const poweredBy = i18n._({ id: "site.og.poweredBy", message: "RDM Studio · Calcul 3D & Eurocodes" });

  return (
    <div style={{ ...rootStyles, width: `${width}px`, height: `${height}px` }}>
      <div style={topRowStyles}>
        <div style={badgeStyles}>{brand || "RDM STUDIO"}</div>
        <div style={normPillStyles}>EN 1990 – EN 1998 · 49/49 BENCHMARKS</div>
      </div>

      <div style={titleStyles}>{title || "RDM Studio"}</div>
      {description ? <div style={descriptionStyles}>{description}</div> : null}

      <div style={featuresStyles}>
        <div style={featureStyles}>{badgeText}</div>
        <div style={{ ...featureStyles, backgroundColor: "#1D4ED8", borderColor: "#1D4ED8", color: "#FFFFFF" }}>
          {cta}
        </div>
      </div>

      <div style={footerStyles}>
        <span>{poweredBy}</span>
        <span>
          {locale.toUpperCase()} · {path || "/"}
        </span>
      </div>
    </div>
  );
}
