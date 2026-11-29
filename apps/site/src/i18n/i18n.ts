import { i18n } from "@lingui/core";
import { messages as messagesFr } from "./locales/fr";
import { messages as messagesEn } from "./locales/en";
import { messages as messagesDe } from "./locales/de";
import { messages as messagesEs } from "./locales/es";
import { localeFromPath, type SiteLocale } from "../lib/i18nRoutes";

i18n.load({ fr: messagesFr, en: messagesEn, de: messagesDe, es: messagesEs });
i18n.activate(typeof window !== "undefined" ? localeFromPath(window.location.pathname) : "fr");

export function activateSiteLocale(locale: SiteLocale): void {
  if (i18n.locale !== locale) i18n.activate(locale);
}

export function currentSiteLocale(): SiteLocale {
  const loc = i18n.locale;
  if (loc === "en" || loc === "de" || loc === "es") return loc;
  return "fr";
}

export { i18n };
export type { SiteLocale };
