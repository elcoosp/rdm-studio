import { Container, Section, Heading, Text, Button, Hr } from "@react-email/components";
import { EmailLayout } from "./EmailLayout";
import { i18n } from "../i18n/i18n";
import type { SiteLocale } from "../lib/i18nRoutes";

interface BetSampleNoteEmailProps {
  locale: SiteLocale;
  brandingUrl: string;
}

export function BetSampleNoteEmail({ locale, brandingUrl }: BetSampleNoteEmailProps): React.ReactElement {
  const preheader = i18n._({ id: "site.email.betSample.preheader", message: "Comment produire une note de calcul prête pour Socotec / Apave en 2 minutes" });
  const subject = i18n._({ id: "site.email.betSample.subject", message: "Note de calcul prête pour contrôleur (Socotec / Apave) — démo branding BET" });

  return (
    <EmailLayout locale={locale} preheader={preheader}>
      <Section className="p-6 sm:p-8">
        <Heading as="h1" className="text-[22px] font-semibold leading-7 tracking-tight text-ink-primary mb-3">
          {subject}
        </Heading>
        <Text className="text-[13.5px] leading-relaxed text-ink-secondary mb-4">
          {i18n._({ id: "site.email.betSample.greeting", message: "Bonjour," })}
        </Text>
        <Text className="text-[13.5px] leading-relaxed text-ink-secondary mb-4">
          {i18n._({
            id: "site.email.betSample.intro",
            message: "Dans les BET, la note de calcul n'est pas qu'un livrable — c'est la preuve que votre structure tient la route face au contrôleur (Socotec, Apave, Bureau Veritas). RDM Studio vient d'ajouter le « Firm Branding » pour que cette note soit prête à signer, sans retouche Word.",
          })}
        </Text>

        <Section className="mb-4 p-4 bg-canvas border border-hairline rounded-[6px]">
          <Heading as="h2" className="text-[14px] font-semibold text-ink-primary mb-2">
            {i18n._({ id: "site.email.betSample.featuresTitle", message: "Ce que le Firm Branding ajoute à votre note" })}
          </Heading>
          <Section className="text-[12.5px] leading-relaxed text-ink-secondary">
            <Text className="mb-2">✅ {i18n._({ id: "site.email.betSample.feature1", message: "Logo du bureau d'études en en-tête (upload SVG/PNG, redimensionné automatiquement)" })}</Text>
            <Text className="mb-2">✅ {i18n._({ id: "site.email.betSample.feature2", message: "Page 1 — Résumé exécutif : η_max (flexion), δ_max/ELS, α_cr (déversement), f₁ (premier mode propre)" })}</Text>
            <Text className="mb-2">✅ {i18n._({ id: "site.email.betSample.feature3", message: "Empreinte SHA-256 du modèle .rdm — traçabilité complète modèle ↔ note" })}</Text>
            <Text className="mb-2">✅ {i18n._({ id: "site.email.betSample.feature4", message: "Masses modales participatives (EN 1998-1 §4.3.3.3.1) avec sommes Σm_x, Σm_y, Σm_z" })}</Text>
            <Text>✅ {i18n._({ id: "site.email.betSample.feature5", message: "Export .docx structuré (styles Word natifs) — modifiable par le chef de projet avant signature" })}</Text>
          </Section>
        </Section>

        <Text className="text-[13.5px] leading-relaxed text-ink-secondary mb-4">
          {i18n._({
            id: "site.email.betSample.workflow",
            message: "Le flux : ouvrez votre modèle → ⌘K → « Edition & branding » → uploadez le logo → cliquez « Exporter note PDF/DOCX ». Deux minutes. Zéro cloud."
          })}
        </Text>

        <Section className="text-center my-6">
          <Button href={brandingUrl} className="bg-accent text-white font-semibold text-[13px] px-5 py-2.5 rounded-[4px] hover:bg-accent-hover">
            {i18n._({ id: "site.email.betSample.cta", message: "Activer le Firm Branding (29 €/mois) →" })}
          </Button>
        </Section>

        <Hr className="border-hairline my-6" />

        <Text className="text-[12.5px] leading-relaxed text-ink-secondary">
          {i18n._({ id: "site.email.betSample.ps", message: "P.S. — La version gratuite garde toutes les vérifications EC3/EC5/EC8. Le branding (logo, page 1, SHA-256, DOCX) est le seul verrou Pro. Vous pouvez tester l'export PDF vectoriel dès maintenant dans le Studio." })}
        </Text>
        <Text className="text-[12.5px] leading-relaxed text-ink-secondary mt-2">
          {i18n._({ id: "site.email.betSample.signature", message: "— L'équipe RDM Studio" })}
        </Text>
      </Section>
    </EmailLayout>
  );
}