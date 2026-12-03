import type { ProjectData } from "@/state/projectStore";
import type { SolveReport } from "@/wasmBridge/workerClient";
import { BRAND } from "@rdm-studio/ui/brand";

/**
 * Self-contained interactive 3D HTML report (ARCHITECTURE.md section 5,
 * `standaloneHtml3d.ts`; section 18 M8/e2): embeds the model JSON and the
 * ELU thermal colors into ONE .html file that opens in any browser — fully
 * offline, no server, no CDN, and **zero external module imports**.
 *
 * M22-audit R5: `three@0.187.0/build/three.module.js` internally imports
 * `./three.core.js` and never assigns `window.THREE`, so the previous
 * `three?raw` inline script threw `Failed to resolve module specifier`
 * when the report was opened over `file://`. The renderer below is a
 * dependency-free Canvas2D isometric/orbit wireframe+solid painter that
 * reads the exact `MODEL.nodes` / `MODEL.beams` / thermal colors already
 * embedded in the document, so the export works 100% offline.
 */
/**
 * HTML-escapes a project name for safe interpolation into the standalone
 * report `<title>` / `<h1>` (v1.6.0 security audit A: a stored
 * `<script>`-bearing project name used to execute in the exported file).
 */
function escapeHtml(text: string): string {
  return text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

export function buildStandaloneHtml3d(project: ProjectData, report: SolveReport | null): string {
  const uls = report?.combinations.find((c) => c.kind === "ULS");
  const sls = report?.combinations.find((c) => c.kind === "SLS");
  const hasUls = uls !== undefined && uls.beams.length > 0;
  const model = {
    name: project.name,
    nodes: project.structure.nodes.map((n) => [n.x, n.y, n.z]),
    beams: project.structure.beams.map((b) => ({
      id: b.id,
      n1: b.n1 - 1,
      n2: b.n2 - 1,
      section: b.section_id,
    })),
    utilizations: Object.fromEntries((uls?.beams ?? []).map((b) => [b.beam_id, b.utilization])),
    deflections: Object.fromEntries(
      (sls?.beams ?? []).map((b) => [b.beam_id, b.midspan_deflection * 1000]),
    ),
  };
  // v1.6.0 security audit A: `</script>` (or any `<`) inside the JSON —
  // e.g. a beam named from a hostile .rdm import — used to break out of the
  // inline `<script>`. Unicode-escape the angle brackets so the embedded
  // JSON can never close the script element.
  const data = JSON.stringify(model).replaceAll("<", "\\u003c").replaceAll(">", "\\u003e");
  const safeName = escapeHtml(project.name);
  // M22-audit R5: a solved model carries a real η; an unsolved one renders a
  // neutral "Non calculé" HUD instead of a fabricated green 0.5 utilization.
  const statusLabel = hasUls
    ? "ELU η = exploitation (EN 1990 / EN 1993-1-1)"
    : "Non calculé — lancer le calcul (étape 4)";

  return `<!doctype html>
<html lang="fr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${BRAND.name} — ${safeName} — rapport 3D</title>
<style>
  :root { color-scheme: light; }
  body { margin: 0; font-family: Inter, system-ui, sans-serif; color: #0F172A; background: #F8FAFC; }
  header { display: flex; align-items: baseline; gap: 12px; padding: 12px 16px; border-bottom: 1px solid #E2E8F0; background: #fff; }
  header h1 { font-size: 15px; margin: 0; }
  header span { font-size: 11px; color: #94A3B8; }
  #scene { position: absolute; inset: 57px 0 0 0; }
  #scene canvas { display: block; width: 100%; height: 100%; touch-action: none; }
  #legend { position: absolute; right: 16px; top: 72px; background: #fff; border: 1px solid #E2E8F0; border-radius: 6px; padding: 10px 12px; font-size: 11px; }
  #bar { height: 8px; width: 140px; margin-top: 6px; background: linear-gradient(to right, #1D4ED8, #06B6D4, #10B981, #F59E0B, #DC2626); border-radius: 4px; }
  #hint { position: absolute; left: 16px; bottom: 12px; font-size: 11px; color: #94A3B8; }
</style>
</head>
<body>
<header><h1>${BRAND.name} — ${safeName}</h1><span>Rapport 3D autonome — ${escapeHtml(statusLabel)}</span></header>
<div id="scene"></div>
<div id="legend">η (ELU)<div id="bar"></div><span>0.00</span> — <span>1.25</span></div>
<div id="hint">Glisser: orbite · Molette: zoom · Clic droit: pan</div>
<script>
const MODEL = ${data};
const HAS_ULS = ${hasUls ? "true" : "false"};

// --- Thermal spectrum (matches the in-app section 17 palette) --------------
const STOPS = [[0,[0x1D,0x4E,0xD8]],[0.25,[0x06,0xB6,0xD4]],[0.5,[0x10,0xB9,0x81]],[0.75,[0xF5,0x9E,0x0B]],[1,[0xDC,0x26,0x26]]];
function spectrum(ratio) {
  const t = Math.min(1, Math.max(0, ratio || 0));
  for (let i = 1; i < STOPS.length; i++) {
    if (t <= STOPS[i][0]) {
      const [t0, c0] = STOPS[i-1], [t1, c1] = STOPS[i];
      const f = (t - t0) / (t1 - t0);
      const r = Math.round(c0[0] + (c1[0]-c0[0])*f);
      const g = Math.round(c0[1] + (c1[1]-c0[1])*f);
      const b = Math.round(c0[2] + (c1[2]-c0[2])*f);
      return "rgb(" + r + "," + g + "," + b + ")";
    }
  }
  const c = STOPS[STOPS.length-1][1];
  return "rgb(" + c[0] + "," + c[1] + "," + c[2] + ")";
}

// --- Geometry: center the model on its bounding box -----------------------
const nodes = MODEL.nodes || [];
const beams = MODEL.beams || [];
let cx = 0, cy = 0, cz = 0;
for (const p of nodes) { cx += p[0]; cy += p[1]; cz += p[2]; }
const nCount = nodes.length || 1;
cx /= nCount; cy /= nCount; cz /= nCount;
let radius = 0.001;
for (const p of nodes) {
  const dx = p[0]-cx, dy = p[1]-cy, dz = p[2]-cz;
  const d = Math.sqrt(dx*dx + dy*dy + dz*dz);
  if (d > radius) radius = d;
}

// Peak deflection for the deformed-shape exaggeration.
let maxDefl = 0.000001;
for (const id in MODEL.deflections) {
  const v = Math.abs(MODEL.deflections[id]);
  if (v > maxDefl) maxDefl = v;
}

// --- Canvas / camera state ------------------------------------------------
const canvas = document.createElement("canvas");
document.getElementById("scene").appendChild(canvas);
const ctx = canvas.getContext("2d");
let theta = Math.PI / 4, phi = Math.PI / 3.4, zoom = 1;
let panX = 0, panY = 0;
let dragging = null, lastX = 0, lastY = 0;

function resize() {
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  canvas.width = Math.floor(canvas.clientWidth * dpr);
  canvas.height = Math.floor(canvas.clientHeight * dpr);
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
}
window.addEventListener("resize", resize);

// Orthographic isometric projection with azimuth (theta) + elevation (phi).
function project(x, y, z) {
  const ct = Math.cos(theta), st = Math.sin(theta);
  const cp = Math.cos(phi), sp = Math.sin(phi);
  const dx = x - cx, dy = y - cy, dz = z - cz;
  const x1 = dx * ct - dy * st;
  const y1 = dx * st + dy * ct;
  const sx = x1;
  const sy = y1 * sp - dz * cp;
  const scale = (Math.min(canvas.clientWidth, canvas.clientHeight) * 0.42 * zoom) / radius;
  return [
    canvas.clientWidth / 2 + sx * scale + panX,
    canvas.clientHeight / 2 + sy * scale + panY,
  ];
}

function draw() {
  const w = canvas.clientWidth, h = canvas.clientHeight;
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#F8FAFC";
  ctx.fillRect(0, 0, w, h);
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  // Solid-ish beams coloured by ELU utilization (neutral blue when unsolved).
  for (const beam of beams) {
    const a = nodes[beam.n1], b = nodes[beam.n2];
    if (!a || !b) continue;
    const eta = HAS_ULS && MODEL.utilizations[beam.id] !== undefined
      ? MODEL.utilizations[beam.id] / 1.25
      : 0;
    const pa = project(a[0], a[1], a[2]);
    const pb = project(b[0], b[1], b[2]);
    ctx.strokeStyle = spectrum(eta);
    ctx.lineWidth = 5;
    ctx.beginPath();
    ctx.moveTo(pa[0], pa[1]);
    ctx.lineTo(pb[0], pb[1]);
    ctx.stroke();
    // Deformed shape overlay (SLS, exaggerated) when deflections are known.
    const defl = MODEL.deflections[beam.id];
    if (defl !== undefined && maxDefl > 0) {
      const ex = (0.05 * radius * 6) / maxDefl;
      const da = project(a[0], a[1], a[2] + defl * ex);
      const db = project(b[0], b[1], b[2] + defl * ex);
      ctx.strokeStyle = "rgba(15,23,42,0.35)";
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.moveTo(da[0], da[1]);
      ctx.lineTo(db[0], db[1]);
      ctx.stroke();
    }
  }
  // Support / node markers.
  ctx.fillStyle = "#0F172A";
  for (const p of nodes) {
    const s = project(p[0], p[1], p[2]);
    ctx.beginPath();
    ctx.arc(s[0], s[1], 2.5, 0, Math.PI * 2);
    ctx.fill();
  }
}

// --- Orbit / pan / zoom (pointer events, no dependencies) -----------------
canvas.addEventListener("pointerdown", (e) => {
  dragging = e.button === 2 ? "pan" : "orbit";
  lastX = e.clientX; lastY = e.clientY;
  canvas.setPointerCapture(e.pointerId);
});
canvas.addEventListener("pointermove", (e) => {
  if (dragging === null) return;
  const dx = e.clientX - lastX, dy = e.clientY - lastY;
  lastX = e.clientX; lastY = e.clientY;
  if (dragging === "orbit") {
    theta -= dx * 0.01;
    phi = Math.min(Math.PI - 0.05, Math.max(0.05, phi - dy * 0.01));
  } else {
    panX += dx; panY += dy;
  }
  draw();
});
canvas.addEventListener("pointerup", () => { dragging = null; });
canvas.addEventListener("contextmenu", (e) => e.preventDefault());
canvas.addEventListener("wheel", (e) => {
  zoom *= 1 + Math.sign(e.deltaY) * 0.1;
  zoom = Math.min(8, Math.max(0.2, zoom));
  draw();
}, { passive: true });

resize();
draw();
</script>
</body>
</html>`;
}

/** Downloads the standalone 3D report. */
export function exportStandaloneHtml3d(
  project: ProjectData,
  report: SolveReport | null,
  download: (filename: string, text: string, mime?: string) => void,
): void {
  download(
    `${project.name.replace(/[^\w-]+/g, "_")}-rapport-3d.html`,
    buildStandaloneHtml3d(project, report),
    "text/html;charset=utf-8",
  );
}
