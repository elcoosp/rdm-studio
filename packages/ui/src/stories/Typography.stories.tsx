const SCALE: Array<[string, string, string]> = [
  ["micro", "var(--text-micro)", "10px — kicker/eyebrow"],
  ["caption", "var(--text-caption)", "11px — badges, hints"],
  ["body-sm", "var(--text-body-sm)", "12px — dense tables"],
  ["body", "var(--text-body)", "13px — default body"],
  ["title-sm", "var(--text-title-sm)", "14px — section titles"],
  ["kpi", "var(--text-kpi)", "22px — KPI numerals"],
];

export default { title: "Tokens/Typography", parameters: { layout: "padded" } };

export const TypeScale = {
  render: () => (
    <div className="flex w-[420px] flex-col gap-3 bg-panel p-6 rounded-lg border border-hairline">
      {SCALE.map(([token, size, usage]) => (
        <p key={token} style={{ fontSize: size }} className="text-ink-primary">
          <span className="font-data text-ink-muted">{token}</span> — Soutenez vos structures · 1
          234,56
          <span className="ml-2 text-ink-muted" style={{ fontSize: "11px" }}>
            {usage}
          </span>
        </p>
      ))}
      <p className="font-data text-body text-ink-secondary tabular-nums">
        JetBrains Mono tabular-nums : 1 234,567 8 · 0,999 9
      </p>
    </div>
  ),
};
