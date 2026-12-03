import { EmailLayout } from "./_components/EmailLayout";
import {
  EMAIL_TOKENS,
  EmailTitle,
  EmailBodyText,
  EmailCalloutCard,
  EmailIconRow,
  EmailEngineeringIcon,
  type EngineeringGlyph,
} from "./_components/EmailPrimitives";
import { i18n } from "../../../apps/site/src/i18n/i18n";
import type { SiteLocale } from "../../../apps/site/src/lib/i18nRoutes";
import { BRAND } from "@rdm-studio/ui/brand";

interface ProductDiscoveryEmailProps {
  locale: SiteLocale;
  replyTo: string;
}

export function ProductDiscoveryEmail({
  locale,
  replyTo,
}: ProductDiscoveryEmailProps): React.ReactElement {
  const preheader = i18n._({
    id: "site.email.productDiscovery.preheader",
    message:
      "Une question pour orienter notre roadmap : quel contrôle Eurocode vous prend le plus de temps ?",
  });
  const subject = i18n._({
    id: "site.email.productDiscovery.subject",
    message: "Une question rapide sur votre quotidien d'ingénieur structure",
  });

  const topics: Array<{ key: string; glyph: EngineeringGlyph; label: string }> = [
    {
      key: "t1",
      glyph: "steel-joint",
      label: i18n._({
        id: "site.email.productDiscovery.option1",
        message:
          "Joints & connexions EC3-1-8 (base de données profils, groupes de boulons, soudures)",
      }),
    },
    {
      key: "t2",
      glyph: "concrete-footing",
      label: i18n._({
        id: "site.email.productDiscovery.option2",
        message: "Semelles & pieux EC7 (pressions limites, tassements, vérifications ELS/ELU)",
      }),
    },
    {
      key: "t3",
      glyph: "shell-mesh",
      label: i18n._({
        id: "site.email.productDiscovery.option3",
        message:
          "Coques & dalles 3D FEM (dalles, voiles, isocontours Von Mises & moments Wood–Armer)",
      }),
    },
    {
      key: "t4",
      glyph: "load-takedown",
      label: i18n._({
        id: "site.email.productDiscovery.option4",
        message: "Descente de charges (takedown) multi-étages vers les fondations",
      }),
    },
    {
      key: "t5",
      glyph: "beam-segment",
      label: i18n._({
        id: "site.email.productDiscovery.option5",
        message: "Autre workflow ou contrôle normatif (répondez simplement à cet email)",
      }),
    },
  ];

  return (
    <EmailLayout locale={locale} preheader={preheader} badge="ROADMAP · RETOUR BET">
      <EmailTitle>{subject}</EmailTitle>
      <EmailBodyText marginBottom={10}>
        {i18n._({ id: "site.email.productDiscovery.greeting", message: "Bonjour," })}
      </EmailBodyText>
      <EmailBodyText marginBottom={14}>
        {i18n._({
          id: "site.email.productDiscovery.intro",
          message:
            "Je suis l'un des fondateurs de {brandName}. On construit l'outil qu'on aurait voulu avoir quand on faisait des portiques, des poutres bois, des semelles — et qu'on perdait des heures sur des vérifications répétitives ou des exports pas propres.",
          values: { brandName: BRAND.name },
        })}
      </EmailBodyText>
      <EmailBodyText marginBottom={18}>
        {i18n._({
          id: "site.email.productDiscovery.questionLead",
          message: "Une seule question pour qu'on priorise bien :",
        })}{" "}
        <strong style={{ color: EMAIL_TOKENS.inkPrimary }}>
          {i18n._({
            id: "site.email.productDiscovery.questionBold",
            message:
              "quel contrôle Eurocode ou quel workflow vous prend le plus de temps aujourd'hui ?",
          })}
        </strong>
      </EmailBodyText>

      <EmailCalloutCard marginBottom={18}>
        {topics.map((topic, index) => (
          <EmailIconRow
            key={topic.key}
            icon={<EmailEngineeringIcon glyph={topic.glyph} />}
            isLast={index === topics.length - 1}
          >
            {topic.label}
          </EmailIconRow>
        ))}
      </EmailCalloutCard>

      <EmailBodyText marginBottom={14}>
        {i18n._({
          id: "site.email.productDiscovery.replyCall",
          message:
            "Répondez directement à cet email — ça arrive dans ma boîte perso, pas dans un système de ticket. Chaque réponse guide le prochain sprint.",
        })}
      </EmailBodyText>

      <EmailBodyText strong marginBottom={4}>
        {i18n._({
          id: "site.email.productDiscovery.signature",
          message: "— L'équipe {brandName}",
          values: { brandName: BRAND.name },
        })}
      </EmailBodyText>
      <EmailBodyText muted marginBottom={0}>
        {i18n._({
          id: "site.email.productDiscovery.replyToHint",
          message: "Réponse directe : {email}",
          values: { email: replyTo },
        })}
      </EmailBodyText>
    </EmailLayout>
  );
}

ProductDiscoveryEmail.PreviewProps = {
  locale: "fr",
  replyTo: BRAND.founderEmail,
} satisfies ProductDiscoveryEmailProps;

export default ProductDiscoveryEmail;
