import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../../lib/meta";

export const load = defineLoad(() => ({}));

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "Hallenrahmen Berechnung nach Eurocode 3 — Knicken & Theorie II. Ordnung (P-Δ)",
    description: "Bemessung einer Rahmenstütze HEA 200 nach EN 1993-1-1: Biegeknicken χy (§6.3.1), Interaktion 6.61 und Verzweigungslastfaktor αcr (P-Δ).",
    canonicalPath: "/de/rahmen-eurocode-3",
    ogType: "article",
    locale: "de",
    pairedFrPath: "/calcul-portique-eurocode-3",
    pairedEnPath: "/en/portal-frame-eurocode-3",
  }),
);
