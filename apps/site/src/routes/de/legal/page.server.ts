import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../../lib/meta";

export const load = defineLoad(() => ({}));

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "Rechtliche Hinweise & DSGVO-Datenschutz — RDM Studio",
    description: "Rechtlicher Rahmen der Open-Source-Edition (0 €) und der Kanzlei-Branding-Option (29 €/Monat), DSGVO-Datenschutz (0 Byte Cloud) und Haftungsklausel.",
    canonicalPath: "/de/legal",
    ogType: "website",
    locale: "de",
    pairedFrPath: "/legal",
    pairedEnPath: "/en/legal",
  }),
);
