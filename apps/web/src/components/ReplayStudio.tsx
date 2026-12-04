// apps/web/src/components/ReplayStudio.tsx — M24 Studio Replay tab
// (docs/plans/rdmrec.md, subsystem 6).
//
// Loads a decoded `.rdmrec` session, runs the engine-side determinism
// verifier (badge: « Déterminisme vérifié · N patches rejoués » or the
// exact divergence frame), and drives an interactive timeline: transport
// controls (play/pause/step/speed), color-coded event markers, and frame
// stepping that restores the recorded ModelKeyframe / ModelPatch into the
// live `useProjectStore` + camera poses into the persistent 3D stage.
import { useEffect, useMemo, useState } from "react";
import { Trans, useLingui } from "@lingui/react/macro";
import {
  AlertTriangle,
  Camera,
  CheckCircle2,
  ChevronsLeft,
  ChevronsRight,
  Pause,
  Play,
} from "lucide-react";
import { Badge, Button } from "@rdm-studio/ui/primitives";
import { TEST_IDS } from "@rdm-studio/ui/testIds";
import { Slider } from "@rdm-studio/ui/primitives";
import { verifyDeterminism } from "@/wasmBridge/recorderClient";
import { dispatchReplayCamera } from "@/viewport3d/ViewportCanvas";
import { applyPatchToStore } from "@/state/replayPatch";
import { useProjectStore } from "@/state/projectStore";
import type {
  RecordedEvent,
  RecordedFrame,
  RecordingSessionJson,
  ReplayAuditReport,
} from "@/lib/flightRecorder";

const PLAY_INTERVAL_BASE_MS = 400;
const SPEEDS = [1, 2, 5] as const;

const MARKER_COLORS: Record<string, string> = {
  model_keyframe: "bg-accent",
  model_patch: "bg-fea-min",
  camera_pose: "bg-ink-muted",
  pick_probe: "bg-warn-text",
  solve_telemetry: "bg-pass-text",
  product_event: "bg-ink-secondary",
  sanitized_log: "bg-fea-max",
};

function markerColor(kind: string): string {
  const color = MARKER_COLORS[kind];
  return color === undefined ? "bg-ink-muted" : color;
}

function eventLabel(event: RecordedEvent): string {
  switch (event.kind) {
    case "model_keyframe":
      return `keyframe · ${event.reason}`;
    case "model_patch": {
      const patchKind = event.patch.kind;
      return `patch · ${typeof patchKind === "string" ? patchKind : "?"} · ${event.dirty}`;
    }
    case "camera_pose":
      return `camera · ${event.view}`;
    case "pick_probe":
      return event.hit ? `pick · beam ${event.beam_id}` : "pick · miss";
    case "solve_telemetry":
      return `solve · ${event.lane}${event.fault_kind === null ? "" : ` · ${event.fault_kind}`}`;
    case "product_event":
      return `event · ${event.product_kind}`;
    case "sanitized_log":
      return `log · ${event.level}`;
  }
}

interface Props {
  session: RecordingSessionJson;
  sessionBytes: Uint8Array;
}

export function ReplayStudio({ session, sessionBytes }: Props) {
  const { t } = useLingui();
  const [cursor, setCursor] = useState(-1);
  const [playing, setPlaying] = useState(false);
  const [speedIndex, setSpeedIndex] = useState(0);
  const [report, setReport] = useState<ReplayAuditReport | null>(null);
  const [verifyError, setVerifyError] = useState<string | null>(null);
  const frames: RecordedFrame[] = session.frames;

  // Determinism verification (engine-side, once per loaded session).
  useEffect(() => {
    let cancelled = false;
    setReport(null);
    setVerifyError(null);
    verifyDeterminism(sessionBytes)
      .then((audit) => {
        if (!cancelled) setReport(audit);
      })
      .catch((error: unknown) => {
        if (!cancelled) setVerifyError(String(error));
      });
    return () => {
      cancelled = true;
    };
  }, [sessionBytes]);

  // Playback ticker (speed ×1 ×2 ×5).
  useEffect(() => {
    if (!playing) return;
    const speed = SPEEDS[speedIndex];
    const interval = PLAY_INTERVAL_BASE_MS / (speed === undefined ? 1 : speed);
    const timer = setInterval(() => {
      setCursor((current) => {
        if (current >= frames.length - 1) {
          setPlaying(false);
          return current;
        }
        return current + 1;
      });
    }, interval);
    return () => clearInterval(timer);
  }, [playing, speedIndex, frames.length]);

  // Frame application: the nearest keyframe at or before the cursor is
  // loaded into the store, then every patch after it is applied forward —
  // deterministic reconstruction without stored inverses.
  useEffect(() => {
    if (cursor < 0 || frames.length === 0) return;
    const index = Math.min(cursor, frames.length - 1);
    let base = -1;
    for (let i = index; i >= 0; i -= 1) {
      const frame = frames[i];
      if (frame !== undefined && frame.event.kind === "model_keyframe") {
        base = i;
        break;
      }
    }
    const baseFrame = base >= 0 ? frames[base] : undefined;
    if (baseFrame !== undefined && baseFrame.event.kind === "model_keyframe") {
      const event = baseFrame.event;
      useProjectStore.getState().loadProject(event.project);
      for (let i = base + 1; i <= index; i += 1) {
        const frameEvent = frames[i];
        if (frameEvent !== undefined && frameEvent.event.kind === "model_patch") {
          applyPatchToStore(frameEvent.event.patch);
        }
      }
    }
    // Camera: the last recorded pose at or before the cursor.
    for (let i = index; i >= 0; i -= 1) {
      const frameEvent = frames[i];
      if (frameEvent !== undefined && frameEvent.event.kind === "camera_pose") {
        dispatchReplayCamera({
          pos_mm: frameEvent.event.pos_mm,
          target_mm: frameEvent.event.target_mm,
        });
        break;
      }
    }
  }, [cursor, frames, session]);

  const summary = useMemo(() => {
    const counts = new Map<string, number>();
    for (const frame of frames) {
      const previous = counts.get(frame.event.kind);
      counts.set(frame.event.kind, (previous === undefined ? 0 : previous) + 1);
    }
    return counts;
  }, [frames]);

  const stepBack = () => {
    setPlaying(false);
    setCursor((current) => Math.max(-1, current - 1));
  };
  const stepForward = () => {
    setPlaying(false);
    setCursor((current) => Math.min(frames.length - 1, current + 1));
  };
  const togglePlay = () => {
    if (frames.length === 0) return;
    setPlaying((current) => !current);
    setCursor((current) => (current >= frames.length - 1 ? -1 : current));
  };

  const currentFrame = cursor >= 0 ? frames[cursor] : undefined;
  const currentEvent = currentFrame !== undefined ? currentFrame.event : null;

  return (
    <div className="space-y-3" data-testid="replay-studio">
      {/* Determinism badge. */}
      <div className="flex flex-wrap items-center gap-2 rounded-md border border-hairline bg-panel-subtle px-3 py-2 text-[12px]">
        {report !== null ? (
          report.deterministic ? (
            <span
              className="flex items-center gap-1.5 font-medium text-pass-text"
              data-testid="replay-determinism-badge"
            >
              <CheckCircle2 size={14} aria-hidden />
              <Trans>Déterminisme vérifié</Trans>
              <span className="font-data text-[11px] text-ink-muted">
                · {report.patches_replayed} patches rejoués · {report.total_frames} frames
              </span>
            </span>
          ) : (
            <span className="flex items-center gap-1.5 font-medium text-fea-max">
              <AlertTriangle size={14} aria-hidden />
              <Trans>Divergence détectée</Trans>
              <span className="font-data text-[11px] text-ink-muted">
                · frame {report.first_divergence_frame}
              </span>
            </span>
          )
        ) : verifyError !== null ? (
          <span className="flex items-center gap-1.5 font-medium text-fea-max">
            <AlertTriangle size={14} aria-hidden />
            <Trans>Vérification indisponible</Trans>
          </span>
        ) : (
          <span className="font-data text-[11px] text-ink-muted">
            <Trans>Vérification du déterminisme…</Trans>
          </span>
        )}
        <span className="ml-auto flex flex-wrap gap-1.5">
          {[...summary.entries()].map(([kind, count]) => (
            <span
              key={kind}
              className="flex items-center gap-1 font-data text-[10.5px] text-ink-secondary"
            >
              <span className={`h-2 w-2 rounded-full ${markerColor(kind)}`} />
              {kind.replace("model_", "").replace("_", " ")} · {count}
            </span>
          ))}
        </span>
      </div>

      {/* Color-coded event markers + scrubber. */}
      <div className="rounded-md border border-hairline bg-canvas p-2.5">
        <div className="mb-1.5 flex h-3 items-center gap-px overflow-hidden rounded-sm">
          {frames.map((frame, index) => (
            <button
              key={index}
              type="button"
              title={`${index} · ${eventLabel(frame.event)}`}
              aria-label={`${index} · ${eventLabel(frame.event)}`}
              className={`h-3 min-w-[2px] flex-1 ${markerColor(frame.event.kind)} ${index <= cursor ? "opacity-100" : "opacity-30"}`}
              onClick={() => {
                setPlaying(false);
                setCursor(index);
              }}
            />
          ))}
          {frames.length === 0 ? (
            <span className="font-data text-[11px] text-ink-muted">
              <Trans>Timeline vide (aucune frame enregistrée)</Trans>
            </span>
          ) : null}
        </div>
        <Slider
          value={[Math.max(0, cursor)]}
          min={0}
          max={Math.max(0, frames.length - 1)}
          step={1}
          onValueChange={(value) => {
            setPlaying(false);
            const next = Array.isArray(value) ? value[0] : value;
            if (typeof next === "number") setCursor(next);
          }}
          aria-label={t`Position de relecture`}
          disabled={frames.length === 0}
        />
      </div>

      {/* Transport controls. */}
      <div className="flex flex-wrap items-center gap-1.5">
        <Button
          type="button"
          variant="outline"
          size="sm"
          data-testid={TEST_IDS.replayStepBack}
          aria-label={t`Reculer d'une frame`}
          disabled={frames.length === 0}
          onClick={stepBack}
          className="gap-1"
        >
          <ChevronsLeft size={13} aria-hidden />
          <Trans>Recul</Trans>
        </Button>
        <Button
          type="button"
          variant={playing ? "secondary" : "primary"}
          size="sm"
          data-testid={TEST_IDS.replayTogglePlay}
          aria-label={playing ? t`Pause` : t`Lecture`}
          disabled={frames.length === 0}
          onClick={togglePlay}
          className="gap-1"
        >
          {playing ? <Pause size={13} aria-hidden /> : <Play size={13} aria-hidden />}
          {playing ? <Trans>Pause</Trans> : <Trans>Lecture</Trans>}
        </Button>
        <Button
          type="button"
          variant="outline"
          size="sm"
          data-testid={TEST_IDS.replayStepForward}
          aria-label={t`Avancer d'une frame`}
          disabled={frames.length === 0}
          onClick={stepForward}
          className="gap-1"
        >
          <ChevronsRight size={13} aria-hidden />
          <Trans>Avance</Trans>
        </Button>
        <span className="mx-1 h-5 w-px bg-hairline" aria-hidden />
        <span className="font-data text-[11px] text-ink-secondary">Vitesse</span>
        {SPEEDS.map((speed, index) => (
          <button
            key={speed}
            type="button"
            className={`font-data rounded-sm border px-1.5 py-0.5 text-[11px] ${
              speedIndex === index
                ? "border-accent bg-accent-tint/50 text-accent"
                : "border-hairline bg-panel text-ink-secondary hover:text-ink-primary"
            }`}
            onClick={() => setSpeedIndex(index)}
          >
            ×{speed}
          </button>
        ))}
        <span className="font-data ml-auto text-[11px] text-ink-muted">
          frame {cursor >= 0 ? cursor : "—"} / {Math.max(0, frames.length - 1)}
        </span>
      </div>

      {/* Current frame inspector. */}
      <div className="flex items-center gap-2 rounded-md border border-hairline bg-canvas px-3 py-2 font-data text-[11px]">
        <Camera size={13} className="text-ink-muted" aria-hidden />
        {currentEvent !== null ? (
          <span className="text-ink-primary">{eventLabel(currentEvent)}</span>
        ) : (
          <span className="text-ink-muted">
            <Trans>Frame −1 : état initial du manifeste</Trans>
          </span>
        )}
        {currentFrame !== undefined ? (
          <Badge variant="neutral" className="ml-auto font-data text-[10px]">
            dt {currentFrame.dt_ms} ms
          </Badge>
        ) : null}
      </div>

      <p className="text-[11px] leading-4 text-ink-muted">
        <Trans>
          Le recul/avance restaure le keyframe et les patches dans l&apos;atelier 3D — la caméra
          suit la pose enregistrée. Inspector : dernière frame appliquée.
        </Trans>
      </p>
    </div>
  );
}
