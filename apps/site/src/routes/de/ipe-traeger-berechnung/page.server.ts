import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../../lib/meta";

export const load = defineLoad(() => ({}));

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "IPE-Träger Berechnung nach Eurocode 3 — Biegung, Schub & Durchbiegung",
    description: "Vollständige Bemessung eines IPE-300-Stahlträgers nach EN 1993-1-1: plastisches Moment Mc,Rd, Querkraft Vpl,Rd und Durchbiegung w ≤ L/500.",
    canonicalPath: "/de/ipe-traeger-berechnung",
    ogType: "article",
    locale: "de",
    pairedFrPath: "/calcul-poutre-ipe",
    pairedEnPath: "/en/ipe-beam-calculator",
  }),
);
