import { useEffect, useState, type ReactElement } from "react";
import { useLingui } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import {
  DndContext,
  KeyboardSensor,
  PointerSensor,
  closestCenter,
  useSensor,
  useSensors,
  type DragEndEvent,
} from "@dnd-kit/core";
import {
  SortableContext,
  arrayMove,
  sortableKeyboardCoordinates,
  useSortable,
  verticalListSortingStrategy,
} from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { GripVertical, Plus, Trash2 } from "lucide-react";
import { Checkbox } from "@/components/ui/checkbox";
import {
  SelectContent,
  SelectItem,
  SelectRoot,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { StatusBadge, SurfacePanel } from "@rdm-studio/ui/interior";
import { feaClient, type ChapterLayoutEntryDto } from "@/wasmBridge/workerClient";
import { useNoteSettingsStore, type TradePresetId } from "@/state/noteStore";

/**
 * M20.12 / M20.21 / M20.22 / M20.23 / M20.28 / M20.29 — the chapter
 * registry panel: trade starter presets (charpente, levage, naval,
 * génie civil — the ORDER and toggles come from the engine
 * `note_layout_json`), per-chapter drag/keyboard reordering with the
 * engine-resolved A4/A3 portrait/landscape chips, the standards chapter
 * pinned first, the trace annex summary/full control and the marked
 * free-text blocks (hors traçabilité).
 */

const PRESETS: { id: TradePresetId | "default"; fr: string; en: string }[] = [
  { id: "default", fr: "Layout BET canonique", en: "Canonical BET layout" },
  { id: "charpente", fr: "Charpente métallique", en: "Steel structures" },
  { id: "levage", fr: "Levage & manutention", en: "Lifting & handling" },
  { id: "naval", fr: "Naval & offshore", en: "Marine & offshore" },
  { id: "genie_civil", fr: "Génie civil & fondations", en: "Civil & foundations" },
];

const CHAPTER_TITLES: Record<string, { fr: string; en: string }> = {
  generalites_hypotheses: { fr: "Généralités et hypothèses", en: "General and design assumptions" },
  normes_packs: { fr: "Normes et référentiel", en: "Standards and reference packs" },
  materiaux: { fr: "Matériaux", en: "Materials" },
  description_ouvrage: { fr: "Description de l'ouvrage", en: "Description of the works" },
  actions: { fr: "Actions", en: "Actions" },
  combinaisons: { fr: "Combinaisons d'actions", en: "Load combinations" },
  modele_calcul: { fr: "Modèle de calcul", en: "Analysis model" },
  resultats: { fr: "Résultats", en: "Results" },
  verifications_elu_els: { fr: "Vérifications ELU / ELS", en: "ULS / SLS verifications" },
  assemblages: { fr: "Assemblages", en: "Connections" },
  fondations_descente: { fr: "Fondations et descente de charges", en: "Foundations and takedown" },
  conclusions: { fr: "Conclusions", en: "Conclusions" },
  annexe_trace: { fr: "Annexe — traçabilité", en: "Annex — traceability" },
};

const FORMAT_LABELS: Record<ChapterLayoutEntryDto["format"], string> = {
  "a4-portrait": "A4 portrait",
  "a4-landscape": "A4 paysage",
  "a3-landscape": "A3 paysage",
};

export function NoteChaptersPanel(): ReactElement {
  const { t, i18n } = useLingui();
  const preset = useNoteSettingsStore((s) => s.preset);
  const setPreset = useNoteSettingsStore((s) => s.setPreset);
  const layout = useNoteSettingsStore((s) => s.layout);
  const setLayout = useNoteSettingsStore((s) => s.setLayout);
  const annexMode = useNoteSettingsStore((s) => s.annexMode);
  const setAnnexMode = useNoteSettingsStore((s) => s.setAnnexMode);
  const freeTexts = useNoteSettingsStore((s) => s.freeTexts);
  const addFreeText = useNoteSettingsStore((s) => s.addFreeText);
  const removeFreeText = useNoteSettingsStore((s) => s.removeFreeText);
  const [newText, setNewText] = useState("");
  const [newTextChapter, setNewTextChapter] = useState<string>("conclusions");
  const [loading, setLoading] = useState(false);

  // Load the ENGINE layout for the active preset (empty store = default).
  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    void feaClient
      .noteLayout(preset ?? "default")
      .then((entries) => {
        if (!cancelled) setLayout(entries);
      })
      .catch(() => undefined)
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
    // Reload ONLY when the preset changes (user edits persist otherwise).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [preset]);

  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 4 } }),
    useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates }),
  );
  const handleDragEnd = (event: DragEndEvent): void => {
    const { active, over } = event;
    if (over === null || active.id === over.id) return;
    const from = layout.findIndex((c) => c.id === active.id);
    const to = layout.findIndex((c) => c.id === over.id);
    if (from < 0 || to < 0) return;
    setLayout(arrayMove(layout, from, to));
  };
  const titleOf = (id: string): string => {
    const entry = CHAPTER_TITLES[id];
    if (entry === undefined) return id;
    return i18n.locale === "en" ? entry.en : entry.fr;
  };

  return (
    <div className="space-y-3">
      {/* M20.21 — the four trade starters + canonical layout. */}
      <SurfacePanel tone="subtle" padding="sm" radius="sm">
        <p className="mb-1.5 text-[10.5px] font-semibold text-ink-secondary">
          {t`Métier de départ (ordre et chapitres issus du moteur)`}
        </p>
        <div className="flex flex-wrap gap-1.5" data-testid="note-presets">
          {PRESETS.map((entry) => {
            const active = entry.id === "default" ? preset === null : preset === entry.id;
            return (
              <button
                key={entry.id}
                type="button"
                data-testid={`note-preset-${entry.id}`}
                onClick={() =>
                  setPreset(entry.id === "default" ? null : (entry.id as TradePresetId))
                }
                className={`rounded-sm border px-2 py-1 text-[11px] transition-colors ${
                  active
                    ? "border-accent bg-accent-tint font-semibold text-accent"
                    : "border-hairline bg-panel text-ink-secondary hover:border-accent hover:text-accent"
                }`}
              >
                {i18n.locale === "en" ? entry.en : entry.fr}
              </button>
            );
          })}
        </div>
      </SurfacePanel>

      {/* M20.12/28 — the reorderable registry with engine format chips. */}
      <div>
        <p className="mb-1.5 text-[10.5px] font-semibold text-ink-secondary">
          {t`Registre des chapitres (glisser pour réordonner)`}
        </p>
        <DndContext sensors={sensors} collisionDetection={closestCenter} onDragEnd={handleDragEnd}>
          <SortableContext items={layout.map((c) => c.id)} strategy={verticalListSortingStrategy}>
            <ul className="space-y-1" data-testid="note-chapter-list">
              {layout.map((chapter) => (
                <ChapterRow
                  key={chapter.id}
                  chapter={chapter}
                  label={titleOf(chapter.id)}
                  onToggle={(enabled) =>
                    setLayout(layout.map((c) => (c.id === chapter.id ? { ...c, enabled } : c)))
                  }
                />
              ))}
            </ul>
          </SortableContext>
        </DndContext>
        {loading ? (
          <p className="font-data text-[10.5px] text-ink-muted">{t`Chargement du registre…`}</p>
        ) : null}
      </div>

      {/* M20.23 — trace annex size control. */}
      <div className="flex items-center justify-between gap-2">
        <span className="text-[11px] text-ink-secondary">{t`Annexe traçabilité`}</span>
        <SegmentAnnex mode={annexMode} onChange={setAnnexMode} />
      </div>

      {/* M20.29 — marked free-text blocks (excluded from traceability). */}
      <SurfacePanel tone="subtle" padding="sm" radius="sm">
        <p className="mb-1.5 text-[10.5px] font-semibold text-ink-secondary">
          {t`Blocs de texte libre (hors traçabilité, marqués dans la note)`}
        </p>
        <div className="mb-2 flex gap-1.5">
          <SelectRoot
            value={newTextChapter}
            onValueChange={(next) => setNewTextChapter(next ?? "")}
          >
            <SelectTrigger className="h-7 w-full text-[11px]" aria-label={t`Chapitre du bloc`}>
              <SelectValue>{titleOf(newTextChapter)}</SelectValue>
            </SelectTrigger>
            <SelectContent>
              {layout.map((chapter) => (
                <SelectItem key={chapter.id} value={chapter.id} className="text-[11px]">
                  {titleOf(chapter.id)}
                </SelectItem>
              ))}
            </SelectContent>
          </SelectRoot>
        </div>
        <Textarea
          value={newText}
          onChange={(e) => setNewText(e.target.value)}
          placeholder={t`Observation, réserve, hypothèse complémentaire…`}
          aria-label={t`Texte du bloc libre`}
          className="h-16 text-[11px]"
          data-testid="note-freetext-input"
        />
        <button
          type="button"
          data-testid="note-freetext-add"
          disabled={newText.trim() === ""}
          onClick={() => {
            addFreeText(newTextChapter, newText.trim());
            setNewText("");
          }}
          className="mt-1.5 inline-flex items-center gap-1 rounded-sm border border-hairline bg-panel px-2 py-1 text-[11px] text-ink-secondary hover:border-accent hover:text-accent disabled:opacity-40"
        >
          <Plus size={12} strokeWidth={1.5} aria-hidden />
          {t`Ajouter le bloc`}
        </button>
        {freeTexts.length > 0 ? (
          <ul className="mt-2 space-y-1" data-testid="note-freetext-list">
            {freeTexts.map((entry, index) => (
              <li
                key={`${entry.chapter}-${index}`}
                className="flex items-start justify-between gap-2 rounded-sm border border-hairline bg-panel px-2 py-1"
              >
                <span className="min-w-0 flex-1 text-[11px] text-ink-primary">
                  <span className="font-data mr-1 text-[9.5px] text-ink-muted">
                    {titleOf(entry.chapter)}
                  </span>
                  {entry.text}
                </span>
                <button
                  type="button"
                  aria-label={t`Supprimer le bloc`}
                  onClick={() => removeFreeText(index)}
                  className="text-ink-muted hover:text-accent"
                >
                  <Trash2 size={12} strokeWidth={1.5} aria-hidden />
                </button>
              </li>
            ))}
          </ul>
        ) : null}
      </SurfacePanel>
    </div>
  );
}

function SegmentAnnex({
  mode,
  onChange,
}: {
  mode: "summary" | "full";
  onChange: (mode: "summary" | "full") => void;
}): ReactElement {
  const { t } = useLingui();
  return (
    <div
      className="flex overflow-hidden rounded-sm border border-hairline"
      data-testid="note-annex-mode"
    >
      <button
        type="button"
        onClick={() => onChange("summary")}
        className={`px-2 py-1 text-[11px] ${mode === "summary" ? "bg-accent-tint font-semibold text-accent" : "bg-panel text-ink-secondary"}`}
      >
        {t`Synthèse`}
      </button>
      <button
        type="button"
        onClick={() => onChange("full")}
        className={`px-2 py-1 text-[11px] ${mode === "full" ? "bg-accent-tint font-semibold text-accent" : "bg-panel text-ink-secondary"}`}
      >
        {t`Complète (chaînes)`}
      </button>
    </div>
  );
}

/** One reorderable chapter row: toggle + engine print-format chip. */
function ChapterRow({
  chapter,
  label,
  onToggle,
}: {
  chapter: ChapterLayoutEntryDto;
  label: string;
  onToggle: (enabled: boolean) => void;
}): ReactElement {
  const { attributes, listeners, setNodeRef, transform, transition, isDragging } = useSortable({
    id: chapter.id,
  });
  return (
    <li
      ref={setNodeRef}
      style={{ transform: CSS.Transform.toString(transform), transition }}
      className={`flex items-center justify-between gap-2 rounded text-xs ${
        isDragging ? "z-10 bg-accent-tint shadow-sm" : ""
      }`}
      data-testid={`note-chapter-${chapter.id}`}
    >
      <label className="flex min-w-0 flex-1 cursor-pointer items-center gap-2">
        <Checkbox
          checked={chapter.enabled}
          onCheckedChange={(checked) => onToggle(checked === true)}
          aria-label={label}
        />
        <span className="truncate">{label}</span>
        {chapter.id === "normes_packs" ? (
          <StatusBadge tone="accent" mono className="shrink-0 text-[9px]">
            {t`en tête`}
          </StatusBadge>
        ) : null}
      </label>
      <span className="font-data shrink-0 rounded-xs border border-hairline bg-panel-subtle px-1 py-0.5 text-[9px] text-ink-muted">
        {FORMAT_LABELS[chapter.format]}
      </span>
      <button
        type="button"
        aria-label={t`Réordonner ${label}`}
        className="flex h-6 w-6 shrink-0 cursor-grab touch-none items-center justify-center rounded text-ink-muted hover:bg-accent-tint hover:text-accent active:cursor-grabbing"
        {...attributes}
        {...listeners}
      >
        <GripVertical size={14} strokeWidth={1.5} aria-hidden />
      </button>
    </li>
  );
}
