import { useEffect, useState, type ReactElement } from "react";
import { useLingui } from "@lingui/react/macro";
import { Trans } from "@lingui/react/macro";
import { NotebookPen } from "lucide-react";
import { Input } from "@/components/ui/input";
import { SegmentedControl, SurfacePanel } from "@rdm-studio/ui/interior";
import { useLicenseStore } from "@/state/licenseStore";
import { useNoteSettingsStore } from "@/state/noteStore";
import { NoteChaptersPanel } from "./NoteChapters";
import { NoteRevisionsPanel } from "./NoteRevisionsPanel";
import { NoteExportPanel } from "./NoteExportPanel";

/**
 * M20.12–M20.30 — the BET-grade *note de calcul* studio (Step 5 rail):
 * cartouche & firm profile (M20.13), trade presets + chapter registry
 * (M20.12/21/28), revision indices & diff (M20.14/15), client-side G9
 * gate + .docx / PDF/A exports + Ed25519 checker visa + verify-note
 * dropzone (M20.16/17/20/30), free-text blocks (M20.29) and the trace
 * annex size control (M20.23). Every number / layout rule comes from the
 * engine endpoints — this panel is pure projection + persistence.
 */
export function BetNoteStudio(): ReactElement {
  const { t } = useLingui();
  const cartouche = useNoteSettingsStore((s) => s.cartouche);
  const setCartouche = useNoteSettingsStore((s) => s.setCartouche);
  const noteLanguage = useNoteSettingsStore((s) => s.noteLanguage);
  const setNoteLanguage = useNoteSettingsStore((s) => s.setNoteLanguage);
  const licenseFirm = useLicenseStore((s) => s.firmName);
  const licenseEngineer = useLicenseStore((s) => s.engineerName);
  const licenseChecker = useLicenseStore((s) => s.checkerName);
  const [tab, setTab] = useState<"cartouche" | "chapitres" | "revisions" | "export">("cartouche");

  // M20.13 — one-shot firm-profile prefill: empty note fields adopt the
  // licensed firm identity (the user can still override per note).
  useEffect(() => {
    const store = useNoteSettingsStore.getState();
    const patch: Parameters<typeof store.setCartouche>[0] = {};
    if (store.cartouche.bet.trim() === "" && licenseFirm !== "") {
      patch.bet = licenseFirm;
    }
    if (store.cartouche.redacteur.trim() === "" && licenseEngineer !== "") {
      patch.redacteur = licenseEngineer;
    }
    if (store.cartouche.verificateur.trim() === "" && licenseChecker !== "") {
      patch.verificateur = licenseChecker;
    }
    if (Object.keys(patch).length > 0) {
      store.setCartouche(patch);
    }
  }, [licenseFirm, licenseEngineer, licenseChecker]);

  return (
    <section
      aria-label={t`Note de calcul BET`}
      className="rounded-xl border border-hairline bg-panel/95 p-4"
      data-testid="bet-note-studio"
    >
      <h3 className="mb-1 flex items-center gap-1.5 text-sm font-bold">
        <NotebookPen size={16} strokeWidth={1.5} className="text-accent" aria-hidden />
        <Trans>Note de calcul BET</Trans>
      </h3>
      <p className="mb-2 text-[11px] text-ink-muted">
        <Trans>
          Cartouche, indices de révision, visa vérificateur et traçabilité G9 — chaque nombre du
          document résout vers le graphe de calcul.
        </Trans>
      </p>
      <SegmentedControl
        size="sm"
        fullWidth
        className="mb-3"
        label={t`Section note de calcul`}
        value={tab}
        onValueChange={(next) => setTab(next as typeof tab)}
        options={[
          { value: "cartouche", label: t`Cartouche`, testId: "note-tab-cartouche" },
          { value: "chapitres", label: t`Chapitres`, testId: "note-tab-chapitres" },
          { value: "revisions", label: t`Révisions`, testId: "note-tab-revisions" },
          { value: "export", label: t`Export & visa`, testId: "note-tab-export" },
        ]}
      />
      {tab === "cartouche" ? (
        <SurfacePanel tone="subtle" padding="sm" radius="sm">
          <div className="grid grid-cols-2 gap-2">
            <Field label={t`Projet`} testId="note-projet">
              <Input
                value={cartouche.projet}
                onChange={(e) => setCartouche({ projet: e.target.value })}
                aria-label={t`Projet`}
                className="h-7 text-[12px]"
                data-testid="note-input-projet"
              />
            </Field>
            <Field label={t`Référence`} testId="note-reference">
              <Input
                value={cartouche.reference}
                onChange={(e) => setCartouche({ reference: e.target.value })}
                placeholder="BET-2026-0142-NA"
                aria-label={t`Référence`}
                className="h-7 text-[12px]"
                data-testid="note-input-reference"
              />
            </Field>
            <Field label={t`MOA (maître d'ouvrage)`} testId="note-moa">
              <Input
                value={cartouche.moa}
                onChange={(e) => setCartouche({ moa: e.target.value })}
                aria-label={t`MOA (maître d'ouvrage)`}
                className="h-7 text-[12px]"
              />
            </Field>
            <Field label={t`MOE (maître d'œuvre)`} testId="note-moe">
              <Input
                value={cartouche.moe}
                onChange={(e) => setCartouche({ moe: e.target.value })}
                aria-label={t`MOE (maître d'œuvre)`}
                className="h-7 text-[12px]"
              />
            </Field>
            <Field label={t`BET`} testId="note-bet">
              <Input
                value={cartouche.bet}
                onChange={(e) => setCartouche({ bet: e.target.value })}
                aria-label={t`BET`}
                className="h-7 text-[12px]"
              />
            </Field>
            <Field label={t`Rédacteur`} testId="note-redacteur">
              <Input
                value={cartouche.redacteur}
                onChange={(e) => setCartouche({ redacteur: e.target.value })}
                aria-label={t`Rédacteur`}
                className="h-7 text-[12px]"
              />
            </Field>
            <Field label={t`Vérificateur (visa)`} testId="note-verificateur">
              <Input
                value={cartouche.verificateur}
                onChange={(e) => setCartouche({ verificateur: e.target.value })}
                aria-label={t`Vérificateur (visa)`}
                className="h-7 text-[12px]"
              />
            </Field>
            <Field label={t`Indice de révision`} testId="note-indice">
              <Input
                value={cartouche.indice}
                onChange={(e) => setCartouche({ indice: e.target.value.toUpperCase().slice(0, 2) })}
                placeholder="A"
                aria-label={t`Indice de révision`}
                className="h-7 text-[12px]"
              />
            </Field>
            <Field label={t`Date d'édition`} testId="note-date">
              <Input
                type="date"
                value={cartouche.date}
                onChange={(e) => setCartouche({ date: e.target.value })}
                aria-label={t`Date d'édition`}
                className="h-7 text-[12px]"
              />
            </Field>
            <Field label={t`Adresse / contact`} testId="note-adresse">
              <Input
                value={cartouche.adresse}
                onChange={(e) => setCartouche({ adresse: e.target.value })}
                aria-label={t`Adresse / contact`}
                className="h-7 text-[12px]"
              />
            </Field>
          </div>
          <div className="mt-3 flex items-center justify-between gap-2">
            <p className="text-[10.5px] text-ink-muted">
              <Trans>Profil BET pré-rempli depuis la licence (hors-ligne, zéro cloud).</Trans>
            </p>
            <SegmentedControl
              size="sm"
              label={t`Langue de la note`}
              value={noteLanguage}
              onValueChange={(next) => setNoteLanguage(next === "en" ? "en" : "fr")}
              options={[
                { value: "fr", label: "FR" },
                { value: "en", label: "EN" },
              ]}
            />
          </div>
        </SurfacePanel>
      ) : null}
      {tab === "chapitres" ? <NoteChaptersPanel /> : null}
      {tab === "revisions" ? <NoteRevisionsPanel /> : null}
      {tab === "export" ? <NoteExportPanel /> : null}
    </section>
  );
}

function Field({
  label,
  testId,
  children,
}: {
  label: string;
  testId: string;
  children: ReactElement;
}): ReactElement {
  return (
    <label className="flex flex-col gap-0.5" data-testid={testId}>
      <span className="text-[10.5px] font-medium text-ink-secondary">{label}</span>
      {children}
    </label>
  );
}
