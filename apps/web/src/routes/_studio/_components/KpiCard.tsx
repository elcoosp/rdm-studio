// Workstream C — pure presentational extraction from `routes/_studio/results.tsx`.
//
// `KpiCard` is a props-only presentational tile (no hooks, no state, no side
// effects): it renders the label / NumberFlow value / suffix / pass-badge /
// corrective-action / EC3-expand controls for a single KPI on the Step 4
// metrology strip. Extracted verbatim from the 2405-LOC `results.tsx` route so
// the route component owns orchestration while this module owns the tile's
// DOM. The DOM structure, Tailwind classes, `data-testid` attributes
// (`${testId}`, `${testId}-value`, `${testId}-badge`, `upgrade-1click`,
// `ec3-toggle`), `data-value`, i18n fallback strings and the props signature
// are 100 % identical to the inlined original — no behavioural change.
import type { ReactNode } from "react";
import { NumberFlowValue, StatusBadge } from "@rdm-studio/ui/interior";

export function KpiCard({
  label,
  value,
  suffix = "",
  decimals = 2,
  pass,
  passLabels,
  onCorrective,
  expandable,
  expanded,
  onToggleExpand,
  testId,
}: {
  label: ReactNode;
  value: number;
  suffix?: string;
  decimals?: number;
  pass?: boolean;
  passLabels?: { pass: string; fail: string };
  onCorrective?: () => void;
  expandable?: boolean;
  expanded?: boolean;
  onToggleExpand?: () => void;
  testId?: string;
}) {
  return (
    <div
      className={`flex flex-col justify-between rounded-md border px-3 py-2 shadow-[0_1px_2px_rgba(15,23,42,0.03)] ${pass === false ? "border-fail-border bg-fail-bg/20" : "border-hairline bg-panel"}`}
      data-testid={testId}
    >
      <p className="text-[11px] text-ink-muted">{label}</p>
      <p
        className="mt-1 text-[17px] font-semibold text-ink-primary"
        data-testid={testId === undefined ? undefined : `${testId}-value`}
        data-value={value}
      >
        <NumberFlowValue
          value={value}
          format={{ minimumFractionDigits: decimals, maximumFractionDigits: decimals }}
        />
        <span className="font-data text-[12px] text-ink-secondary"> {suffix}</span>
      </p>
      <div className="mt-1 flex flex-wrap items-center gap-1">
        {pass !== undefined ? (
          <StatusBadge tone={pass ? "pass" : "fail"} mono testId={`${testId}-badge`}>
            {pass ? (passLabels?.pass ?? "Conforme EC3") : (passLabels?.fail ?? "Dépassement EC3")}
          </StatusBadge>
        ) : null}
        {onCorrective !== undefined ? (
          <button
            type="button"
            className="rounded bg-accent px-2 py-1 text-[11px] text-white"
            data-testid="upgrade-1click"
            onClick={onCorrective}
          >
            Renforcer (1 clic)
          </button>
        ) : null}
        {expandable === true && onToggleExpand !== undefined ? (
          <button
            type="button"
            aria-expanded={expanded === true}
            data-testid="ec3-toggle"
            className="ml-auto rounded border border-hairline px-1.5 py-0.5 text-[10px] text-ink-secondary"
            onClick={onToggleExpand}
          >
            {expanded === true ? "Replier" : "Détails EC3"}
          </button>
        ) : null}
      </div>
    </div>
  );
}
