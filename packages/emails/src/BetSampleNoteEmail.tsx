import { EmailLayout, buildAppOrigin } from "./_components/EmailLayout";
import {
  EmailTitle,
  EmailSectionHeading,
  EmailBodyText,
  EmailCalloutCard,
  EmailIconRow,
  EmailCtaButton,
  EmailEngineeringIcon,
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
      glyph: "brand-logo-mark" as const,
    },
    {
      key: "f2",
      label: i18n._({
        id: "site.email.betSample.feature2",
        message:
          "Page 1 — Résumé exécutif : η_max (flexion), δ_max/ELS, α_cr (déversement), f₁ (premier mode propre)",
      }),
      glyph: "exec-summary-curve" as const,
    },
    {
      key: "f3",
      label: i18n._({
        id: "site.email.betSample.feature3",
        message:
          "Empreinte SHA-256 du modèle .rdm — traçabilité complète entre le modèle et la note",
      }),
      glyph: "sha256-fingerprint" as const,
    },
    {
      key: "f4",
      label: i18n._({
        id: "site.email.betSample.feature4",
        message:
          "Masses modales participatives (EN 1998-1 §4.3.3.3.1) avec sommes Σm_x, Σm_y, Σm_z",
      }),
      glyph: "modal-participation" as const,
    },
    {
      key: "f5",
      label: i18n._({
        id: "site.email.betSample.feature5",
        message:
          "Export .docx structuré (styles Word natifs) — modifiable par le chef de projet avant signature",
      }),
      glyph: "docx-export" as const,
    },
  ];

  return (
    <EmailLayout locale={locale} preheader={preheader} badge="NOTE DE CALCUL · BET">
      <EmailTitle>{subject}</EmailTitle>
      <EmailBodyText>
        {i18n._({ id: "site.email.betSample.greeting", message: "Bonjour," })}
      </EmailBodyText>
      <EmailBodyText>
        {i18n._({
          id: "site.email.betSample.intro",
          message: `Dans les BET, la note de calcul n'est pas qu'un livrable — c'est la preuve que votre structure tient la route face au contrôleur (Socotec, Apave, Bureau Veritas). ${BRAND.name} intègre le « Firm Branding » pour que cette note soit prête à signer, sans retouche Word.`,
        })}
      </EmailBodyText>

      <EmailCalloutCard>
        <EmailSectionHeading>
          {i18n._({
            id: "site.email.betSample.featuresTitle",
            message: "Ce que le Firm Branding ajoute à votre note",
          })}
        </EmailSectionHeading>
        {deliverables.map((item) => (
          <EmailIconRow key={item.key} icon={<EmailEngineeringIcon glyph={item.glyph} />}>
            {item.label}
          </EmailIconRow>
        ))}
      </EmailCalloutCard>

      <EmailBodyText>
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

      <EmailBodyText>
        {i18n._({
          id: "site.email.betSample.ps",
          message:
            "P.S. — La version gratuite garde toutes les vérifications EC3/EC5/EC8. Le branding (logo, page 1, SHA-256, DOCX) est le seul verrou Pro. Vous pouvez tester l'export PDF vectoriel dès maintenant dans le Studio.",
        })}
      </EmailBodyText>
      <EmailBodyText strong>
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
