import { EurocodeCheckIcon } from "../../icons/EngineeringIcons";
import { MetrologyPane, MetrologySashay } from "../../primitives/sashay";

export default {
  title: "Primitives/MetrologySashay",
  component: MetrologySashay,
  tags: ["autodocs"],
  parameters: { layout: "padded" },
};

/**
 * Workstation multi-pane frame (results-route pattern): a fixed diagram
 * pane plus a fraction-snapping EC3 diagnostic rail. Dragging the edge
 * rests on simple fractions (`opensTo`), `←`/`→` resize on keyboard focus
 * (`aria-valuenow`), and below `40rem` the edges collapse to tabs.
 */
export const DiagramWithEc3Rail = {
  render: () => (
    <MetrologySashay
      className="h-[320px] w-[640px] rounded-lg border border-hairline"
      defaultLayout={[2 / 3]}
    >
      <MetrologyPane id="diagram" title="Diagrammes" focus={2 / 3}>
        <div className="flex h-full flex-col items-center justify-center gap-2 bg-canvas p-4 text-center">
          <EurocodeCheckIcon className="size-8 text-accent" />
          <p className="text-[13px] font-semibold text-ink-primary">Diagrammes My / Vz / N</p>
          <p className="text-[11px] text-ink-muted">
            Voile permanent + neige EN 1991-1-3, combinaison 1,35 G + 1,5 Q
          </p>
        </div>
      </MetrologyPane>
      <MetrologyPane
        id="ec3"
        title="Diagnostic EC3"
        focus={1 / 3}
        opensTo={[1 / 2, 2 / 3, 3 / 4]}
        bar={{
          title: "Filtres de vérification",
          height: "9rem",
          content: (
            <div className="flex flex-wrap gap-1.5 p-2">
              {["Flambement y", "Flambement z", "Section"].map((check) => (
                <button
                  key={check}
                  type="button"
                  aria-pressed="true"
                  className="rounded-sm border border-hairline bg-panel-subtle px-2 py-1 text-[11px] text-ink-primary hover:border-accent hover:text-accent"
                >
                  {check}
                </button>
              ))}
            </div>
          ),
        }}
      >
        <div className="flex h-full flex-col gap-2 p-3">
          <p className="font-data text-[11px] font-semibold text-ink-secondary">
            Vérifications EC3
          </p>
          {[
            ["Flambement y — EN 1993-1-1:6.3.2", 0.74],
            ["Flambement z — EN 1993-1-1:6.3.2", 0.85],
            ["Section — EN 1993-1-1:6.2", 1.25],
          ].map(([label, ratio]) => (
            <div
              key={String(label)}
              className="flex items-center justify-between gap-2 border-b border-hairline pb-1.5"
            >
              <span className="truncate text-[11px] text-ink-secondary">{label}</span>
              <span
                className={`font-data text-[11px] [font-variant-numeric:tabular-nums] ${
                  Number(ratio) > 1 ? "text-fail-text" : "text-pass-text"
                }`}
              >
                {String(Math.round(Number(ratio) * 100)).replace(".", ",")} %
              </span>
            </div>
          ))}
        </div>
      </MetrologyPane>
    </MetrologySashay>
  ),
};
