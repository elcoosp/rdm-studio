import {
  spectrumColor,
  spectrumGradient,
  spectrumTier,
  spectrumTierLabel,
} from "../viewport/spectrum";

function hex(ratio: number): string {
  const [, , hexValue] = spectrumColor(ratio);
  return hexValue;
}

export default { title: "Tokens/FEA spectrum", parameters: { layout: "padded" } };

export const ThermalSpectrum = {
  render: () => (
    <div className="flex w-[440px] flex-col gap-3 bg-panel p-6 rounded-lg border border-hairline">
      <div className="h-4 rounded-sm" style={{ backgroundImage: spectrumGradient() }} />
      <div className="flex justify-between font-data text-[10px] text-ink-muted">
        <span>0,0 nominal</span>
        <span>0,5 élastique</span>
        <span>1,0 limite</span>
        <span>&gt;1,0 ruine</span>
      </div>
      <div className="flex flex-col gap-1">
        {[0.1, 0.35, 0.65, 0.9, 1.1].map((ratio) => (
          <div key={ratio} className="flex items-center gap-2 font-data text-[11px]">
            <span className="w-10 text-ink-secondary">{ratio.toFixed(2)}</span>
            <span className="h-3 flex-1 rounded-sm" style={{ backgroundColor: hex(ratio) }} />
            <span className="text-ink-muted">
              tier {spectrumTier(ratio)} — {spectrumTierLabel(ratio)}
            </span>
          </div>
        ))}
      </div>
    </div>
  ),
};
