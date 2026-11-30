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
import { i18n } from '@lingui/core'
import { messages as messagesFr } from './i18n/locales/fr'
import { messages as messagesEn } from './i18n/locales/en'
import { messages as messagesDe } from './i18n/locales/de'
import { messages as messagesEs } from './i18n/locales/es'

// Load all catalogs once at module init (Node.js ESM context)
i18n.load({ fr: messagesFr, en: messagesEn, de: messagesDe, es: messagesEs })

const SwissMetrologyStyles: React.CSSProperties = {
  width: '100%',
  height: '100%',
  display: 'flex',
  flexDirection: 'column',
  backgroundColor: 'var(--color-canvas)',
  color: 'var(--color-ink-primary)',
  fontFamily: 'var(--font-sans)',
  fontSize: '14px',
  lineHeight: '1.4',
  padding: '64px',
  boxSizing: 'border-box',
  position: 'relative',
}

const badgeStyles: React.CSSProperties = {
  display: 'inline-flex',
  alignItems: 'center',
  padding: '4px 12px',
  borderRadius: '2px',
  fontSize: '11px',
  fontWeight: 600,
  letterSpacing: '0.05em',
  textTransform: 'uppercase',
  backgroundColor: 'var(--color-accent-tint)',
  color: 'var(--color-accent)',
  border: '1px solid var(--color-accent)',
  marginBottom: '24px',
  width: 'fit-content',
}

const titleStyles: React.CSSProperties = {
  fontSize: '48px',
  lineHeight: '1.15',
  fontWeight: 700,
  margin: 0,
  marginBottom: '24px',
  color: 'var(--color-ink-primary)',
  fontFamily: 'var(--font-sans)',
}

const descriptionStyles: React.CSSProperties = {
  fontSize: '24px',
  lineHeight: '1.5',
  margin: 0,
  marginBottom: '32px',
  color: 'var(--color-ink-secondary)',
  fontFamily: 'var(--font-sans)',
  maxWidth: '800px',
}

const featuresStyles: React.CSSProperties = {
  display: 'flex',
  flexWrap: 'wrap',
  gap: '12px',
  marginTop: 'auto',
  marginBottom: '32px',
}

const featureStyles: React.CSSProperties = {
  display: 'inline-flex',
  alignItems: 'center',
  gap: '8px',
  padding: '8px 16px',
  borderRadius: '4px',
  fontSize: '14px',
  fontWeight: 500,
  backgroundColor: 'var(--color-panel-subtle)',
  border: '1px solid var(--color-hairline)',
  color: 'var(--color-ink-secondary)',
  fontFamily: 'var(--font-sans)',
}

const footerStyles: React.CSSProperties = {
  fontSize: '12px',
  color: 'var(--color-ink-muted)',
  fontFamily: 'var(--font-mono)',
  fontVariantNumeric: 'tabular-nums',
  borderTop: '1px solid var(--color-hairline)',
  paddingTop: '16px',
}

export default function OgCard({
  title,
  description,
  brand,
  locale,
  path,
  width,
  height,
  config,
}: OgCardProps) {
  // Activate locale for this render (sync, no race in parallel)
  i18n.activate(locale)

  // Access any localized message via i18n._()
  const cta = i18n._({ id: 'site.og.cta', message: 'Try free →' })
  const badgeText = i18n._({ id: 'site.og.localFirst', message: '100% local-first' })
  const poweredBy = i18n._({ id: 'site.og.poweredBy', message: 'Powered by RDM Studio' })

  return (
    <div style={{ ...SwissMetrologyStyles, width, height }}>
      {/* Brand badge */}
      {brand && <div style={badgeStyles}>{brand}</div>}

      {/* Title + Description (from page meta) */}
      <h1 style={titleStyles}>{title}</h1>
      <p style={descriptionStyles}>{description}</p>

      {/* Localized supplemental content */}
      <div style={featuresStyles}>
        <span style={featureStyles}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" style={{ flexShrink: 0 }}>
            <path d="M21 12.79A9 9 0 1 1 14.21 3 3 3 0 0 0 21 12.79z" />
          </svg>
          {badgeText}
        </span>
        <span style={featureStyles}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" style={{ flexShrink: 0 }}>
            <polyline points="23 4 23 10 17 10" />
            <path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10" />
          </svg>
          {cta}
        </span>
      </div>

      {/* Locale + path footer */}
      <footer style={footerStyles}>
        <span>{poweredBy}</span>
        <span style={{ marginLeft: '24px' }}>{locale.toUpperCase()} · {path}</span>
      </footer>
    </div>
  )
}