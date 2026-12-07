import {
  ENGINEERING_CATALOG,
  SECTORS,
  SLUG_ALIASES,
  STEEL_GRADE_355,
  getAllTags,
  getModel,
  getModelsBySector,
  resolveSlug,
} from "../../templates/engineeringCatalog";

export default {
  title: "Templates/EngineeringCatalog",
  tags: ["autodocs"],
  parameters: { layout: "padded" },
};

export const CatalogBySector = {
  render: () => (
    <div className="flex w-[560px] flex-col gap-4 bg-panel p-6 rounded-lg border border-hairline">
      {SECTORS.map((sector) => (
        <section key={sector}>
          <h3 className="font-data text-[11px] font-semibold uppercase tracking-wider text-ink-secondary">
            {sector}
          </h3>
          <ul className="flex flex-col gap-1 text-[12px] text-ink-secondary">
            {getModelsBySector(sector).map((m) => (
              <li key={m.slug}>
                <strong className="text-ink-primary">{m.title}</strong> — {m.slug}
              </li>
            ))}
          </ul>
        </section>
      ))}
    </div>
  ),
};

export const SlugResolution = {
  render: () => (
    <ul className="flex w-[420px] flex-col gap-1 bg-panel p-6 rounded-lg border border-hairline text-[12px] text-ink-secondary">
      {Object.entries(SLUG_ALIASES).map(([alias, canonical]) => (
        <li key={alias} className="font-data">
          {alias} → {resolveSlug(alias)} ({canonical})
        </li>
      ))}
      <li className="text-ink-muted">
        getModel("portal-frame") : {getModel("portal-frame")?.title ?? "?"}
      </li>
      <li className="text-ink-muted">Tags : {getAllTags().join(", ")}</li>
      <li className="text-ink-muted">Nuance acier de référence : {STEEL_GRADE_355}</li>
      <li className="text-ink-muted">Catalogue : {ENGINEERING_CATALOG.length} modèles</li>
    </ul>
  ),
};
