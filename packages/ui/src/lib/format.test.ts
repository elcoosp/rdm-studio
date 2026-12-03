import { describe, expect, it } from "vitest";

import { formatFr, formatFrNumber, formatNumber, formatNumberWithUnit, formatTsv } from "./format";

describe("formatFr", () => {
  it("formats finite values with a French decimal comma and the requested digits", () => {
    expect(formatFr(1234.5, 2)).toBe("1234,50");
    expect(formatFr(0.5, 1)).toBe("0,5");
    expect(formatFr(4.82, 2)).toBe("4,82");
  });

  it("uses no grouping so tabular columns and TSV exports stay intact", () => {
    expect(formatFr(1234567, 0)).toBe("1234567");
  });

  it("returns the default fallback for null / undefined / NaN / ±Infinity", () => {
    expect(formatFr(null)).toBe("—");
    expect(formatFr(undefined)).toBe("—");
    expect(formatFr(Number.NaN)).toBe("—");
    expect(formatFr(Number.POSITIVE_INFINITY)).toBe("—");
    expect(formatFr(Number.NEGATIVE_INFINITY)).toBe("—");
  });

  it("honours a custom fallback", () => {
    expect(formatFr(null, 2, "n/a")).toBe("n/a");
    expect(formatFr(Number.NaN, 1, "")).toBe("");
  });

  it("defaults to 2 digits", () => {
    expect(formatFr(1)).toBe("1,00");
  });
});

describe("formatFrNumber (legacy alias)", () => {
  it("matches formatFr with the default fallback and digits", () => {
    expect(formatFrNumber(4.82, 2)).toBe(formatFr(4.82, 2));
    expect(formatFrNumber(null)).toBe("—");
  });
});

describe("formatNumber", () => {
  it("falls back for non-finite input and respects digits", () => {
    expect(formatNumber(null, 2)).toBe("—");
    expect(formatNumber(Number.NaN)).toBe("—");
    expect(formatNumber(4.82, 2, "fr-FR")).toBe("4,82");
  });
});

describe("formatNumberWithUnit", () => {
  it("joins value and unit with a non-breaking space", () => {
    expect(formatNumberWithUnit(235, "MPa", 0, "fr-FR")).toBe("235\u00A0MPa");
  });

  it("returns the fallback alone when the value is invalid", () => {
    expect(formatNumberWithUnit(null, "MPa")).toBe("—");
  });
});

describe("formatTsv", () => {
  it("tab-separates cells, newline-separates rows and strips tabs/newlines in text", () => {
    expect(
      formatTsv([
        ["a", 1.5],
        ["b\tc", 2],
      ]),
    ).toBe("a\t1,5\nb c\t2");
  });

  it("emits the fallback for non-finite numbers", () => {
    expect(formatTsv([[Number.NaN]])).toBe("—");
  });
});
