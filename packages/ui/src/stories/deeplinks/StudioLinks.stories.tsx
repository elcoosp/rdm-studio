import {
  SITE_LOCALES,
  buildStudioUrl,
  buildTryInStudioUrl,
  studioLinks,
} from "../../deeplinks/studioLinks";

const APP = "https://app.rdm-studio.dev";

export default {
  title: "Deeplinks/StudioLinks",
  tags: ["autodocs"],
  parameters: { layout: "padded" },
};

export const BuiltLinks = {
  render: () => (
    <ul className="flex w-[560px] flex-col gap-2 bg-panel p-6 rounded-lg border border-hairline font-data text-[11px] text-ink-secondary">
      {SITE_LOCALES.map((locale) => (
        <li key={locale}>
          {locale} ·{" "}
          {buildStudioUrl({
            baseUrl: APP,
            step: "geometry",
            template: "portal-frame",
            lang: locale,
          })}
        </li>
      ))}
      <li>
        try-in-studio :{" "}
        {buildTryInStudioUrl({ baseUrl: APP, template: "warren-truss", lang: "en" })}
      </li>
      <li>results : {studioLinks.results(APP, { combo: "ULS:0", scale: "auto", sls: 250 })}</li>
      <li>report : {studioLinks.report(APP, "case-42")}</li>
      <li>optimizer : {studioLinks.optimizer(APP)}</li>
      <li>diagrams3d : {studioLinks.diagrams3d(APP)}</li>
    </ul>
  ),
};
