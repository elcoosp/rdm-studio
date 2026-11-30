import { Container, Section, Heading, Text, Hr } from "@react-email/components";
import { EmailLayout } from "./EmailLayout";
import { i18n } from "../i18n/i18n";
import type { SiteLocale } from "../lib/i18nRoutes";

interface ProductDiscoveryEmailProps {
  locale: SiteLocale;
  replyTo: string;
}

export function ProductDiscoveryEmail({ locale, replyTo }: ProductDiscoveryEmailProps): React.ReactElement {
  const preheader = i18n._({ id: "site.email.productDiscovery.preheader", message: "Une question pour orienter notre roadmap : quel contrôle Eurocode vous prend le plus de temps ?" });
  const subject = i18n._({ id: "site.email.productDiscovery.subject", message: "Une question rapide sur votre quotidien d'ingénieur structure" });

  return (
    <EmailLayout locale={locale} preheader={preheader}>
      <Section className="p-6 sm:p-8">
        <Heading as="h1" className="text-[22px] font-semibold leading-7 tracking-tight text-ink-primary mb-3">
          {subject}
        </Heading>
        <Text className="text-[13.5px] leading-relaxed text-ink-secondary mb-4">
          {i18n._({ id: "site.email.productDiscovery.greeting", message: "Bonjour," })}
        </Text>
        <Text className="text-[13.5px] leading-relaxed text-ink-secondary mb-4">
          {i18n._({
            id: "site.email.productDiscovery.intro",
            message: "Je suis l'un des fondateurs de RDM Studio. On construit l'outil qu'on aurait voulu avoir quand on faisait des portiques, des poutres bois, des semelles — et qu'on perdait des heures sur des vérifications répétitives ou des exports pas propres.",
          })}
        </Text>
        <Text className="text-[13.5px] leading-relaxed text-ink-secondary mb-4">
          {i18n._({
            id: "site.email.productDiscovery.question",
            message: "Une seule question pour qu'on priorise bien : <strong>quel contrôle Eurocode ou quel workflow vous prend le plus de temps aujourd'hui ?</strong>"
          })}
        </Text>

        <Section className="mb-4 p-4 bg-canvas border border-hairline rounded-[6px]">
          <Section className="text-[12.5px] leading-relaxed text-ink-secondary">
            <Text className="mb-2">• {i18n._({ id: "site.email.productDiscovery.option1", message: "Joints & connexions EC3-1-8 (base de données profils, groupes de boulons, soudures)" })}</Text>
            <Text className="mb-2">• {i18n._({ id: "site.email.productDiscovery.option2", message: "Semelles & pieux EC7 (pressions limites, tassements, vérifications ELS/ELU)" })}</Text>
            <Text className="mb-2">• {i18n._({ id: "site.email.productDiscovery.option3", message: "Coques & plaques 2D FEM (dalles, voiles, coques cylindriques — maillage, combinaisons)" })}</Text>
            <Text className="mb-2">• {i18n._({ id: "site.email.productDiscovery.option4", message: "Reprise de charges (takedown) multi-étages → fondations" })}</Text>
            <Text>• {i18n._({ id: "site.email.productDiscovery.option5", message: "Autre (répondez simplement à cet email)" })}</Text>
          </Section>
        </Section>

        <Text className="text-[13.5px] leading-relaxed text-ink-secondary mb-4">
          {i18n._({
            id: "site.email.productDiscovery.replyCall",
            message: "Répondez directement à cet email — ça arrive dans ma boîte perso, pas dans un système de ticket. Chaque réponse guide le prochain sprint."
          })}
        </Text>

        <Hr className="border-hairline my-6" />

        <Text className="text-[12.5px] leading-relaxed text-ink-secondary">
          {i18n._({ id: "site.email.productDiscovery.signature", message: "— L'équipe RDM Studio" })}
        </Text>
        <Text className="font-mono text-[11px] text-ink-muted mt-4">
          {i18n._({ id: "site.email.productDiscovery.replyToHint", message: "Réponse directe → {email}", values: { email: replyTo } })}
        </Text>
      </Section>
    </EmailLayout>
  );
}