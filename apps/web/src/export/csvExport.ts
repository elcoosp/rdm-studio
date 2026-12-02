import { useProjectStore, type ProjectData } from "@/state/projectStore";
import { formatNumber } from "@rdm-studio/ui";
import type { SolveReport } from "@/wasmBridge/workerClient";

/**
 * CSV export (ARCHITECTURE.md section 5, `csvExport.ts`; section 18 M8/e2):
 * results table with a UTF-8 BOM so Excel opens accents and the units
 * header correctly. Pure string building, tested in vitest.
 */

function csvEscape(value: string): string {
  // Neutralize CSV/DDE formula injection (Excel `=`, `+`, `-`, `@`, tab, CR):
  // a leading formula character is prefixed with a single quote so the cell is
  // treated as literal text. Quote when the value carries a delimiter / quote.
  const safe = /^[=+\-@\t\r]/.test(value) ? `'${value}` : value;
  return /["',;\n]/.test(safe) ? `"${safe.replaceAll('"', '""')}"` : safe;
}

/** French-locale decimal (comma) for semicolon-delimited French Excel. */
function fr(value: number, digits: number): string {
  return formatNumber(value, digits).replace(".", ",");
}

/** Builds the results CSV (semicolon-separated, French Excel locale). */
export function buildResultsCsv(project: ProjectData, report: SolveReport | null): string {
  const lines: string[] = [];
  lines.push("RDM Studio — Résultats");
  lines.push(`Projet;${csvEscape(project.name)}`);
  lines.push(`Noeuds;${project.structure.nodes.length}`);
  lines.push(`Poutres;${project.structure.beams.length}`);
  lines.push("");
  lines.push(
    ["Poutre", "Section", "Materiau", "eta ELU", "fleche mid SLS (mm)"].map(csvEscape).join(";"),
  );
  const uls = report?.combinations.find((c) => c.kind === "ULS");
  const sls = report?.combinations.find((c) => c.kind === "SLS");
  for (const beam of project.structure.beams) {
    const eta = uls?.beams.find((b) => b.beam_id === beam.id)?.utilization;
    const delta = sls?.beams.find((b) => b.beam_id === beam.id)?.midspan_deflection;
    lines.push(
      [
        `P${beam.id}`,
        beam.section_id,
        beam.material_id,
        eta === undefined || !Number.isFinite(eta) ? "—" : fr(eta, 3),
        delta === undefined || !Number.isFinite(delta) ? "—" : fr(delta * 1000, 1),
      ]
        .map(csvEscape)
        .join(";"),
    );
  }
  lines.push("");
  if (report !== null) {
    for (const c of report.cases) {
      lines.push(
        `Cas ${c.code};deplacements=${c.displacements.length} DOF;reactions=${c.reactions.length}`,
      );
    }
    for (const c of report.combinations) {
      lines.push(`Combinaison;${csvEscape(c.kind)};${csvEscape(c.label)}`);
    }
    // M22-audit R3: support reactions read directly from the Rust-side
    // superposed ULS combination (`uls.reactions`), not recombined
    // client-side via `rx += factor * (reactions[i] ?? 0)` — a short case
    // vector fabricated 0 kN. A missing/short reactions vector renders
    // "—" (a fault indicator), never a fabricated zero.
    const uls = report.combinations.find((c) => c.kind === "ULS");
    const supportNodes = project.structure.nodes.filter((n) =>
      project.structure.supports.some((sp) => sp.node_id === n.id),
    );
    const fmtReaction = (v: number | undefined): string =>
      v === undefined || !Number.isFinite(v) ? "—" : fr(v / 1000, 2);
    // `r` is `undefined` only when no ULS combination was solved.
    const r = uls?.reactions;
    if (supportNodes.length > 0) {
      lines.push("");
      lines.push(
        ["Appui", "Rx (kN)", "Ry (kN)", "Rz (kN)", "Mx (kN·m)", "My (kN·m)", "Mz (kN·m)"]
          .map(csvEscape)
          .join(";"),
      );
      for (const n of supportNodes) {
        const nodeIndex = project.structure.nodes.findIndex((x) => x.id === n.id);
        const i = nodeIndex * 6;
        // `r` is `undefined` only when no ULS combination was solved — every
        // reaction renders "—" (a fault indicator), never a fabricated 0.
        const at = (k: number): string => {
          const v = r === undefined ? undefined : r[i + k];
          return fmtReaction(v);
        };
        lines.push([`N${n.id}`, at(0), at(1), at(2), at(3), at(4), at(5)].map(csvEscape).join(";"));
      }
    }
  }
  // UTF-8 BOM: Excel reads accents without an import wizard.
  return `\ufeff${lines.join("\n")}\n`;
}

/** Downloads a text blob with the browser file dialog. */
export function downloadText(
  filename: string,
  text: string,
  mime = "text/csv;charset=utf-8",
): void {
  const blob = new Blob([text], { type: mime });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = filename;
  anchor.click();
  URL.revokeObjectURL(url);
}

/** Convenience: current project + last report from the client cache. */
/** Accent-preserving file slug: `Poutre démo` -> `Poutre_demo`. */
export function slugify(name: string): string {
  const ascii = name.normalize("NFD").replace(/[\u0300-\u036f]/g, "");
  return ascii.replace(/[^\w-]+/g, "_").replace(/^_+|_+$/g, "") || "projet";
}

export function exportResultsCsv(report: SolveReport | null): void {
  const project = useProjectStore.getState().project;
  downloadText(`${slugify(project.name)}-résultats.csv`, buildResultsCsv(project, report));
}
