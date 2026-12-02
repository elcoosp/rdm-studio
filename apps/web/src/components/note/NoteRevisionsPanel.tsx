import { useState, type ReactElement } from "react";
import { useLingui } from "@lingui/react/macro";
import { Trans } from "@lingui/react/macro";
import { toast } from "sonner";
import { Snowflake } from "lucide-react";
import { LoadingButton, StatusBadge } from "@rdm-studio/ui/interior";
import { formatNumber } from "@rdm-studio/ui";
import { Input } from "@/components/ui/input";
import {
  SelectContent,
  SelectItem,
  SelectRoot,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { useProjectStore } from "@/state/projectStore";
import { useNoteSettingsStore, type RevisionIndexData } from "@/state/noteStore";
import { feaClient, type EvolutionDto } from "@/wasmBridge/workerClient";
import { freezeSnapshot } from "./noteRequest";

/**
 * M20.14 / M20.15 — revision indices & the automatic « tableau des
 * évolutions »: freezing an indice snapshots the model (inputs, η map,
 * mass, reactions) under the current canonical hash; diffing two indices
 * runs the ENGINE `note_revision_diff` (changed inputs, η shifts > 1 %,
 * mass and reaction changes) and renders the rows — no diff logic in TS.
 */

/** Next indice letter: A → B → … → Z → AA (mirrors the Rust ledger). */
function nextIndice(ledger: RevisionIndexData[]): string {
  const last = ledger.at(-1)?.indice ?? "";
  if (last === "") return "A";
  const bytes = [...last].map((c) => c.charCodeAt(0));
  let carry = true;
  for (let i = bytes.length - 1; i >= 0 && carry; i--) {
    const byte = bytes[i] ?? 65;
    if (byte === 90) {
      bytes[i] = 65;
    } else {
      bytes[i] = byte + 1;
      carry = false;
    }
  }
  if (carry) bytes.unshift(65);
  return String.fromCharCode(...bytes);
}

const KIND_LABELS: Record<EvolutionDto["kind"], { fr: string; en: string }> = {
  changed_input: { fr: "Donnée modifiée", en: "Changed input" },
  eta_shift: { fr: "Évolution η", en: "η shift" },
  mass_change: { fr: "Masse totale", en: "Total mass" },
  reaction_change: { fr: "Réaction", en: "Reaction" },
};

const fmt = (v: number, digits = 4): string =>
  Number.isFinite(v) ? formatNumber(v, digits).replace(".", ",") : "—";

export function NoteRevisionsPanel(): ReactElement {
  const { t, i18n } = useLingui();
  const project = useProjectStore((s) => s.project);
  const ledger = useNoteSettingsStore((s) => s.ledger);
  const setLedger = useNoteSettingsStore((s) => s.setLedger);
  const snapshots = useNoteSettingsStore((s) => s.snapshots);
  const setSnapshot = useNoteSettingsStore((s) => s.setSnapshot);
  const cartouche = useNoteSettingsStore((s) => s.cartouche);
  const [description, setDescription] = useState("");
  const [diffFrom, setDiffFrom] = useState<string>("");
  const [diffTo, setDiffTo] = useState<string>("");
  const [diffRows, setDiffRows] = useState<EvolutionDto[] | null>(null);

  const freeze = async (): Promise<void> => {
    const indice = nextIndice(ledger);
    const report = await feaClient.solveModel(project).catch(() => null);
    const snapshot = await freezeSnapshot(project, report);
    const hash = await feaClient.projectFingerprint(JSON.stringify(project)).catch(() => "—");
    const entry: RevisionIndexData = {
      indice,
      model_hash: hash,
      author: cartouche.redacteur.trim() === "" ? "—" : cartouche.redacteur,
      date: new Date().toISOString().slice(0, 10),
      description:
        description.trim() === ""
          ? indice === "A"
            ? t`Édition initiale`
            : ""
          : description.trim(),
    };
    setLedger([...ledger, entry]);
    setSnapshot(indice, snapshot);
    setDescription("");
    toast.info(t`Indice ${indice} figé`, {
      description: t`Empreinte du modèle enregistrée pour le tableau des évolutions.`,
    });
  };

  const runDiff = async (): Promise<void> => {
    const from = snapshots[diffFrom];
    const to = snapshots[diffTo];
    if (from === undefined || to === undefined) {
      setDiffRows([]);
      return;
    }
    try {
      const rows = await feaClient.noteRevisionDiff(from, to);
      setDiffRows(rows);
    } catch {
      setDiffRows([]);
    }
  };

  return (
    <div className="space-y-3">
      <div className="rounded-md border border-hairline bg-panel-subtle/60 p-2.5">
        <p className="mb-1.5 flex items-center gap-1.5 text-[10.5px] font-semibold text-ink-secondary">
          <Snowflake size={12} strokeWidth={1.5} aria-hidden />
          {t`Figer un indice de révision (A, B, C…)`}
        </p>
        <Input
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          placeholder={t`Objet de la modification (ex. « section P3 renforcée »)`}
          aria-label={t`Objet de la modification`}
          className="h-7 text-[11px]"
          data-testid="note-freeze-description"
        />
        <LoadingButton
          testId="note-freeze-index"
          className="mt-1.5 min-h-8 w-full"
          onAction={() => freeze()}
          pendingLabel={t`Figeage…`}
          successLabel={t`Indice figé`}
        >
          {t`Figer l'indice ${nextIndice(ledger)}`}
        </LoadingButton>
      </div>

      {ledger.length > 0 ? (
        <table className="w-full text-[11px]" data-testid="note-ledger-table">
          <thead>
            <tr className="text-left text-[10px] text-ink-muted">
              <th className="py-0.5 font-medium">{t`Indice`}</th>
              <th className="py-0.5 font-medium">{t`Date`}</th>
              <th className="py-0.5 font-medium">{t`Auteur`}</th>
              <th className="py-0.5 font-medium">{t`Empreinte`}</th>
            </tr>
          </thead>
          <tbody className="font-data [font-variant-numeric:tabular-nums]">
            {ledger.map((entry) => (
              <tr key={entry.indice} className="border-t border-hairline">
                <td className="py-0.5 font-semibold">{entry.indice}</td>
                <td className="py-0.5">{entry.date}</td>
                <td className="py-0.5">{entry.author}</td>
                <td className="py-0.5" title={entry.model_hash}>
                  {entry.model_hash.slice(0, 10)}…
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : null}

      {ledger.length >= 2 ? (
        <div className="rounded-md border border-hairline bg-panel-subtle/60 p-2.5">
          <p className="mb-1.5 text-[10.5px] font-semibold text-ink-secondary">
            {t`Tableau des évolutions (diff moteur entre deux indices)`}
          </p>
          <div className="mb-1.5 flex items-center gap-1.5">
            <SelectRoot value={diffFrom} onValueChange={(next) => setDiffFrom(next ?? "")}>
              <SelectTrigger className="h-7 w-20 text-[11px]" aria-label={t`Indice de départ`}>
                <SelectValue placeholder={t`De`} />
              </SelectTrigger>
              <SelectContent>
                {ledger.map((entry) => (
                  <SelectItem key={entry.indice} value={entry.indice} className="text-[11px]">
                    {entry.indice}
                  </SelectItem>
                ))}
              </SelectContent>
            </SelectRoot>
            <span className="text-[11px] text-ink-muted">→</span>
            <SelectRoot value={diffTo} onValueChange={(next) => setDiffTo(next ?? "")}>
              <SelectTrigger className="h-7 w-20 text-[11px]" aria-label={t`Indice d'arrivée`}>
                <SelectValue placeholder={t`Vers`} />
              </SelectTrigger>
              <SelectContent>
                {ledger.map((entry) => (
                  <SelectItem key={entry.indice} value={entry.indice} className="text-[11px]">
                    {entry.indice}
                  </SelectItem>
                ))}
              </SelectContent>
            </SelectRoot>
            <button
              type="button"
              data-testid="note-diff-run"
              disabled={diffFrom === "" || diffTo === ""}
              onClick={() => void runDiff()}
              className="ml-auto rounded-sm bg-accent px-2 py-1 text-[11px] font-semibold text-white hover:bg-accent-strong disabled:opacity-40"
            >
              {t`Comparer`}
            </button>
          </div>
          {diffRows !== null ? (
            diffRows.length === 0 ? (
              <p className="text-[11px] text-ink-muted" data-testid="note-diff-empty">
                <Trans>Aucune évolution entre ces deux indices.</Trans>
              </p>
            ) : (
              <table className="w-full text-[11px]" data-testid="note-diff-table">
                <thead>
                  <tr className="text-left text-[10px] text-ink-muted">
                    <th className="py-0.5 font-medium">{t`Type`}</th>
                    <th className="py-0.5 font-medium">{t`Clé`}</th>
                    <th className="py-0.5 text-right font-medium">{t`Avant`}</th>
                    <th className="py-0.5 text-right font-medium">{t`Après`}</th>
                  </tr>
                </thead>
                <tbody className="font-data [font-variant-numeric:tabular-nums]">
                  {diffRows.map((row, index) => (
                    <tr
                      key={`${row.kind}-${"key" in row ? row.key : "mass"}-${index}`}
                      className="border-t border-hairline"
                    >
                      <td className="py-0.5">
                        <StatusBadge
                          tone={
                            row.kind === "eta_shift" && Math.abs(row.shift) > 0.01
                              ? "warn"
                              : "neutral"
                          }
                          mono
                          className="text-[9px]"
                        >
                          {i18n.locale === "en"
                            ? KIND_LABELS[row.kind].en
                            : KIND_LABELS[row.kind].fr}
                        </StatusBadge>
                      </td>
                      <td className="max-w-28 truncate py-0.5" title={"key" in row ? row.key : ""}>
                        {"key" in row ? row.key : "—"}
                      </td>
                      <td className="py-0.5 text-right">{fmt(row.from)}</td>
                      <td className="py-0.5 text-right">{fmt(row.to)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
