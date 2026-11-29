import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../../lib/meta";

export const load = defineLoad(() => ({}));

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "Información legal y privacidad RGPD — RDM Studio",
    description: "Marco legal de la edición Open Source (0 €) y la opción Branding de Estudio (29 €/mes), privacidad RGPD (0 bytes en la nube) y cláusula técnica.",
    canonicalPath: "/es/legal",
    ogType: "website",
    locale: "es",
    pairedFrPath: "/legal",
    pairedEnPath: "/en/legal",
  }),
);
