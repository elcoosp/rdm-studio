import { Row, Column, Text } from "react-email";
import { EmailLayout, buildAppOrigin } from "./_components/EmailLayout";
import {
  EMAIL_TOKENS,
  EmailTitle,
  EmailSectionHeading,
  EmailBodyText,
  EmailCalloutCard,
  EmailIconRow,
  EmailCtaButton,
  EmailEngineeringIcon,
  type EngineeringGlyph,
} from "./_components/EmailPrimitives";
import { i18n } from "../../../apps/site/src/i18n/i18n";
import type { SiteLocale } from "../../../apps/site/src/lib/i18nRoutes";
import { BRAND } from "@rdm-studio/ui/brand";

interface StarterKitEmailProps {
  locale: SiteLocale;
  role: "steel_ec3" | "timber_ec5" | "seismic_ec8" | "shells_fem";
  studioTemplateUrl: string;
}

const ROLE_GLYPHS: Record<StarterKitEmailProps["role"], EngineeringGlyph> = {
  steel_ec3: "portal-frame",
  timber_ec5: "timber-beam",
  seismic_ec8: "seismic-wave",
  shells_fem: "shell-mesh",
};

function roleLabel(role: StarterKitEmailProps["role"]): string {
  switch (role) {
    case "steel_ec3":
      return i18n._({ id: "site.leadMagnet.role.steel", message: "Charpente métallique (EC3)" });
    case "timber_ec5":
      return i18n._({ id: "site.leadMagnet.role.timber", message: "Structure bois (EC5)" });
    case "seismic_ec8":
      return i18n._({
        id: "site.leadMagnet.role.seismic",
        message: "Sismique & Fondations (EC7/EC8)",
      });
    case "shells_fem":
      return i18n._({ id: "site.leadMagnet.role.shells", message: "Coques & Plaques FEM 2D" });
  }
}

export function templateHint(role: StarterKitEmailProps["role"]): string {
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

export function StarterKitEmail({
  locale,
  role,
  studioTemplateUrl,
}: StarterKitEmailProps): React.ReactElement {
  const preheader = i18n._({
    id: "site.email.starterKit.preheader",
    message: "Votre kit de démarrage Eurocodes + 5 modèles .rdm — prêt à calculer",
  });
  const subject = i18n._({
    id: "site.email.starterKit.subject",
    message: "Kit Eurocodes débloqué : aide-mémoire + 5 modèles .rdm",
  });
  const roleIcon = <EmailEngineeringIcon glyph={ROLE_GLYPHS[role]} size={22} />;
  const tip1Icon = <EmailEngineeringIcon glyph="command-magnet" />;
  const tip2Icon = <EmailEngineeringIcon glyph="section-cut" />;
  const tip3Icon = <EmailEngineeringIcon glyph="report-doc" />;

  return (
    <EmailLayout locale={locale} preheader={preheader} badge="STARTER KIT · 5 .RDM">
      <EmailTitle>{subject}</EmailTitle>
      <EmailBodyText marginBottom={10}>
        {i18n._({ id: "site.email.starterKit.greeting", message: "Bonjour," })}
      </EmailBodyText>
      <EmailBodyText marginBottom={18}>
        {i18n._({
          id: "site.email.starterKit.intro",
          message:
            "Voici votre pack de démarrage Eurocodes — l'aide-mémoire technique (flambement, déversement, spectre sismique EN 1998-1, semelles EN 1997-1) et 5 modèles .rdm prêts à ouvrir dans {brandName}.",
          values: { brandName: BRAND.name },
        })}
      </EmailBodyText>

      <EmailCalloutCard marginBottom={18}>
        <Row>
          <Column style={{ width: "36px", verticalAlign: "top", paddingTop: "2px" }}>
            {roleIcon}
          </Column>
          <Column style={{ verticalAlign: "top" }}>
            <Text
              style={{
                fontFamily: EMAIL_TOKENS.fontMono,
                fontSize: "11px",
                fontWeight: 600,
                color: EMAIL_TOKENS.accent,
                margin: "0 0 4px 0",
              }}
            >
              {i18n._({
                id: "site.email.starterKit.attachment",
                message: "Pièce jointe : {slug}-eurocode-starter-kit.json",
                values: { slug: BRAND.slug },
              })}
            </Text>
            <Text
              style={{ fontSize: "12.5px", color: EMAIL_TOKENS.inkPrimary, margin: "0 0 4px 0" }}
            >
              {i18n._({
                id: "site.email.starterKit.standards",
                message:
                  "Normes couvertes : EN 1990, EN 1991-1-1/1-3/1-4, EN 1993-1-1/1-8, EN 1995-1-1, EN 1997-1, EN 1998-1",
              })}
            </Text>
            <Text style={{ fontSize: "12px", color: EMAIL_TOKENS.inkSecondary, margin: 0 }}>
              {i18n._({
                id: "site.email.starterKit.roleHint",
                message: "Discipline sélectionnée : {role}",
                values: { role: roleLabel(role) },
              })}
            </Text>
          </Column>
        </Row>
      </EmailCalloutCard>

      <EmailCtaButton href={studioTemplateUrl}>
        {i18n._({
          id: "site.email.starterKit.openTemplate",
          message: "Ouvrir le modèle {template} dans le Studio",
          values: { template: templateHint(role) },
        })}
      </EmailCtaButton>

      <EmailSectionHeading>
        {i18n._({
          id: "site.email.starterKit.tipsTitle",
          message: "3 outils clés pour vos premiers calculs",
        })}
      </EmailSectionHeading>

      <EmailCalloutCard padding="12px 14px" marginBottom={10}>
        <EmailIconRow isLast icon={tip1Icon}>
          <strong style={{ color: EMAIL_TOKENS.inkPrimary }}>
            {i18n._({
              id: "site.email.starterKit.tip1.title",
              message: "Ctrl+K / Cmd+K — Command Palette",
            })}
          </strong>{" "}
          {i18n._({
            id: "site.email.starterKit.tip1.desc",
            message:
              "Accès instantané à toutes les actions (nouveau modèle, vérifications EC3/EC5, export PDF, édition branding).",
          })}
        </EmailIconRow>
      </EmailCalloutCard>

      <EmailCalloutCard padding="12px 14px" marginBottom={10}>
        <EmailIconRow isLast icon={tip2Icon}>
          <strong style={{ color: EMAIL_TOKENS.inkPrimary }}>
            {i18n._({
              id: "site.email.starterKit.tip2.title",
              message: "CalcTrace — Formules & clauses Eurocode",
            })}
          </strong>{" "}
          {i18n._({
            id: "site.email.starterKit.tip2.desc",
            message:
              "Chaque résultat affiche la formule complète, les valeurs numériques et la référence normative cliquable — prêt pour le contrôleur.",
          })}
        </EmailIconRow>
      </EmailCalloutCard>

      <EmailCalloutCard padding="12px 14px" marginBottom={18}>
        <EmailIconRow isLast icon={tip3Icon}>
          <strong style={{ color: EMAIL_TOKENS.inkPrimary }}>
            {i18n._({
              id: "site.email.starterKit.tip3.title",
              message: "Export PDF vectoriel & Word (.docx)",
            })}
          </strong>{" "}
          {i18n._({
            id: "site.email.starterKit.tip3.desc",
            message:
              "Génération A4 vectorielle native avec polices embarquées (Inter + JetBrains Mono), sans dépendance cloud.",
          })}
        </EmailIconRow>
      </EmailCalloutCard>

      <EmailBodyText marginBottom={8}>
        {i18n._({
          id: "site.email.starterKit.closing",
          message:
            "Bon calcul, et n'hésitez pas à répondre à cet email si vous avez une question technique — je lis chaque message.",
        })}
      </EmailBodyText>
      <EmailBodyText strong marginBottom={0}>
        {i18n._({
          id: "site.email.starterKit.signature",
          message: "— L'équipe {brandName}",
          values: { brandName: BRAND.name },
        })}
      </EmailBodyText>
    </EmailLayout>
  );
}

StarterKitEmail.PreviewProps = {
  locale: "fr",
  role: "steel_ec3",
  studioTemplateUrl: `${buildAppOrigin()}/geometry?template=portal-frame&lang=fr`,
} satisfies StarterKitEmailProps;

export default StarterKitEmail;
