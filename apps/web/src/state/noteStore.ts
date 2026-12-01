import { create } from "zustand";
import { persist } from "zustand/middleware";
import type { ChapterLayoutEntryDto, NoteSnapshotDto, VisaDto } from "@/wasmBridge/workerClient";

/**
 * M20 — local-first BET note settings (M20.13 firm cartouche, M20.12/21/28
 * chapter registry & trade preset, M20.14/15 revision ledger, M20.29 free
 * texts, M20.23 annex mode, M20.16 visa seed). Persisted in localStorage
 * (zustand persist) — the same zero-cloud stance as the license store.
 * The chapter LAYOUT rules (order/presets/page formats) come from the
 * engine (`note_layout_json`) — this store only holds the user overrides.
 */

/** The firm cartouche (title block) — mirrors `rdm_note::cartouche::Cartouche`. */
export interface NoteCartoucheData {
  projet: string;
  moa: string;
  moe: string;
  bet: string;
  redacteur: string;
  verificateur: string;
  indice: string;
  date: string;
  reference: string;
  adresse: string;
}

/** One user free-text block inside a chapter (M20.29, hors traçabilité). */
export interface NoteFreeTextData {
  chapter: string;
  text: string;
}

/** One frozen revision index (M20.14). */
export interface RevisionIndexData {
  indice: string;
  model_hash: string;
  author: string;
  date: string;
  description: string;
}

/** `summary` = roots table only; `full` = every transitive chain (M20.23). */
export type AnnexTraceMode = "summary" | "full";

export type TradePresetId = "charpente" | "levage" | "naval" | "genie_civil";

export interface NoteSettingsState {
  /** M20.13 — firm/profile cartouche pre-filled into every note. */
  cartouche: NoteCartoucheData;
  /** M20.21 — active trade preset (null = canonical BET layout). */
  preset: TradePresetId | null;
  /** M20.12/28 — the registry (engine order + user toggles/reorders). */
  layout: ChapterLayoutEntryDto[];
  /** M20.23 — trace annex size control. */
  annexMode: AnnexTraceMode;
  /** M20.29 — free-text blocks (excluded from traceability by design). */
  freeTexts: NoteFreeTextData[];
  /** M20.26 — note output language (independent of the UI locale). */
  noteLanguage: "fr" | "en";
  /** M20.14 — frozen revision ledger of the current note reference. */
  ledger: RevisionIndexData[];
  /** M20.15 — frozen snapshots per indice (the diff payloads). */
  snapshots: Record<string, NoteSnapshotDto>;
  /** M20.16 — local Ed25519 seed of the checker visa (64 hex chars). */
  visaSeedHex: string | null;
  /** M20.16 — the last signed visa (kept for the verify panel). */
  lastVisa: VisaDto | null;
  setCartouche: (patch: Partial<NoteCartoucheData>) => void;
  setPreset: (preset: TradePresetId | null) => void;
  setLayout: (layout: ChapterLayoutEntryDto[]) => void;
  setAnnexMode: (mode: AnnexTraceMode) => void;
  addFreeText: (chapter: string, text: string) => void;
  removeFreeText: (index: number) => void;
  setNoteLanguage: (language: "fr" | "en") => void;
  setLedger: (ledger: RevisionIndexData[]) => void;
  setSnapshot: (indice: string, snapshot: NoteSnapshotDto) => void;
  setVisaSeedHex: (seed: string | null) => void;
  setLastVisa: (visa: VisaDto | null) => void;
}

/** Generates a fresh 32-byte hex seed via OS-grade web crypto. */
export function generateVisaSeedHex(): string {
  const bytes = new Uint8Array(32);
  crypto.getRandomValues(bytes);
  return Array.from(bytes)
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}

export const useNoteSettingsStore = create<NoteSettingsState>()(
  persist(
    (set) => ({
      cartouche: {
        projet: "",
        moa: "",
        moe: "",
        bet: "",
        redacteur: "",
        verificateur: "",
        indice: "A",
        date: "",
        reference: "",
        adresse: "",
      },
      preset: null,
      layout: [],
      annexMode: "summary",
      freeTexts: [],
      noteLanguage: "fr",
      ledger: [],
      snapshots: {},
      visaSeedHex: null,
      lastVisa: null,
      setCartouche: (patch) => set((st) => ({ cartouche: { ...st.cartouche, ...patch } })),
      setPreset: (preset) => set({ preset }),
      setLayout: (layout) => set({ layout }),
      setAnnexMode: (annexMode) => set({ annexMode }),
      addFreeText: (chapter, text) =>
        set((st) => ({ freeTexts: [...st.freeTexts, { chapter, text }] })),
      removeFreeText: (index) =>
        set((st) => ({ freeTexts: st.freeTexts.filter((_, i) => i !== index) })),
      setNoteLanguage: (noteLanguage) => set({ noteLanguage }),
      setLedger: (ledger) => set({ ledger }),
      setSnapshot: (indice, snapshot) =>
        set((st) => ({ snapshots: { ...st.snapshots, [indice]: snapshot } })),
      setVisaSeedHex: (visaSeedHex) => set({ visaSeedHex }),
      setLastVisa: (lastVisa) => set({ lastVisa }),
    }),
    { name: "rdm-note-settings" },
  ),
);
