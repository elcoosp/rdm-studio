import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../../lib/meta";

export const load = defineLoad(() => ({}));

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "Brettschichtholzträger Berechnung nach Eurocode 5 — GL24h, kmod & Kriechen kdef",
    description: "Tragfähigkeits- und Gebrauchstauglichkeitsnachweis eines BSH-Trägers GL24h nach EN 1995-1-1 inklusive Anfangs- und Enddurchbiegung.",
    canonicalPath: "/de/holzbalken-eurocode-5",
    ogType: "article",
    locale: "de",
    pairedFrPath: "/calcul-poutre-bois-eurocode-5",
    pairedEnPath: "/en/timber-beam-eurocode-5",
  }),
);
