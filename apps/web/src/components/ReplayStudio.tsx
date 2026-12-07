import { useEffect, useMemo, useState } from "react";
import { Trans, useLingui } from "@lingui/react/macro";
import {
  AlertTriangle,
  Camera,
  Check,
  CheckCircle2,
  ChevronsLeft,
  ChevronsRight,
  Maximize2,
  Pause,
  Play,
  RotateCcw,
} from "lucide-react";
import { Badge, Button, Slider } from "@rdm-studio/ui/primitives";
import { TEST_IDS } from "@rdm-studio/ui/testIds";
import { verifyDeterminism } from "@/wasmBridge/recorderClient";
import { dispatchReplayCamera } from "@/viewport3d/ViewportCanvas";
import { applyPatchToStore } from "@/state/replayPatch";
import { useProjectStore, type ProjectData } from "@/state/projectStore";
import type {
  RecordedEvent,
  RecordedFrame,
  RecordingSessionJson,
  ReplayAuditReport,
} from "@/lib/flightRecorder";

const PLAY_INTERVAL_BASE_MS = 450;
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
      return `Keyframe · ${event.reason}`;
    case "model_patch": {
      const patchKind = event.patch.kind;
      return `Modification · ${typeof patchKind === "string" ? patchKind : "?"} · ${event.dirty}`;
    }
    case "camera_pose":
      return `Caméra · ${event.view}`;
    case "pick_probe":
      return event.hit ? `Sélection · barre #${event.beam_id}` : "Sélection · vide";
    case "solve_telemetry":
      return `Calcul · ${event.lane}${event.fault_kind === null ? "" : ` · ${event.fault_kind}`}`;
    case "product_event":
      return `Action · ${event.product_kind}`;
    case "sanitized_log":
      return `Log · ${event.level}`;
  }
}

interface Props {
  session: RecordingSessionJson;
  sessionBytes: Uint8Array;
  floating?: boolean;
  onExpandModal?: () => void;
  onKeepState?: () => void;
  onExitRestore?: (snapshotBeforeReplay: ProjectData | null) => void;
}

export function ReplayStudio({
  session,
  sessionBytes,
  floating = false,
  onExpandModal,
  onKeepState,
  onExitRestore,
}: Props) {
  const { t } = useLingui();
  const frames: RecordedFrame[] = session.frames;
  const [cursor, setCursor] = useState(() => (frames.length > 0 ? 0 : -1));
  const [playing, setPlaying] = useState(() => floating && frames.length > 1);
  const [speedIndex, setSpeedIndex] = useState(0);
  const [report, setReport] = useState<ReplayAuditReport | null>(null);
  const [verifyError, setVerifyError] = useState<string | null>(null);
  const [snapshotBeforeReplay] = useState<ProjectData | null>(() =>
    structuredClone(useProjectStore.getState().project),
  );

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

  useEffect(() => {
    if (!playing) return;
    const speed = SPEEDS[speedIndex] ?? 1;
    const currentEv = cursor >= 0 ? frames[cursor]?.event.kind : undefined;
    const isVisual =
      currentEv === "model_keyframe" ||
      currentEv === "model_patch" ||
      currentEv === "camera_pose" ||
      currentEv === "solve_telemetry";
    const baseMs = isVisual ? PLAY_INTERVAL_BASE_MS : 60;
    const interval = Math.max(30, baseMs / speed);
    const timer = setTimeout(() => {
      setCursor((current) => {
        if (current >= frames.length - 1) {
          setPlaying(false);
          return current;
        }
        return current + 1;
      });
    }, interval);
    return () => clearTimeout(timer);
  }, [playing, speedIndex, cursor, frames]);

  useEffect(() => {
    if (!floating) return;
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target instanceof HTMLElement ? e.target : null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
      if (e.code === "Space") {
        e.preventDefault();
        setPlaying((p) => !p);
        setCursor((c) => (c >= frames.length - 1 ? 0 : c));
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        setPlaying(false);
        setCursor((c) => Math.max(0, c - 1));
      } else if (e.key === "ArrowRight") {
        e.preventDefault();
        setPlaying(false);
        setCursor((c) => Math.min(frames.length - 1, c + 1));
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [floating, frames.length]);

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
      useProjectStore.getState().loadProject(baseFrame.event.project);
      for (let i = base + 1; i <= index; i += 1) {
        const frameEvent = frames[i];
        if (frameEvent !== undefined && frameEvent.event.kind === "model_patch") {
          applyPatchToStore(frameEvent.event.patch);
        }
      }
    }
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
    setCursor((current) => Math.max(0, current - 1));
  };
  const stepForward = () => {
    setPlaying(false);
    setCursor((current) => Math.min(frames.length - 1, current + 1));
  };
  const togglePlay = () => {
    if (frames.length === 0) return;
    setPlaying((current) => !current);
    setCursor((current) => (current >= frames.length - 1 ? 0 : current));
  };

  const currentFrame = cursor >= 0 ? frames[cursor] : undefined;
  const currentEvent = currentFrame !== undefined ? currentFrame.event : null;

  return (
    <div
      className={
        floating
          ? "w-full max-w-4xl space-y-2 rounded-lg border border-hairline bg-panel/95 p-3 shadow-xl backdrop-blur-md"
          : "space-y-3"
      }
      data-testid="replay-studio"
    >
      <div className="flex flex-wrap items-center gap-2 text-[11.5px]">
        <span className="rounded-sm bg-accent/10 px-1.5 py-0.5 font-data text-[10.5px] font-semibold uppercase tracking-wider text-accent">
          <Trans>Studio Replay</Trans>
        </span>
        {report !== null ? (
          report.deterministic ? (
            <span
              className="flex items-center gap-1 font-medium text-pass-text"
              data-testid="replay-determinism-badge"
            >
              <CheckCircle2 size={13} aria-hidden />
              <Trans>Déterminisme vérifié</Trans>
              <span className="font-data text-[10.5px] text-ink-muted">
                · {report.patches_replayed} patches · {report.total_frames} frames
              </span>
            </span>
          ) : (
            <span className="flex items-center gap-1 font-medium text-fea-max">
              <AlertTriangle size={13} aria-hidden />
              <Trans>Divergence détectée</Trans>
              <span className="font-data text-[10.5px] text-ink-muted">
                · frame {report.first_divergence_frame}
              </span>
            </span>
          )
        ) : verifyError !== null ? (
          <span className="flex items-center gap-1 font-medium text-fea-max">
            <AlertTriangle size={13} aria-hidden />
            <Trans>Vérification indisponible</Trans>
          </span>
        ) : (
          <span className="font-data text-[10.5px] text-ink-muted">
            <Trans>Vérification du déterminisme…</Trans>
          </span>
        )}

        <span className="hidden flex-wrap gap-1.5 md:flex">
          {[...summary.entries()].map(([kind, count]) => (
            <span
              key={kind}
              className="flex items-center gap-1 font-data text-[10px] text-ink-secondary"
            >
              <span className={`h-1.5 w-1.5 rounded-full ${markerColor(kind)}`} />
              {kind.replace("model_", "").replace("_", " ")} · {count}
            </span>
          ))}
        </span>

        {floating ? (
          <div className="ml-auto flex items-center gap-1.5">
            {onKeepState ? (
              <Button
                type="button"
                variant="primary"
                size="sm"
                onClick={onKeepState}
                className="h-7 gap-1 px-2 text-[11px]"
              >
                <Check size={12} aria-hidden />
                <Trans>Garder cet état</Trans>
              </Button>
            ) : null}
            {onExitRestore ? (
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => onExitRestore(snapshotBeforeReplay)}
                className="h-7 gap-1 px-2 text-[11px]"
              >
                <RotateCcw size={12} aria-hidden />
                <Trans>Quitter</Trans>
              </Button>
            ) : null}
            {onExpandModal ? (
              <button
                type="button"
                onClick={onExpandModal}
                title={t`Ouvrir un autre fichier .rdmrec`}
                className="rounded-sm border border-hairline bg-canvas p-1 text-ink-secondary hover:text-ink-primary"
              >
                <Maximize2 size={12} aria-hidden />
              </button>
            ) : null}
          </div>
        ) : null}
      </div>
      <div className="rounded-md border border-hairline bg-canvas px-2.5 py-2">
        <div className="mb-1 flex h-2.5 items-center gap-px overflow-hidden rounded-sm">
          {frames.map((frame, index) => (
            <button
              key={index}
              type="button"
              title={`${index} · ${eventLabel(frame.event)}`}
              aria-label={`${index} · ${eventLabel(frame.event)}`}
              className={`h-2.5 min-w-[2px] flex-1 ${markerColor(frame.event.kind)} ${index <= cursor ? "opacity-100" : "opacity-30"}`}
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
      <div className="flex flex-wrap items-center gap-1.5">
        <Button
          type="button"
          variant="outline"
          size="sm"
          data-testid={TEST_IDS.replayStepBack}
          aria-label={t`Reculer d'une frame`}
          disabled={frames.length === 0}
          onClick={stepBack}
          className="h-7 gap-1 px-2 text-[11.5px]"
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
          className="h-7 gap-1 px-2.5 text-[11.5px]"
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
          className="h-7 gap-1 px-2 text-[11.5px]"
        >
          <ChevronsRight size={13} aria-hidden />
          <Trans>Avance</Trans>
        </Button>
        <span className="mx-0.5 h-4 w-px bg-hairline" aria-hidden />
        {SPEEDS.map((speed, index) => (
          <button
            key={speed}
            type="button"
            className={`font-data rounded-sm border px-1.5 py-0.5 text-[10.5px] ${
              speedIndex === index
                ? "border-accent bg-accent-tint/50 text-accent"
                : "border-hairline bg-panel text-ink-secondary hover:text-ink-primary"
            }`}
            onClick={() => setSpeedIndex(index)}
          >
            ×{speed}
          </button>
        ))}
        <div className="ml-1 flex min-w-0 flex-1 items-center gap-1.5 rounded-sm border border-hairline bg-canvas px-2 py-1 font-data text-[10.5px]">
          <Camera size={12} className="shrink-0 text-ink-muted" aria-hidden />
          {currentEvent !== null ? (
            <span className="truncate text-ink-primary">{eventLabel(currentEvent)}</span>
          ) : (
            <span className="truncate text-ink-muted">
              <Trans>État initial du modèle</Trans>
            </span>
          )}
          {currentFrame !== undefined ? (
            <Badge variant="neutral" className="ml-auto shrink-0 font-data text-[9.5px]">
              dt {currentFrame.dt_ms} ms
            </Badge>
          ) : null}
        </div>
        <span className="font-data text-[11px] text-ink-muted">
          {cursor >= 0 ? cursor + 1 : 0} / {frames.length}
        </span>
      </div>
    </div>
  );
}
