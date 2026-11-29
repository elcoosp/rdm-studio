import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../../lib/meta";

export const load = defineLoad(() => ({}));

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "Cálculo de pórtico según Eurocódigo 3 — pandeo e interacción 6.61 (P-Δ)",
    description: "Comprobación de pilar de pórtico HEA 200 según EN 1993-1-1: pandeo χy (§6.3.1), interacción 6.61 y sensibilidad de segundo orden αcr (P-Δ).",
    canonicalPath: "/es/portico-eurocode-3",
    ogType: "article",
    locale: "es",
    pairedFrPath: "/calcul-portique-eurocode-3",
    pairedEnPath: "/en/portal-frame-eurocode-3",
  }),
);
