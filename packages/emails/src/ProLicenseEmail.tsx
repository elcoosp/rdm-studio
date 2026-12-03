import { EmailLayout, buildSiteOrigin } from "./_components/EmailLayout";
import {
  EmailTitle,
  EmailSectionHeading,
  EmailBodyText,
  EmailIconRow,
  EmailCtaButton,
  EmailKeyBox,
  EmailEngineeringIcon,
} from "./_components/EmailPrimitives";
import { i18n } from "../../../apps/site/src/i18n/i18n";
import type { SiteLocale } from "../../../apps/site/src/lib/i18nRoutes";
import { BRAND } from "@rdm-studio/ui/brand";

interface ProLicenseEmailProps {
  locale: SiteLocale;
  licenseKey: string;
  customerPortalUrl: string;
}

export function ProLicenseEmail({
  locale,
  licenseKey,
  customerPortalUrl,
}: ProLicenseEmailProps): React.ReactElement {
  const preheader = i18n._({
    id: "site.email.proLicense.preheader",
    message: "Votre clé de licence Pro {licensePrefix}... + guide d'activation offline en 3 étapes",
    values: { licensePrefix: BRAND.licensePrefix },
  });
  const subject = i18n._({
    id: "site.email.proLicense.subject",
    message: "Votre licence {brandName} Pro est activée — clé Ed25519 incluse",
    values: { brandName: BRAND.name },
  });

  const steps = [
    {
      num: "01",
      label: i18n._({
        id: "site.email.proLicense.step1",
        message: "Ouvrez {brandName}, lancez Ctrl+K / Cmd+K et ouvrez « Edition & branding »",
        values: { brandName: BRAND.name },
      }),
    },
    {
      num: "02",
      label: i18n._({
        id: "site.email.proLicense.step2",
        message: "Collez la clé ci-dessus dans le champ « Licence Pro » puis validez",
      }),
    },
    {
      num: "03",
      label: i18n._({
        id: "site.email.proLicense.step3",
        message:
          "(Optionnel) Importez votre logo SVG/PNG pour le Firm Branding sur toutes les notes de calcul",
      }),
    },
  ];

  return (
    <EmailLayout locale={locale} preheader={preheader} badge="LICENCE PRO · ED25519">
      <EmailTitle>{subject}</EmailTitle>
      <EmailBodyText marginBottom={10}>
        {i18n._({ id: "site.email.proLicense.greeting", message: "Bonjour," })}
      </EmailBodyText>
      <EmailBodyText marginBottom={18}>
        {i18n._({
          id: "site.email.proLicense.intro",
          message:
            "Votre abonnement Pro est actif. Voici votre clé de licence signée Ed25519 — elle fonctionne 100 % offline, sans appel réseau.",
        })}
      </EmailBodyText>

      <EmailKeyBox
        label={i18n._({
          id: "site.email.proLicense.licenseLabel",
          message: "Clé de licence signée (copier-coller)",
        })}
        value={licenseKey}
        icon={<EmailEngineeringIcon glyph="support-fixed" />}
      />

      <EmailSectionHeading>
        {i18n._({
          id: "site.email.proLicense.activationTitle",
          message: "Activation en 3 étapes (100 % offline)",
        })}
      </EmailSectionHeading>

      {steps.map((s, idx) => (
        <EmailIconRow key={s.num} badgeText={s.num} isLast={idx === steps.length - 1}>
          {s.label}
        </EmailIconRow>
      ))}

      <EmailCtaButton href={customerPortalUrl}>
        {i18n._({
          id: "site.email.proLicense.portalCta",
          message: "Gérer l'abonnement / Factures / Annuler (1 clic)",
        })}
      </EmailCtaButton>

      <EmailBodyText marginBottom={8}>
        {i18n._({
          id: "site.email.proLicense.whatYouGet",
          message:
            "Ce que la licence Pro débloque : Firm Branding (logo, page 1 exécutive, SHA-256, export DOCX), modèles illimités, support prioritaire, et toutes les futures vérifications Eurocode (EC3-1-8 joints, EC7 semelles, coques 3D Wood–Armer, reprise de charges).",
        })}
      </EmailBodyText>
      <EmailBodyText strong marginBottom={0}>
        {i18n._({
          id: "site.email.proLicense.signature",
          message: "— L'équipe {brandName}",
          values: { brandName: BRAND.name },
        })}
      </EmailBodyText>
    </EmailLayout>
  );
}

ProLicenseEmail.PreviewProps = {
  locale: "fr",
  // Canonical RDM-LIC2 licence key (base64 of magic + Ed25519 signature +
  // JSON payload). The preview mock is a truncated sample — the real key is
  // minted by `apps/site/api/stripe-webhook.ts::generateLicenseKey`.
  licenseKey: "UkRNLUxJQzI8c2lnbmF0dXJlPjxqc29uLXBheWxvYWQ+",
  customerPortalUrl: `${buildSiteOrigin()}/api/billing-portal?customer=cus_Q9x8K2`,
} satisfies ProLicenseEmailProps;

export default ProLicenseEmail;
