import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { messages as frMessages } from "./locales/fr.mjs";
import { messages as enMessages } from "./locales/en.mjs";

/**
 * v1.6.0: the EN catalog must be 100% translated (0 untranslated
 * `msgstr ""` entries outside the PO file header), and compiled `.mjs`
 * catalogs must stay in sync with every source message.
 */
describe("i18n en.po completeness", () => {
  it("has zero untranslated msgstr entries", () => {
    const po = readFileSync(resolve(__dirname, "locales/en.po"), "utf8");
    const entries = po
      .split("\n\n")
      .filter(
        (block) =>
          (block.startsWith("msgid ") || block.startsWith("#:")) &&
          block.includes("msgid ") &&
          !block.includes('msgid ""'),
      );
    expect(entries.length).toBeGreaterThan(50);
    const untranslated = entries.filter(
      (block) => /msgstr ""(\n|$)/.test(block) && !block.includes("msgstr["),
    );
    expect(
      untranslated,
      `untranslated EN entries:\n${untranslated.join("\n---\n").slice(0, 2000)}`,
    ).toHaveLength(0);
  });

  it("keeps compiled fr.mjs and en.mjs catalogs in sync with source messages", () => {
    const frPo = readFileSync(resolve(__dirname, "locales/fr.po"), "utf8");
    const frKeys = Object.keys(frMessages);
    const enKeys = Object.keys(enMessages);
    expect(frKeys.length).toBeGreaterThan(1000);
    expect(enKeys).toEqual(frKeys);

    const compiledFrStrings = new Set(
      Object.values(frMessages)
        .filter(
          (v): v is [string] => Array.isArray(v) && v.length === 1 && typeof v[0] === "string",
        )
        .map((v) => v[0]),
    );
    const sampleMsgids = Array.from(frPo.matchAll(/^msgid "([^"]+)"$/gm), (m) => m[1] ?? "").filter(
      (id) => id.length > 0 && !id.includes("{"),
    );
    expect(sampleMsgids.length).toBeGreaterThan(100);
    for (const id of sampleMsgids.slice(-25)) {
      expect(compiledFrStrings.has(id), `fr.mjs missing compiled message: ${id}`).toBe(true);
    }
  });
});
