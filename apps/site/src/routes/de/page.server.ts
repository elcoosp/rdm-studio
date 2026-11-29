import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../lib/meta";

export const load = defineLoad(() => ({}));

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "RDM Studio — 3D-Statik & Eurocode-Bemessung lokal im Browser (Rust/WASM)",
    description: "Lokale 3D-Tragwerksplanung: Timoshenko-Rust/WASM-Löser, interaktives CAD, EN 1990 → 1999 Nachweise, 49 analytische Benchmarks, Vektor-Statikbericht. Null Cloud.",
    canonicalPath: "/de",
    ogType: "website",
    locale: "de",
    pairedFrPath: "/",
    pairedEnPath: "/en",
  }),
);
