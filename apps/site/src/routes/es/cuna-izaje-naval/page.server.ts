import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../../lib/meta";

export const load = defineLoad(() => ({}));

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "Cálculo de cuna de izaje naval — aceleraciones 3D (ax, ay, az) × g y S355",
    description: "Dimensionamiento de una cuna de transporte/izaje de 12 t según EN 1990 + EN 1993-1-1 y DNV-ST-N001 con campos de aceleración 3D.",
    canonicalPath: "/es/cuna-izaje-naval",
    ogType: "article",
    locale: "es",
    pairedFrPath: "/calcul-berceau-levage-naval",
    pairedEnPath: "/en/naval-lifting-cradle",
  }),
);
