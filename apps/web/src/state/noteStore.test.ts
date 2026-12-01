import { beforeEach, describe, expect, it } from "vitest";
import { generateVisaSeedHex, useNoteSettingsStore } from "./noteStore";

/**
 * M20 — the persisted BET note settings store: chapter registry shape,
 * free-text blocks, revision ledger/snapshots and the visa seed state.
 * (zustand persist writes to localStorage — absent in the node env, the
 * store degrades to in-memory, which is exactly what these tests cover.)
 */

describe("noteSettingsStore (M20)", () => {
  beforeEach(() => {
    useNoteSettingsStore.setState({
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
    });
  });

  it("patches the cartouche without dropping the other fields (M20.13)", () => {
    useNoteSettingsStore.getState().setCartouche({ bet: "BET A" });
    useNoteSettingsStore.getState().setCartouche({ indice: "B" });
    const cartouche = useNoteSettingsStore.getState().cartouche;
    expect(cartouche.bet).toBe("BET A");
    expect(cartouche.indice).toBe("B");
  });

  it("keeps free-text blocks per chapter, removable by index (M20.29)", () => {
    const store = useNoteSettingsStore.getState();
    store.addFreeText("conclusions", "Vérifier les soudures.");
    store.addFreeText("generalites_hypotheses", "Site classé — vent 130 km/h.");
    expect(useNoteSettingsStore.getState().freeTexts).toHaveLength(2);
    useNoteSettingsStore.getState().removeFreeText(0);
    const freeTexts = useNoteSettingsStore.getState().freeTexts;
    expect(freeTexts).toHaveLength(1);
    expect(freeTexts[0]?.chapter).toBe("generalites_hypotheses");
  });

  it("stores frozen snapshots per indice (M20.14/15)", () => {
    const snapshot = { inputs: {}, etas: {}, mass_kg: 12.5, reactions: {} };
    useNoteSettingsStore.getState().setSnapshot("A", snapshot);
    expect(useNoteSettingsStore.getState().snapshots.A).toBe(snapshot);
  });

  it("generates a 32-byte hex visa seed (M20.16)", () => {
    const seed = generateVisaSeedHex();
    expect(seed).toMatch(/^[0-9a-f]{64}$/);
    expect(seed).not.toBe(generateVisaSeedHex());
  });
});
