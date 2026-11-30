import { Container, Section, Heading, Text, Button, Hr } from "@react-email/components";
import { EmailLayout } from "./EmailLayout";
import { i18n } from "../i18n/i18n";
import type { SiteLocale } from "../lib/i18nRoutes";

interface StarterKitEmailProps {
  locale: SiteLocale;
  role: "steel_ec3" | "timber_ec5" | "seismic_ec8" | "shells_fem";
  studioTemplateUrl: string;
}

function roleLabel(role: StarterKitEmailProps["role"], locale: SiteLocale): string {
  switch (role) {
    case "steel_ec3":
      return i18n._({ id: "site.leadMagnet.role.steel", message: "Charpente métallique (EC3)" });
    case "timber_ec5":
      return i18n._({ id: "site.leadMagnet.role.timber", message: "Structure bois (EC5)" });
    case "seismic_ec8":
      return i18n._({ id: "site.leadMagnet.role.seismic", message: "Sismique & Fondations (EC7/EC8)" });
    case "shells_fem":
      return i18n._({ id: "site.leadMagnet.role.shells", message: "Coques & Plaques FEM 2D" });
  }
}

function templateHint(role: StarterKitEmailProps["role"]): string {
  switch (role) {
    case "steel_ec3":
      return "portal-frame";
    case "timber_ec5":
      return "continuous-beam";
    case "seismic_ec8":
      return "naval-cradle";
    case "shells_fem":
      return "warren-truss";
  }
}

export function StarterKitEmail({ locale, role, studioTemplateUrl }: StarterKitEmailProps): React.ReactElement {
  const preheader = i18n._({ id: "site.email.starterKit.preheader", message: "Votre kit de démarrage Eurocodes + 5 modèles .rdm — prêt à calculer" });
  const subject = i18n._({ id: "site.email.starterKit.subject", message: "Kit Eurocodes débloqué : aide-mémoire + 5 modèles .rdm" });

  return (
    <EmailLayout locale={locale} preheader={preheader}>
      <Section className="p-6 sm:p-8">
        <Heading as="h1" className="text-[22px] font-semibold leading-7 tracking-tight text-ink-primary mb-3">
          {subject}
        </Heading>
        <Text className="text-[13.5px] leading-relaxed text-ink-secondary mb-4">
          {i18n._({ id: "site.email.starterKit.greeting", message: "Bonjour," })}
        </Text>
        <Text className="text-[13.5px] leading-relaxed text-ink-secondary mb-4">
          {i18n._({
            id: "site.email.starterKit.intro",
            message: "Voici votre pack de démarrage Eurocodes — l'aide-mémoire technique (flambement, déversement, spectre sismique EN 1998-1, semelles EN 1997-1) et 5 modèles .rdm prêts à ouvrir dans RDM Studio.",
          })}
        </Text>

        <Section className="mb-4 p-4 bg-canvas border border-hairline rounded-[6px]">
          <Text className="font-mono text-[11px] text-ink-secondary mb-2">
            {i18n._({ id: "site.email.starterKit.attachment", message: "Pièce jointe : rdm-studio-eurocode-starter-kit.json" })}
          </Text>
          <Text className="text-[12.5px] text-ink-primary">
            {i18n._({ id: "site.email.starterKit.standards", message: "Normes couvertes : EN 1990, EN 1991-1-1/1-3/1-4, EN 1993-1-1/1-8, EN 1995-1-1, EN 1997-1, EN 1998-1" })}
          </Text>
        </Section>

        <Text className="text-[13.5px] leading-relaxed text-ink-secondary mb-2">
          {i18n._({
            id: "site.email.starterKit.roleHint",
            message: "Vous avez sélectionné « {role} ». Le modèle recommandé pour démarrer :",
            values: { role: roleLabel(role, locale) },
          })}
        </Text>

        <Section className="text-center my-6">
          <Button href={studioTemplateUrl} className="bg-accent text-white font-semibold text-[13px] px-5 py-2.5 rounded-[4px] hover:bg-accent-hover">
            {i18n._({
              id: "site.email.starterKit.openTemplate",
              message: "Ouvrir le modèle {template} dans le Studio →",
              values: { template: templateHint(role) },
            })}
          </Button>
        </Section>

        <Hr className="border-hairline my-6" />

        <Heading as="h2" className="text-[16px] font-semibold text-ink-primary mb-3">
          {i18n._({ id: "site.email.starterKit.tipsTitle", message: "3 astuces productivité pour vos premiers calculs" })}
        </Heading>

        <Section className="mb-3 text-[12.5px] leading-relaxed text-ink-secondary">
          <Text>
            <strong>{i18n._({ id: "site.email.starterKit.tip1.title", message: "⌘K — Command Palette" })}</strong>{" "}
            {i18n._({ id: "site.email.starterKit.tip1.desc", message: "Accès instantané à toutes les actions (nouveau modèle, vérifications EC3/EC5, export PDF, édition branding)." })}
          </Text>
        </Section>
        <Section className="mb-3 text-[12.5px] leading-relaxed text-ink-secondary">
          <Text>
            <strong>{i18n._({ id: "site.email.starterKit.tip2.title", message: "📐 CalcTrace (KaTeX)" })}</strong>{" "}
            {i18n._({ id: "site.email.starterKit.tip2.desc", message: "Chaque résultat affiche la formule complète, les valeurs numériques et la référence normative cliquable — prêt pour le contrôleur." })}
          </Text>
        </Section>
        <Section className="text-[12.5px] leading-relaxed text-ink-secondary">
          <Text>
            <strong>{i18n._({ id: "site.email.starterKit.tip3.title", message: "📄 Vector PDF (Takumi)" })}</strong>{" "}
            {i18n._({ id: "site.email.starterKit.tip3.desc", message: "Export A4 vectoriel natif avec polices embarquées (Inter + JetBrains Mono), sans dépendance cloud." })}
          </Text>
        </Section>

        <Hr className="border-hairline my-6" />

        <Text className="text-[12.5px] leading-relaxed text-ink-secondary">
          {i18n._({ id: "site.email.starterKit.closing", message: "Bon calcul, et n'hésitez pas à répondre à cet email si vous avez une question technique — je lis chaque message." })}
        </Text>
        <Text className="text-[12.5px] leading-relaxed text-ink-secondary mt-2">
          {i18n._({ id: "site.email.starterKit.signature", message: "— L'équipe RDM Studio" })}
        </Text>
      </Section>
    </EmailLayout>
  );
}