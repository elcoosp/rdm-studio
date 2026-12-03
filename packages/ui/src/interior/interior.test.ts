/**
 * Structural unit tests for the new `@rdm-studio/ui` interior primitives.
 * Rendered to static markup via `react-dom/server` (no jsdom / DOM dependency):
 * assertions pin the Swiss Metrology chrome, semantic tokens, and the French
 * decimal formatting contract so refactor call sites stay honest.
 */
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";

import { EngineeringDiagramFrame, SvgDimensionLine } from "./EngineeringDiagramFrame";
import { FileDropzone } from "./FileDropzone";
import { MetrologySpecList, MetrologyStatGrid } from "./MetrologySpecList";
import { MetrologyTable } from "./MetrologyTable";
import { UnitNumberField } from "./UnitNumberField";
import { UtilizationMeterList } from "./UtilizationMeterList";

describe("UnitNumberField", () => {
  it("renders the label, mono data input and unit suffix in row layout", () => {
    const markup = renderToStaticMarkup(
      createElement(UnitNumberField, {
        label: "B",
        value: 0.5,
        scale: 1000,
        unit: "mm",
        min: 0,
        step: 10,
        onValueChange: () => {},
      }),
    );
    expect(markup).toContain(">B<");
    expect(markup).toContain("mm");
    expect(markup).toContain("<input");
    expect(markup).toContain("font-data");
    expect(markup).toContain("text-right");
  });

  it("supports stacked layout", () => {
    const markup = renderToStaticMarkup(
      createElement(UnitNumberField, {
        label: "E",
        value: 210,
        unit: "GPa",
        onValueChange: () => {},
        layout: "stacked",
      }),
    );
    expect(markup).toContain("flex-col");
    expect(markup).toContain("GPa");
  });
});

describe("UtilizationMeterList", () => {
  it("renders clause + label + tabular % and tiers the tone tokens", () => {
    const markup = renderToStaticMarkup(
      createElement(UtilizationMeterList, {
        meters: [
          { clause: "EN 1993-1-1:6.3.2", label: "Flambement y", ratio: 0.74 },
          { clause: "EN 1993-1-1:6.3.2", label: "Flambement z", ratio: 0.85 },
          { clause: "EN 1993-1-1:6.2", label: "Section", ratio: 1.25 },
        ],
      }),
    );
    expect(markup).toContain("Flambement y");
    expect(markup).toContain("EN 1993-1-1:6.3.2");
    // True ratio (not capped) so overstress reads as 125,0 %.
    expect(markup).toContain("74,0");
    expect(markup).toContain("85,0");
    expect(markup).toContain("125,0");
    expect(markup).toContain("text-pass-text");
    expect(markup).toContain("text-warn-text");
    expect(markup).toContain("text-fail-text");
    expect(markup).toContain("<dl");
  });
});

describe("MetrologySpecList", () => {
  it("renders a tabular dl with muted labels and right-aligned values", () => {
    const markup = renderToStaticMarkup(
      createElement(MetrologySpecList, {
        items: [
          { label: "qb", value: "0,65", unit: "kN/m²" },
          { label: "ce", value: "1,2" },
        ],
      }),
    );
    expect(markup).toContain("<dl");
    expect(markup).toContain("qb");
    expect(markup).toContain("0,65");
    expect(markup).toContain("kN/m²");
    expect(markup).toContain("font-variant-numeric:tabular-nums");
  });
});

describe("MetrologyStatGrid", () => {
  it("renders hairline tiles with 10px labels and 11px values", () => {
    const markup = renderToStaticMarkup(
      createElement(MetrologyStatGrid, {
        stats: [{ label: "N Ed", value: "124,8", unit: "kN" }],
        columns: 4,
      }),
    );
    expect(markup).toContain("rounded-panel");
    expect(markup).toContain("N Ed");
    expect(markup).toContain("124,8");
    expect(markup).toContain("text-[10px]");
  });
});

describe("FileDropzone", () => {
  it("renders an accessible role=button with a hidden file input and extension badge", () => {
    const markup = renderToStaticMarkup(
      createElement(FileDropzone, {
        accept: ".dxf",
        label: "Glissez un fichier",
        hint: "DXF / STEP",
        extension: ".dxf",
        onFile: () => {},
        testId: "cad-drop",
      }),
    );
    expect(markup).toContain('role="button"');
    expect(markup).toContain('tabindex="0"');
    expect(markup).toContain('type="file"');
    expect(markup).toContain('accept=".dxf"');
    expect(markup).toContain("Glissez un fichier");
    expect(markup).toContain(".dxf");
    expect(markup).toContain('data-testid="cad-drop"');
  });

  it("supports the compact button variant", () => {
    const markup = renderToStaticMarkup(
      createElement(FileDropzone, {
        variant: "compact",
        label: "Importer un CSV",
        onFile: () => {},
      }),
    );
    expect(markup).toContain("Importer un CSV");
    expect(markup).toContain("inline-flex");
  });
});

describe("EngineeringDiagramFrame + SvgDimensionLine", () => {
  it("renders a figure + svg + caption with the shared marker and a dimensioned line", () => {
    const markup = renderToStaticMarkup(
      createElement(
        EngineeringDiagramFrame,
        {
          viewBox: "0 0 100 50",
          caption: "Section IPE 200",
          ariaLabel: "Aperçu section",
          testId: "section-figure",
        },
        createElement(SvgDimensionLine, {
          x1: 10,
          y1: 10,
          x2: 90,
          y2: 10,
          label: "L = 4,00 m",
        }),
      ),
    );
    expect(markup).toContain("<figure");
    expect(markup).toContain('data-testid="section-figure"');
    expect(markup).toContain("<svg");
    expect(markup).toContain('viewBox="0 0 100 50"');
    expect(markup).toContain("<figcaption");
    expect(markup).toContain("Section IPE 200");
    expect(markup).toContain("<marker");
    expect(markup).toContain("url(#rdm-dim-");
    expect(markup).toContain("<line");
    expect(markup).toContain("L = 4,00 m");
  });
});

describe("MetrologyTable", () => {
  it("renders a sticky-header font-mono table with right alignment and selected row token", () => {
    const markup = renderToStaticMarkup(
      createElement(MetrologyTable, {
        columns: [
          { header: "Nœud" },
          { header: "N_G (kN)", align: "right" },
        ],
        rows: [
          ["N1", "12,4"],
          ["N2", "48,1"],
        ],
        selectedRowIndex: 1,
      }),
    );
    expect(markup).toContain("<table");
    expect(markup).toContain("font-mono");
    expect(markup).toContain("N_G (kN)");
    expect(markup).toContain("12,4");
    expect(markup).toContain("text-right");
    expect(markup).toContain("bg-accent-tint");
    expect(markup).toContain("sticky top-0");
  });
});
