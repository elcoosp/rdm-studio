import { Html, Head, Body, Container, Section, Text, Hr, Preview, Tailwind } from "@react-email/components";
import { activateSiteLocale, i18n } from "../i18n/i18n";
import type { SiteLocale } from "../lib/i18nRoutes";

interface EmailLayoutProps {
  locale: SiteLocale;
  preheader: string;
  children: React.ReactNode;
}

export function EmailLayout({ locale, preheader, children }: EmailLayoutProps): React.ReactElement {
  activateSiteLocale(locale);

  return (
    <Html lang={locale}>
      <Head>
        <meta charSet="utf-8" />
        <meta name="viewport" content="width=device-width, initial-scale=1" />
      </Head>
      <Preview>{preheader}</Preview>
      <Body className="bg-canvas text-ink-primary font-sans antialiased">
        <Tailwind>
          <Container className="w-full max-w-[600px] mx-auto px-4 py-8">
            <Section className="bg-panel border border-hairline rounded-[8px] overflow-hidden">
              {children}
            </Section>
            <Section className="mt-6 text-center">
              <Text className="text-[11px] text-ink-muted font-mono leading-relaxed">
                <p>{i18n._({ id: "site.email.footer.localFirst", message: "RDM Studio — Local-first structural engineering. Zero cloud. Your models, your data." })}</p>
                <p>{i18n._({ id: "site.email.footer.unsubscribe", message: "Vous ne souhaitez plus recevoir ces emails ? <a href=\"{{unsubscribe}}\" class=\"text-accent underline\">Se désinscrire</a>.", values: { unsubscribe: "{{unsubscribe_url}}" } })}</p>
              </Text>
            </Section>
          </Container>
        </Tailwind>
      </Body>
    </Html>
  );
}