
const RADII: Array<[string, string]> = [
  ["badge (2px)", "var(--radius-badge)"],
  ["control (4px)", "var(--radius-control)"],
  ["md (6px)", "var(--radius-md)"],
  ["lg / card / overlay (8px)", "var(--radius-lg)"],
  ["sheet-top (16px)", "var(--radius-sheet-top)"],
];
const SPACES = ["1", "2", "3", "4", "5", "6", "8", "10", "12"];

export default { title: "Tokens/Radii & spacing", parameters: { layout: "padded" } };

export const Radii = {
  render: () => (
    <div className="flex flex-wrap items-end gap-4 bg-panel p-6 rounded-lg border border-hairline">
      {RADII.map(([name, radius]) => (
        <div key={name} className="flex flex-col items-center gap-1">
          <div
            className="size-12 border-2 border-accent bg-accent-tint"
            style={{ borderRadius: radius }}
          />
          <code className="text-[10px] text-ink-secondary">{name}</code>
        </div>
      ))}
    </div>
  ),
};

export const SpacingScale = {
  render: () => (
    <div className="flex flex-col gap-2 bg-panel p-6 rounded-lg border border-hairline">
      {SPACES.map((step) => (
        <div key={step} className="flex items-center gap-3">
          <code className="w-10 text-[11px] text-ink-muted">space-{step}</code>
          <div
            className="h-3 bg-accent/70"
            style={{ width: `var(--space-${step})` }}
          />
        </div>
      ))}
    </div>
  ),
};
