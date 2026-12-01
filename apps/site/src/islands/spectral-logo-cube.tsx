import { i18n } from "../i18n/i18n";
import { SpectralLogoCube } from "@rdm-studio/ui/viewport";

/**
 * SpectralLogoCube island — thin wrapper around the shared
 * `@rdm-studio/ui/viewport` optical-glass prism emblem (`mode="hero"`). The
 * heavy WebGL/SVG implementation lives in the shared package; this island
 * only injects the site locale title and the `/logo-rdm-studio.png`
 * pre-hydration fallback so the Astro island contract is preserved.
 */
export default function SpectralLogoCubeIsland(): React.ReactElement {
  return (
    <SpectralLogoCube
      mode="hero"
      size={96}
      testId="spectral-logo-cube"
      fallbackSrc="/logo-rdm-studio.png"
      title={i18n._({
        id: "site.hero.cube.title",
        message: "Glisser pour pivoter · Double-clic pour réinitialiser",
      })}
    />
  );
}