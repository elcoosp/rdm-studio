import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../../lib/meta";

export const load = defineLoad(() => ({}));

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "Cálculo de viga IPE según Eurocódigo 3 — flexión, cortante y flecha",
    description: "Comprobación completa de una viga metálica IPE 300 según EN 1993-1-1: resistencia plástica Mc,Rd, cortante Vpl,Rd y flecha ELS w ≤ L/500.",
    canonicalPath: "/es/calculo-viga-ipe",
    ogType: "article",
    locale: "es",
    pairedFrPath: "/calcul-poutre-ipe",
    pairedEnPath: "/en/ipe-beam-calculator",
  }),
);
