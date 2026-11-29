import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../lib/meta";

export const load = defineLoad(() => ({}));

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "RDM Studio — Cálculo de estructuras 3D y Eurocódigos en su equipo (Rust/WASM)",
    description: "Estudio local-first de cálculo estructural 3D: motor Timoshenko Rust/WASM, CAD interactivo, comprobaciones EN 1990 → 1999, 49 benchmarks analíticos. Cero nube.",
    canonicalPath: "/es",
    ogType: "website",
    locale: "es",
    pairedFrPath: "/",
    pairedEnPath: "/en",
  }),
);
