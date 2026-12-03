import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../lib/meta";
import { BRAND } from "@rdm-studio/ui/brand";

export const load = defineLoad(() => ({}));

export const meta = defineMeta(() =>
  buildHeadTags({
    title: `${BRAND.name} — Cálculo de estructuras 3D y Eurocódigos en su equipo (Rust/WASM)`,
    description:
      "Estudio local-first de cálculo estructural 3D: motor Timoshenko Rust/WASM, CAD interactivo, comprobaciones EN 1990 → 1999, 41 benchmarks analíticos. Cero nube.",
    canonicalPath: "/es",
    ogType: "website",
    locale: "es",
  }),
);
