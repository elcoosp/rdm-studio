import {
  SVG_ACCENT,
  SVG_ACCENT_SOFT,
  SVG_DANGER,
  SVG_GRID,
  SVG_INK,
  SVG_INK_MUTED,
  SVG_OK,
  SVG_SURFACE,
  SVG_WARN,
} from "../../viewport/palette";
import { HeroFallbackSvg, HeroViewport3D } from "../../viewport/HeroViewport3D";
import { SpectralLogoCube } from "../../viewport/SpectralLogoCube";

const PALETTE: Array<[string, string]> = [
  ["SVG_ACCENT", SVG_ACCENT],
  ["SVG_ACCENT_SOFT", SVG_ACCENT_SOFT],
  ["SVG_DANGER", SVG_DANGER],
  ["SVG_OK", SVG_OK],
  ["SVG_WARN", SVG_WARN],
  ["SVG_GRID", SVG_GRID],
  ["SVG_INK", SVG_INK],
  ["SVG_INK_MUTED", SVG_INK_MUTED],
  ["SVG_SURFACE", SVG_SURFACE],
];

export default { title: "Viewport/3D & SVG", tags: ["autodocs"], parameters: { layout: "padded" } };

export const SvgPalette = {
  render: () => (
    <div className="flex w-[320px] flex-col gap-2 bg-panel p-5 rounded-lg border border-hairline">
      {PALETTE.map(([name, value]) => (
        <div key={name} className="flex items-center gap-2">
          <span
            className="size-5 rounded-sm border border-hairline"
            style={{ backgroundColor: value }}
          />
          <code className="text-[11px] text-ink-secondary">
            {name} {value}
          </code>
        </div>
      ))}
    </div>
  ),
};

export const LogoCube = {
  render: () => (
    <div className="h-64 w-64 rounded-lg border border-hairline bg-canvas">
      <SpectralLogoCube />
    </div>
  ),
};

export const HeroPortalFrame = {
  render: () => (
    <div className="h-72 w-[420px] rounded-lg border border-hairline bg-canvas">
      <HeroViewport3D model="portal-frame" loadKN={36} />
    </div>
  ),
};

export const HeroWarrenTrussFallback = {
  render: () => (
    <div className="h-72 w-[420px] rounded-lg border border-hairline bg-canvas">
      <HeroFallbackSvg model="warren-truss" loadKN={72} />
    </div>
  ),
};
