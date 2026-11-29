import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../../lib/meta";

export const load = defineLoad(() => ({}));

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "Schiffbau-Transportgestell & Hebetraverse — 3D-Beschleunigungen (ax, ay, az) × g",
    description: "Bemessung eines 12-t-Transportgestells nach EN 1990 + EN 1993-1-1 und DNV-ST-N001 unter 3D-Beschleunigungsfeldern.",
    canonicalPath: "/de/hebetraverse-schiffbau",
    ogType: "article",
    locale: "de",
    pairedFrPath: "/calcul-berceau-levage-naval",
    pairedEnPath: "/en/naval-lifting-cradle",
  }),
);
