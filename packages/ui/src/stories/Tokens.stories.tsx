
import type { ReactElement } from "react";

const COLOR_GROUPS: Array<{ title: string; colors: Array<[string, string]> }> = [
  {
    title: "Surfaces & hairlines",
    colors: [
      ["canvas", "var(--color-canvas)"],
      ["panel", "var(--color-panel)"],
      ["panel-subtle", "var(--color-panel-subtle)"],
      ["hairline", "var(--color-hairline)"],
      ["hairline-strong", "var(--color-hairline-strong)"],
    ],
  },
  {
    title: "Ink",
    colors: [
      ["ink-primary", "var(--color-ink-primary)"],
      ["ink-secondary", "var(--color-ink-secondary)"],
      ["ink-muted", "var(--color-ink-muted)"],
    ],
  },
  {
    title: "Accent (Deep Cobalt)",
    colors: [
      ["accent", "var(--color-accent)"],
      ["accent-hover", "var(--color-accent-hover)"],
      ["accent-tint", "var(--color-accent-tint)"],
      ["accent-ring", "var(--color-accent-ring)"],
    ],
  },
  {
    title: "FEA thermal spectrum",
    colors: [
      ["tier-1 / min", "var(--color-fea-min)"],
      ["tier-2 / low", "var(--color-fea-low)"],
      ["tier-3 / mid", "var(--color-fea-mid)"],
      ["tier-4 / warn", "var(--color-fea-warn)"],
      ["tier-5 / max", "var(--color-fea-max)"],
    ],
  },
  {
    title: "Status badges",
    colors: [
      ["pass", "var(--color-pass-text)"],
      ["fail", "var(--color-fail-text)"],
      ["warn", "var(--color-warn-text)"],
    ],
  },
];

function Swatch({ name, value }: { name: string; value: string }): ReactElement {
  return (
    <div className="flex items-center gap-2">
      <div
        className="size-8 rounded-sm border border-hairline"
        style={{ backgroundColor: value }}
        aria-label={name}
      />
      <code className="text-[11px] text-ink-secondary">{name}</code>
    </div>
  );
}

export default {
  title: "Tokens/Colors",
  parameters: { layout: "padded" },
};

export const DaylightPalette = {
  name: "Swiss Metrology daylight palette",
  render: () => (
    <div className="flex flex-col gap-6 bg-panel p-6 rounded-lg border border-hairline">
      {COLOR_GROUPS.map((group) => (
        <section key={group.title} className="flex flex-col gap-2">
          <h3 className="font-data text-[11px] font-semibold uppercase tracking-wider text-ink-secondary">
            {group.title}
          </h3>
          <div className="flex flex-wrap gap-4">
            {group.colors.map(([name, value]) => (
              <Swatch key={name} name={name} value={value} />
            ))}
          </div>
        </section>
      ))}
    </div>
  ),
};

export type { ReactElement as _ReactElement };
