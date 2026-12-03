import { EmailLayout, buildAppOrigin } from "./_components/EmailLayout";
import {
  EMAIL_TOKENS,
  EmailTitle,
  EmailSectionHeading,
  EmailBodyText,
  EmailCalloutCard,
  EmailIconRow,
  EmailCtaButton,
  EmailSvgIcon,
} from "./_components/EmailPrimitives";
import { i18n } from "../../../apps/site/src/i18n/i18n";
import type { SiteLocale } from "../../../apps/site/src/lib/i18nRoutes";
import { BRAND } from "@rdm-studio/ui/brand";

interface BetSampleNoteEmailProps {
  locale: SiteLocale;
  brandingUrl: string;
}

export function BetSampleNoteEmail({
  locale,
  brandingUrl,
}: BetSampleNoteEmailProps): React.ReactElement {
  const preheader = i18n._({
    id: "site.email.betSample.preheader",
    message: "Comment produire une note de calcul prête pour Socotec / Apave en 2 minutes",
  });
  const subject = i18n._({
    id: "site.email.betSample.subject",
    message: "Note de calcul prête pour contrôleur (Socotec / Apave) — démo branding BET",
  });

  const deliverables = [
    {
      key: "f1",
      label: i18n._({
        id: "site.email.betSample.feature1",
        message:
          "Logo du bureau d'études en en-tête (upload SVG/PNG, redimensionné automatiquement)",
      }),
      icon: (
        <EmailSvgIcon size={18}>
          <rect x="4" y="4" width="16" height="16" rx="2" />
          <line x1="8" y1="10" x2="16" y2="10" stroke={EMAIL_TOKENS.accent} />
          <line x1="8" y1="14" x2="14" y2="14" stroke={EMAIL_TOKENS.accent} />
        </EmailSvgIcon>
      ),
    },
    {
      key: "f2",
      label: i18n._({
        id: "site.email.betSample.feature2",
        message:
          "Page 1 — Résumé exécutif : η_max (flexion), δ_max/ELS, α_cr (déversement), f₁ (premier mode propre)",
      }),
      icon: (
        <EmailSvgIcon size={18}>
          <line
            x1="4.5"
            y1="8"
            x2="19.5"
            y2="8"
            stroke={EMAIL_TOKENS.inkMuted}
            strokeDasharray="2 2"
          />
          <path d="M4.5 8Q12 18.5 19.5 8" stroke={EMAIL_TOKENS.accent} />
          <circle cx="4.5" cy="8" r="1.5" fill={EMAIL_TOKENS.inkPrimary} />
          <circle cx="19.5" cy="8" r="1.5" fill={EMAIL_TOKENS.inkPrimary} />
        </EmailSvgIcon>
      ),
    },
    {
      key: "f3",
      label: i18n._({
        id: "site.email.betSample.feature3",
        message:
          "Empreinte SHA-256 du modèle .rdm — traçabilité complète entre le modèle et la note",
      }),
      icon: (
        <EmailSvgIcon size={18}>
          <polygon points="4,10 13,5 20,8 20,15 11,20 4,17" />
          <polyline points="4,10 11,13 20,8" stroke={EMAIL_TOKENS.accent} />
          <line x1="11" y1="13" x2="11" y2="20" stroke={EMAIL_TOKENS.accent} />
        </EmailSvgIcon>
      ),
    },
    {
      key: "f4",
      label: i18n._({
        id: "site.email.betSample.feature4",
        message:
          "Masses modales participatives (EN 1998-1 §4.3.3.3.1) avec sommes Σm_x, Σm_y, Σm_z",
      }),
      icon: (
        <EmailSvgIcon size={18}>
          <line
            x1="4"
            y1="12"
            x2="20"
            y2="12"
            stroke={EMAIL_TOKENS.inkMuted}
            strokeDasharray="2 2"
          />
          <path d="M4 12C6.5 5 9.5 5 12 12C14.5 19 17.5 19 20 12" stroke={EMAIL_TOKENS.accent} />
        </EmailSvgIcon>
      ),
    },
    {
      key: "f5",
      label: i18n._({
        id: "site.email.betSample.feature5",
        message:
          "Export .docx structuré (styles Word natifs) — modifiable par le chef de projet avant signature",
      }),
      icon: (
        <EmailSvgIcon size={18}>
          <rect x="5" y="5" width="14" height="14" rx="1" />
          <line x1="5" y1="12" x2="19" y2="12" stroke={EMAIL_TOKENS.accent} />
          <line x1="12" y1="5" x2="12" y2="19" stroke={EMAIL_TOKENS.accent} />
        </EmailSvgIcon>
      ),
    },
  ];

  return (
    <EmailLayout locale={locale} preheader={preheader} badge="NOTE DE CALCUL · BET">
      <EmailTitle>{subject}</EmailTitle>
      <EmailBodyText marginBottom={10}>
        {i18n._({ id: "site.email.betSample.greeting", message: "Bonjour," })}
      </EmailBodyText>
      <EmailBodyText marginBottom={18}>
        {i18n._({
          id: "site.email.betSample.intro",
          message:
            "Dans les BET, la note de calcul n'est pas qu'un livrable — c'est la preuve que votre structure tient la route face au contrôleur (Socotec, Apave, Bureau Veritas). {brandName} intègre le « Firm Branding » pour que cette note soit prête à signer, sans retouche Word.",
          values: { brandName: BRAND.name },
        })}
      </EmailBodyText>

      <EmailCalloutCard marginBottom={18}>
        <EmailSectionHeading>
          {i18n._({
            id: "site.email.betSample.featuresTitle",
            message: "Ce que le Firm Branding ajoute à votre note",
          })}
        </EmailSectionHeading>
        {deliverables.map((item, index) => (
          <EmailIconRow key={item.key} icon={item.icon} isLast={index === deliverables.length - 1}>
            {item.label}
          </EmailIconRow>
        ))}
      </EmailCalloutCard>

      <EmailBodyText marginBottom={8}>
        {i18n._({
          id: "site.email.betSample.workflow",
          message:
            "Le flux : ouvrez votre modèle, lancez Ctrl+K / Cmd+K, ouvrez « Edition & branding », importez votre logo et cliquez sur « Exporter note PDF/DOCX ». Deux minutes. Zéro cloud.",
        })}
      </EmailBodyText>

      <EmailCtaButton href={brandingUrl}>
        {i18n._({
          id: "site.email.betSample.cta",
          message: "Activer le Firm Branding (29 €/mois)",
        })}
      </EmailCtaButton>

      <EmailBodyText marginBottom={8}>
        {i18n._({
          id: "site.email.betSample.ps",
          message:
            "P.S. — La version gratuite garde toutes les vérifications EC3/EC5/EC8. Le branding (logo, page 1, SHA-256, DOCX) est le seul verrou Pro. Vous pouvez tester l'export PDF vectoriel dès maintenant dans le Studio.",
        })}
      </EmailBodyText>
      <EmailBodyText strong marginBottom={0}>
        {i18n._({
          id: "site.email.betSample.signature",
          message: "— L'équipe {brandName}",
          values: { brandName: BRAND.name },
        })}
      </EmailBodyText>
    </EmailLayout>
  );
}

BetSampleNoteEmail.PreviewProps = {
  locale: "fr",
  brandingUrl: `${buildAppOrigin()}/geometry?lang=fr`,
} satisfies BetSampleNoteEmailProps;

export default BetSampleNoteEmail;
