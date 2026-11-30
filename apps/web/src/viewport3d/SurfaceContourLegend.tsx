import { Trans } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import { useLingui } from "@lingui/react/macro";

const SPECTRUM_STOPS: string[] = [
  "rgb(29, 78, 216)",
  "rgb(2, 181, 131)",
  "rgb(6, 115, 81)",
  "rgb(245, 98, 4)",
  "rgb(220, 21, 21)",
];

export interface SurfaceContourLegendProps {
  surfaces: { id: number; thickness: number; material_id: string }[];
  surfaceResult: {
    element_von_mises: number[];
    wood_armer: number[];
    quality: [number, number];
    load_total: [number, number, number];
    area: number;
    peak_uz: number;
    displacements: number[];
  } | null;
  contourQuantity: "von_mises_top" | "von_mises_bottom" | "uz";
  setContourQuantity: (q: "von_mises_top" | "von_mises_bottom" | "uz") => void;
}

export function SurfaceContourLegend({
  surfaces,
  surfaceResult,
  contourQuantity,
  setContourQuantity,
}: SurfaceContourLegendProps) {
  const { i18n } = useLingui();
  const vonMisesTop = surfaceResult?.element_von_mises ?? [];
  const vonMisesBottom = surfaceResult?.element_von_mises ?? [];
  const maxVm = vonMisesTop.length > 0 ? Math.max(...vonMisesTop, 1e-12) : 1e-12;
  const maxUz = surfaceResult?.peak_uz ?? 1e-12;
  const surface = surfaces[0];
  const area = surfaceResult?.area ?? 0;
  const sigmaTop = maxVm / 1e6;
  const sigmaBottom = maxVm / 1e6;
  const uzMm = maxUz * 1000;
  const _locale = i18n.locale;

  return (
    <div
      data-testid="contour-legend"
      className="fixed bottom-24 left-3 z-30 flex w-64 flex-col gap-1.5 rounded-panel border border-hairline bg-panel/95 p-2 backdrop-blur shadow-lg"
    >
      <div className="flex items-center justify-between gap-2">
        <span className="text-[10px] font-semibold text-ink-secondary uppercase tracking-tighter">
          <Trans>Contour</Trans>
        </span>
        <div className="flex gap-0.5">
          <button
            data-testid="contour-quantity-vm-top"
            className={`rounded-[2px] px-1.5 py-0.5 text-[10px] transition-colors ${
              contourQuantity === "von_mises_top"
                ? "bg-accent text-white"
                : "text-ink-secondary hover:bg-panel-subtle"
            }`}
            onClick={() => setContourQuantity("von_mises_top")}
          >
            <Trans>VM sup.</Trans>
          </button>
          <button
            data-testid="contour-quantity-vm-bottom"
            className={`rounded-[2px] px-1.5 py-0.5 text-[10px] transition-colors ${
              contourQuantity === "von_mises_bottom"
                ? "bg-accent text-white"
                : "text-ink-secondary hover:bg-panel-subtle"
            }`}
            onClick={() => setContourQuantity("von_mises_bottom")}
          >
            <Trans>VM inf.</Trans>
          </button>
          <button
            data-testid="contour-quantity-uz"
            className={`rounded-[2px] px-1.5 py-0.5 text-[10px] transition-colors ${
              contourQuantity === "uz"
                ? "bg-accent text-white"
                : "text-ink-secondary hover:bg-panel-subtle"
            }`}
            onClick={() => setContourQuantity("uz")}
          >
            <Trans>uz</Trans>
          </button>
        </div>
      </div>
      <div className="space-y-1.5">
        <div className="flex items-center gap-1">
          <span className="w-3 h-3 rounded bg-blue-500" aria-hidden />
          <span className="font-data text-[11px] text-ink-primary">
            <Trans>Von Mises (face sup.)</Trans>
          </span>
          <span className="ml-auto font-data text-[10px] text-ink-muted">
            {sigmaTop.toFixed(2).replace(".", ",")} MPa
          </span>
        </div>
        <div className="flex items-center gap-1">
          <span className="w-3 h-3 rounded bg-orange-500" aria-hidden />
          <span className="font-data text-[11px] text-ink-primary">
            <Trans>Von Mises (face inf.)</Trans>
          </span>
          <span className="ml-auto font-data text-[10px] text-ink-muted">
            {sigmaBottom.toFixed(2).replace(".", ",")} MPa
          </span>
        </div>
        {contourQuantity === "uz" && (
          <div className="flex items-center gap-1 border-t border-hairline/50 pt-1">
            <span className="w-3 h-3 rounded bg-emerald-500" aria-hidden />
            <span className="font-data text-[11px] text-ink-primary">
              <Trans>Flèche uz (m)</Trans>
            </span>
            <span className="ml-auto font-data text-[10px] text-ink-muted">
              {uzMm.toFixed(3).replace(".", ",")} m
            </span>
          </div>
        )}
        <div className="mt-1 flex items-center gap-1 text-[10px] text-ink-muted">
          <span className="font-data">{surface?.thickness ?? 0} m</span>
          <span className="text-hairline">·</span>
          <span className="font-data">{surface?.material_id}</span>
          <span className="text-hairline">·</span>
          <span className="font-data">{area.toFixed(2)} m²</span>
        </div>
      </div>
      <div className="h-1 mt-1.5 flex gap-0.5">
        {SPECTRUM_STOPS.map((color, i) => (
          <div
            key={i}
            className="h-2 flex-1 rounded"
            style={{ background: color }}
          />
        ))}
      </div>
      <div className="flex justify-between text-[9px] text-ink-muted mt-0.5">
        <span>0</span>
        <span>max</span>
      </div>
    </div>
  );
}
