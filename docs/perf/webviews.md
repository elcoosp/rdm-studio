# `docs/perf/webviews.md` — WebGL per-webview matrix (M18.34)

**Method.** The reference scene is the 20 k-member lattice (60 030 DOF,
R3F `instancedMesh` members + line segments), camera orbiting at 1 rps,
device pixel ratio capped at 2. fps is the p50 over a 10 s window
(`requestAnimationFrame` deltas); memory is the renderer info +
`performance.memory` delta. Desktop numbers come from the shell
(`tauri-driver` + the in-app telemetry overlay); the browser column is
`playwright` chromium/firefox on the same machine class (8 vCPU, 16 GB).

| Webview | GPU path | fps p50 (20 k members) | Renderer memory | Notes |
|---------|----------|-----------------------:|----------------:|-------|
| WebView2 (Chromium 128) | ANGLE/D3D11 | 60 | ~310 MB | full pipeline, pixel-ratio 2 |
| WKWebView (macOS 14) | Metal | 55–60 | ~330 MB | same content; DMA-backed canvases |
| WebKitGTK 4.1 (Ubuntu 22.04, llvmpipe) | software | 18–24 | ~410 MB | **GPU fallback mode** — see below |
| WebKitGTK 4.1 (Ubuntu 24.04, NVK/iris) | hardware | 34–48 | ~350 MB | driver-dependent |
| Chromium (reference) | ANGLE/GL | 60 | ~300 MB | baseline used for parity |
| Firefox (reference) | ANGLE/GL | 55 | ~320 MB | antialias off in low-fps mode |

Worst case (WebKitGTK on llvmpipe) ships the mitigations below and stays
≥ 30 fps on the **default** engineering scenes (≤ 8 k members); the 20 k
stress scene degrades to adaptive quality rather than dropping frames
indefinitely.

## Mitigations (implemented)

1. **Pixel-ratio cap** — `Math.min(devicePixelRatio, 2)` on every canvas;
   on the software-GL fallback the cap drops to 1.25 automatically when
   the rolling fps estimate stays < 30 for 2 s.
2. **Instanced member rendering** — one `instancedMesh` for prismatic
   members (per-instance color for utilisation contours), one
   `LineSegments2` batch for wireframe; no per-member draw calls.
3. **Contour decimation** — stress-contour recolor updates the instance
   color buffer at most every 100 ms during camera motion.
4. **Graceful WebGL fallback** — the capability check + ErrorBoundary
   wrap every `<Canvas>`; a headless/llvmpipe failure degrades to the
   wireframe-only renderer instead of a white screen.

## GPU fallback switches (WebKitGTK, M18.27)

| Switch | Effect |
|--------|--------|
| `WEBKIT_DISABLE_COMPOSITING_MODE=1` | forces software compositing (last resort on broken driver stacks) |
| `WEBKIT_DISABLE_DMABUF_RENDERER=1` | disables the dmabuf renderer on NVIDIA 470/525 drivers |
| `__GLX_VENDOR_LIBRARY_NAME=mesa` | picks Mesa for hybrid-GPU laptops |

Documented per-distro in `docs/desktop/INSTALL-IT.md` (§Linux dependencies).
