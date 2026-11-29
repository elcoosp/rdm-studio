import { I18nProvider } from "@lingui/react";
import { activateSiteLocale, i18n } from "../../../i18n/i18n";
import Page from "../../calcul-poutre-bois-eurocode-5/page";

export default function LocalizedPage(): React.ReactElement {
  activateSiteLocale("de");
  return (
    <I18nProvider i18n={i18n}>
      <Page />
    </I18nProvider>
  );
}
