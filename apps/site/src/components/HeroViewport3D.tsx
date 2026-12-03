import { i18n } from "../i18n/i18n";
import {
  HeroViewport3D as SharedHeroViewport3D,
  HeroFallbackSvg as SharedHeroFallbackSvg,
  type HeroModel,
  type HeroViewport3DProps,
} from "@rdm-studio/ui/viewport";

/**
 * Site wrapper around the shared `@rdm-studio/ui/viewport` hero stage. The
 * shared component is i18n-agnostic; this wrapper injects the Lingui
 * singleton so the SVG fallback caption and aria-label resolve in the active
 * site locale at render time.
 */

export type { HeroModel };

function withSiteI18n(props: HeroViewport3DProps): HeroViewport3DProps {
  return {
    ...props,
    ariaLabel: i18n._({ id: "site.hero.svg.aria", message: "Schéma structurel" }),
    fallbackText: (load: number) =>
      i18n._({
        id: "site.hero.svg.fallback",
        message: "q = {load} kN · Vue 3D indisponible (WebGL) — schéma de secours",
        values: { load },
      }),
  };
}

export function HeroViewport3D(props: HeroViewport3DProps): React.ReactElement {
  return <SharedHeroViewport3D {...withSiteI18n(props)} />;
}

export function HeroFallbackSvg(props: HeroViewport3DProps): React.ReactElement {
  return <SharedHeroFallbackSvg {...withSiteI18n(props)} />;
}
