import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../../lib/meta";

export const load = defineLoad(() => ({}));

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "Cálculo de viga de madera laminada según Eurocódigo 5 — GL24h, kmod y fluencia",
    description: "Comprobación de viga de madera laminada encolada GL24h según EN 1995-1-1: flexión fm,d, cortante fv,d y flechas con fluencia kdef.",
    canonicalPath: "/es/viga-madera-eurocode-5",
    ogType: "article",
    locale: "es",
    pairedFrPath: "/calcul-poutre-bois-eurocode-5",
    pairedEnPath: "/en/timber-beam-eurocode-5",
  }),
);
