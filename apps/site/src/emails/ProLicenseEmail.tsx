import { Container, Section, Heading, Text, Button, Hr, Code } from "@react-email/components";
import { EmailLayout } from "./EmailLayout";
import { i18n } from "../i18n/i18n";
import type { SiteLocale } from "../lib/i18nRoutes";

interface ProLicenseEmailProps {
  locale: SiteLocale;
  licenseKey: string;
  customerPortalUrl: string;
}

export function ProLicenseEmail({ locale, licenseKey, customerPortalUrl }: ProLicenseEmailProps): React.ReactElement {
  const preheader = i18n._({ id: "site.email.proLicense.preheader", message: "Votre clé de licence Pro RDM-PRO-... + guide d'activation offline en 3 étapes" });
  const subject = i18n._({ id: "site.email.proLicense.subject", message: "Votre licence RDM Studio Pro est activée — clé Ed25519 inside" });

  return (
    <EmailLayout locale={locale} preheader={preheader}>
      <Section className="p-6 sm:p-8">
        <Heading as="h1" className="text-[22px] font-semibold leading-7 tracking-tight text-ink-primary mb-3">
          {subject}
        </Heading>
        <Text className="text-[13.5px] leading-relaxed text-ink-secondary mb-4">
          {i18n._({ id: "site.email.proLicense.greeting", message: "Bonjour," })}
        </Text>
        <Text className="text-[13.5px] leading-relaxed text-ink-secondary mb-4">
          {i18n._({
            id: "site.email.proLicense.intro",
            message: "Votre abonnement Pro est actif. Voici votre clé de licence signée Ed25519 — elle fonctionne 100 % offline, sans appel réseau."
          })}
        </Text>

        <Section className="mb-6 p-4 bg-canvas border border-hairline rounded-[6px]">
          <Text className="font-mono text-[11px] text-ink-secondary mb-1">
            {i18n._({ id: "site.email.proLicense.licenseLabel", message: "Clé de licence (copier-coller)" })}
          </Text>
          <Code className="block font-mono text-[12px] text-ink-primary bg-panel border border-hairline rounded-[4px] p-3 break-all select-all">
            {licenseKey}
          </Code>
        </Section>

        <Heading as="h2" className="text-[16px] font-semibold text-ink-primary mb-3">
          {i18n._({ id: "site.email.proLicense.activationTitle", message: "Activation en 3 étapes (offline)" })}
        </Heading>

        <Section className="text-[12.5px] leading-relaxed text-ink-secondary mb-6">
          <Text className="mb-3"><strong>1.</strong> {i18n._({ id: "site.email.proLicense.step1", message: "Ouvrez RDM Studio → ⌘K → « Edition & branding »" })}</Text>
          <Text className="mb-3"><strong>2.</strong> {i18n._({ id: "site.email.proLicense.step2", message: "Collez la clé ci-dessus dans le champ « Licence Pro » → Valider" })}</Text>
          <Text><strong>3.</strong> {i18n._({ id: "site.email.proLicense.step3", message: "(Optionnel) Uploadez votre logo SVG/PNG pour le Firm Branding sur toutes les notes de calcul" })}</Text>
        </Section>

        <Section className="text-center my-6">
          <Button href={customerPortalUrl} className="bg-accent text-white font-semibold text-[13px] px-5 py-2.5 rounded-[4px] hover:bg-accent-hover">
            {i18n._({ id: "site.email.proLicense.portalCta", message: "Gérer l'abonnement / Factures / Annuler (1 clic) →" })}
          </Button>
        </Section>

        <Hr className="border-hairline my-6" />

        <Text className="text-[12.5px] leading-relaxed text-ink-secondary">
          {i18n._({ id: "site.email.proLicense.whatYouGet", message: "Ce que la licence Pro débloque : Firm Branding (logo, page 1 exécutive, SHA-256, export DOCX), modèles illimités, support prioritaire, et toutes les futures vérifications Eurocode (EC3-1-8 joints, EC7 semelles, coques 2D, prise de charges)." })}
        </Text>
        <Text className="text-[12.5px] leading-relaxed text-ink-secondary mt-2">
          {i18n._({ id: "site.email.proLicense.signature", message: "— L'équipe RDM Studio" })}
        </Text>
      </Section>
    </EmailLayout>
  );
}