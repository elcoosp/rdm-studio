import {
  BRAND,
  BRAND_GITHUB_URL,
  BRAND_HOSTS,
  BRAND_URLS,
  brandAccentHex,
  brandDisplayName,
  brandLegalFooter,
  buildUtmUrl,
  formatFromHeader,
} from "../../brand";

export default { title: "Brand/Identity", tags: ["autodocs"], parameters: { layout: "padded" } };

export const Identity = {
  render: () => (
    <div className="flex w-[520px] flex-col gap-2 bg-panel p-6 rounded-lg border border-hairline font-data text-[11px] text-ink-secondary">
      <p>
        <strong className="text-ink-primary">name</strong> : {BRAND.name}
      </p>
      <p>
        <strong className="text-ink-primary">slug</strong> : {BRAND.slug}
      </p>
      <p>
        <strong className="text-ink-primary">founderEmail</strong> : {BRAND.founderEmail}
      </p>
      <p>
        <strong className="text-ink-primary">licensePrefix</strong> : {BRAND.licensePrefix}
      </p>
      <p>
        <strong className="text-ink-primary">logoPath</strong> : {BRAND.logoPath}
      </p>
      <p>
        <strong className="text-ink-primary">BRAND_URLS</strong> : {JSON.stringify(BRAND_URLS)}
      </p>
      <p>
        <strong className="text-ink-primary">BRAND_HOSTS</strong> : {JSON.stringify(BRAND_HOSTS)}
      </p>
      <p>
        <strong className="text-ink-primary">BRAND_GITHUB_URL</strong> : {BRAND_GITHUB_URL}
      </p>
    </div>
  ),
};

export const Helpers = {
  render: () => (
    <ul className="flex w-[520px] flex-col gap-2 bg-panel p-6 rounded-lg border border-hairline font-data text-[11px] text-ink-secondary">
      <li>display : {brandDisplayName()}</li>
      <li>accent : {brandAccentHex()}</li>
      <li>from : {formatFromHeader()}</li>
      <li>
        utm :{" "}
        {buildUtmUrl(BRAND_URLS.app, {
          utmSource: "github",
          utmMedium: "docs",
          utmCampaign: "storybook",
        })}
      </li>
      <li className="max-w-full truncate">footer : {brandLegalFooter(null, `© ${BRAND.name}`)}</li>
    </ul>
  ),
};
