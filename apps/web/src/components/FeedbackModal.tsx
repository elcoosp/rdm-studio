import { useEffect, useMemo, useRef, useState } from "react";
import { Trans } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import {
  Bug,
  Check,
  Download,
  ExternalLink,
  FolderOpen,
  Lightbulb,
  Play,
  Ruler,
  Send,
  Terminal,
} from "lucide-react";
import { Button, Checkbox, Input, Textarea } from "@rdm-studio/ui/primitives";
import { FileDropzone } from "@rdm-studio/ui";
import { StudioModal } from "@rdm-studio/ui/interior";
import { TEST_IDS } from "@rdm-studio/ui/testIds";
import { toast } from "sonner";
import type { SessionEvent } from "@/lib/sessionRecorder";
import { APP_VERSION } from "@/releases/userChangelog";
import { getSessionSnapshot, isSessionRecorderBlocked, startSessionRecorder, type DiagnosticLogEntry } from "@/lib/sessionRecorder";
import {
  exportSessionJson,
  recordModelKeyframe,
  type RecordingSessionJson,
} from "@/lib/flightRecorder";
import { isBetaTelemetryEnabled, submitBetaFeedback } from "@/lib/betaTelemetryRelay";
import { trackProductEvent } from "@/lib/productTelemetry";
import { decodeRdmrec, encodeRdmrec } from "@/wasmBridge/recorderClient";
import { useProjectStore, type ProjectData } from "@/state/projectStore";
import { downloadBytes, downloadText } from "@/lib/download";
import { ReplayStudio } from "@/components/ReplayStudio";

interface FeedbackBundle {
  format: "rdm-studio-feedback-v1";
  kind: "bug" | "idea";
  title: string;
  description: string;
  createdAt: string;
  appVersion: string;
  route: string;
  viewport: { width: number; height: number };
  userAgent: string;
  consoleLogs?: DiagnosticLogEntry[];
  project?: ProjectData;
  rrwebEvents?: SessionEvent[];
}

interface Props {
  open: boolean;
  onClose: () => void;
}

type FeedbackCategory = "ecart" | "bug" | "idea";

/** The `.rdmrec` container magic ("RDMR") as byte checks (no string cast). */
function looksLikeRdmrecBytes(bytes: Uint8Array): boolean {
  return (
    bytes.length >= 4 &&
    bytes[0] === 0x52 &&
    bytes[1] === 0x44 &&
    bytes[2] === 0x4d &&
    bytes[3] === 0x52
  );
}

export function FeedbackModal({ open, onClose }: Props) {
  const [tab, setTab] = useState<"report" | "replay">("report");
  const [kind, setKind] = useState<FeedbackCategory>("ecart");
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [includeRdmrec, setIncludeRdmrec] = useState(true);
  const [includeReplay, setIncludeReplay] = useState(true);
  const [includeLogs, setIncludeLogs] = useState(true);
  // M24: the raw model joins ONLY on explicit consent (the anonymized
  // .rdmrec telemetry rides by default, scrubbed + geometry-stripped).
  const [includeProject, setIncludeProject] = useState(false);
  const [submitted, setSubmitted] = useState(false);
  const [sending, setSending] = useState(false);

  const [loadedBundle, setLoadedBundle] = useState<FeedbackBundle | null>(null);
  const [replaySession, setReplaySession] = useState<{
    session: RecordingSessionJson;
    bytes: Uint8Array;
  } | null>(null);
  const [replayDocked, setReplayDocked] = useState(false);
  const playerHostRef = useRef<HTMLDivElement | null>(null);

  const [snapTick, setSnapTick] = useState(0);
  useEffect(() => {
    if (!open) return;
    if (getSessionSnapshot().events.length === 0) {
      startSessionRecorder(true);
    }
    setSnapTick((n) => n + 1);
    const id = setInterval(() => setSnapTick((n) => n + 1), 1000);
    return () => clearInterval(id);
  }, [open]);

  const snapshot = useMemo(() => {
    void snapTick;
    return open ? getSessionSnapshot() : { events: [], logs: [], durationSec: 0 };
  }, [open, snapTick]);
  const rdmrecFrameCount = useMemo(
    () => (open ? (exportSessionJson()?.frames.length ?? 0) : 0),
    [open],
  );

  useEffect(() => {
    const host = playerHostRef.current;
    if (!host) return;
    host.innerHTML = "";
    if (!loadedBundle?.rrwebEvents || loadedBundle.rrwebEvents.length < 2) return;

    let cancelled = false;
    let instance: { $destroy?: () => void } | null = null;
    void Promise.all([import("rrweb-player"), import("rrweb-player/dist/style.css")])
      .then(([mod]) => {
        if (cancelled || !playerHostRef.current) return;
        const PlayerCtor = mod.default;
        instance = new PlayerCtor({
          target: playerHostRef.current,
          props: {
            events: loadedBundle.rrwebEvents as never,
            width: 680,
            height: 380,
            autoPlay: true,
            showController: true,
          },
        }) as unknown as { $destroy?: () => void };
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      try {
        instance?.$destroy?.();
      } catch {
        /* ignore cleanup */
      }
      host.innerHTML = "";
    };
  }, [loadedBundle]);

  useEffect(() => {
    const host = playerHostRef.current;
    if (!host) return;
    host.innerHTML = "";
    if (!loadedBundle?.rrwebEvents || loadedBundle.rrwebEvents.length < 2) return;

    let cancelled = false;
    let instance: { $destroy?: () => void } | null = null;
    void Promise.all([import("rrweb-player"), import("rrweb-player/dist/style.css")])
      .then(([mod]) => {
        if (cancelled || !playerHostRef.current) return;
        const PlayerCtor = mod.default;
        instance = new PlayerCtor({
          target: playerHostRef.current,
          props: {
            events: loadedBundle.rrwebEvents as never,
            width: 680,
            height: 380,
            autoPlay: true,
            showController: true,
          },
        }) as unknown as { $destroy?: () => void };
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      try {
        instance?.$destroy?.();
      } catch {
        /* ignore cleanup */
      }
      host.innerHTML = "";
    };
  }, [loadedBundle]);

  const buildBundle = (): FeedbackBundle => {
    const snap = getSessionSnapshot();
    const project = useProjectStore.getState().project;
    return {
      format: "rdm-studio-feedback-v1",
      kind: kind === "idea" ? "idea" : "bug",
      title: title.trim() || (kind === "bug" ? "Anomalie atelier" : "Proposition d'amélioration"),
      description: description.trim(),
      createdAt: new Date().toISOString(),
      appVersion: APP_VERSION,
      route:
        typeof window !== "undefined"
          ? `${window.location.pathname}${window.location.search}`
          : "/",
      viewport:
        typeof window !== "undefined"
          ? { width: window.innerWidth, height: window.innerHeight }
          : { width: 1440, height: 900 },
      userAgent: typeof navigator !== "undefined" ? navigator.userAgent : "unknown",
      ...(includeLogs ? { consoleLogs: snap.logs } : {}),
      ...(includeProject ? { project } : {}),
      ...(includeReplay ? { rrwebEvents: snap.events } : {}),
    };
  };

  const handleDownloadBundle = () => {
    const bundle = buildBundle();
    const json = JSON.stringify(bundle, null, 2);
    const dateTag = new Date().toISOString().slice(0, 10);
    downloadText(`rdm-studio-${bundle.kind}-${dateTag}.rdm-bug.json`, json, "application/json");
    toast.success(t`Pack diagnostic téléchargé (.rdm-bug.json)`);
  };

  const handleOpenGitHubIssue = () => {
    const bundle = buildBundle();
    const prefix = bundle.kind === "bug" ? "[Bug]" : "[Idée]";
    const issueTitle = `${prefix} ${bundle.title}`;
    const errLines = (bundle.consoleLogs ?? [])
      .slice(-8)
      .map((l) => `- [${l.level}] ${l.message.slice(0, 180)}`)
      .join("\n");
    const body = [
      "### Description",
      bundle.description || "_Décrivez les étapes pour reproduire ou l'idée proposée._",
      "",
      "### Contexte technique",
      `- **Version :** v${bundle.appVersion}`,
      `- **Route :** \`${bundle.route}\``,
      `- **Viewport :** ${bundle.viewport.width}×${bundle.viewport.height}`,
      `- **Replay rrweb :** ${bundle.rrwebEvents?.length ?? 0} événements`,
      `- **Modèle inclus :** ${bundle.project ? `Oui (${bundle.project.name})` : "Non"}`,
      errLines ? `\n### Derniers logs console\n${errLines}` : "",
      "",
      "> **Pièce jointe :** glissez-déposez le fichier `.rdm-bug.json` téléchargé ci-dessus dans ce ticket pour permettre la relecture complète.",
    ]
      .filter(Boolean)
      .join("\n");

    const url = [
      "https",
      ":",
      "//",
      "github",
      ".com",
      "/elcoosp/rdm-studio/issues/new",
      "?title=",
      encodeURIComponent(issueTitle),
      "&body=",
      encodeURIComponent(body),
    ].join("");
    window.open(url, "_blank", "noopener,noreferrer");
  };

  // ───────────────────────────────────────────────────────────────────────
  // M24 — the .rdmrec flight-recorder attachments (scrubbed by default;
  // the raw model rides ONLY when « Joindre le modèle brut » is checked).
  // ───────────────────────────────────────────────────────────────────────

  const encodeCurrentRecording = async (): Promise<Uint8Array | null> => {
    let sessionJson = exportSessionJson();
    if (sessionJson === null) {
      recordModelKeyframe("snapshot", useProjectStore.getState().project, "");
      sessionJson = exportSessionJson();
    }
    if (sessionJson === null) {
      toast.error(t`Aucune session enregistrée à joindre`);
      return null;
    }
    const rawModel = includeProject;
    return encodeRdmrec(JSON.stringify(sessionJson), !rawModel, !rawModel);
  };

  const handleDownloadRdmrec = async () => {
    try {
      const bytes = await encodeCurrentRecording();
      if (bytes === null) return;
      const dateTag = new Date().toISOString().slice(0, 10);
      downloadBytes(`rdm-session-${dateTag}.rdmrec`, bytes, "application/vnd.rdmstudio.rec");
      toast.success(t`Enregistrement .rdmrec téléchargé (100 % local)`);
    } catch {
      toast.error(t`Encodage .rdmrec impossible pour le moment`);
    }
  };

  const handleSubmitDirect = async () => {
    setSending(true);
    void trackProductEvent("feedback_submitted");
    try {
      if (isBetaTelemetryEnabled()) {
        // `false` ⇒ the relay refused or is unreachable (503 unconfigured
        // credentials, 4xx, offline) — fall back to the local download.
        const delivered = await submitBetaFeedback({
          category: kind,
          comment: description.trim() || title.trim(),
          includeRecording: includeRdmrec,
          includeModel: includeProject,
        });
        if (delivered) {
          toast.success(t`Retour envoyé — merci ! (télémétrie anonymisée + .rdmrec)`);
        } else {
          await handleDownloadRdmrec();
          toast.warning(
            t`Serveur indisponible — l'enregistrement .rdmrec a été téléchargé en local`,
          );
        }
      } else {
        // Automatic offline fallback: the anonymized recording leaves the
        // machine only through this explicit local download.
        await handleDownloadRdmrec();
        toast.info(t`Mode local : le retour (.rdmrec) a été téléchargé`);
      }
      setSubmitted(true);
    } catch {
      toast.error(t`Envoi impossible — le .rdmrec local reste disponible`);
    } finally {
      setSending(false);
    }
  };

  const handleLoadReplayFile = async (file: File) => {
    try {
      const buffer = await file.arrayBuffer();
      const bytes = new Uint8Array(buffer);
      if (looksLikeRdmrecBytes(bytes) || file.name.endsWith(".rdmrec")) {
        const session = await decodeRdmrec(bytes);
        setLoadedBundle(null);
        setReplaySession({ session, bytes });
        setReplayDocked(true);
        toast.success(t`Container .rdmrec décodé (${session.frames.length} frames) — scène 3D active`);
        return;
      }
      const text = new TextDecoder().decode(bytes);
      const bundle: FeedbackBundle = JSON.parse(text);
      if (bundle.format !== "rdm-studio-feedback-v1") {
        toast.error(t`Format de fichier non reconnu (.rdmrec ou .rdm-bug.json attendu)`);
        return;
      }
      setReplaySession(null);
      setLoadedBundle(bundle);
      toast.success(t`Session chargée (${bundle.rrwebEvents?.length ?? 0} événements)`);
    } catch {
      toast.error(t`Impossible de lire ce fichier`);
    }
  };

  const handleRestoreProjectFromBundle = () => {
    if (!loadedBundle?.project) return;
    useProjectStore.getState().loadProject(loadedBundle.project);
    toast.success(t`Modèle « ${loadedBundle.project.name} » chargé dans l'atelier`);
    onClose();
  };

  const handleReplayCurrentSession = () => {
    const snap = getSessionSnapshot();
    if (isSessionRecorderBlocked()) {
      toast.error(t`Bloqueur de contenu détecté (Ghostery / uBlock) : autorisez le site local pour enregistrer la vidéo rrweb.`);
      return;
    }
    if (snap.events.length < 2) {
      toast.error(t`Pas assez d'événements souris/clics enregistrés (interagissez quelques secondes puis réessayez)`);
      return;
    }
    setReplaySession(null);
    setReplayDocked(false);
    setLoadedBundle({
      format: "rdm-studio-feedback-v1",
      kind: "bug",
      title: t`Session courante (${snap.durationSec}s · ${snap.events.length} événements)`,
      description: "",
      createdAt: new Date().toISOString(),
      appVersion: APP_VERSION,
      route: typeof window !== "undefined" ? window.location.pathname : "/",
      viewport: {
        width: typeof window !== "undefined" ? window.innerWidth : 1440,
        height: typeof window !== "undefined" ? window.innerHeight : 900,
      },
      userAgent: typeof navigator !== "undefined" ? navigator.userAgent : "unknown",
      consoleLogs: snap.logs,
      rrwebEvents: snap.events,
    });
  };

  if (open && replaySession !== null && replayDocked) {
    return (
      <div
        className="pointer-events-none fixed inset-x-0 bottom-3 z-50 flex justify-center px-3"
        data-testid="replay-floating-dock"
      >
        <div className="pointer-events-auto w-full max-w-4xl">
          <ReplayStudio
            floating
            session={replaySession.session}
            sessionBytes={replaySession.bytes}
            onExpandModal={() => setReplayDocked(false)}
            onKeepState={() => {
              setReplayDocked(false);
              setReplaySession(null);
              toast.success(t`État du replay conservé dans l'atelier`);
              onClose();
            }}
            onExitRestore={(snapshotBefore) => {
              if (snapshotBefore !== null) {
                useProjectStore.getState().loadProject(snapshotBefore);
              }
              setReplayDocked(false);
              setReplaySession(null);
              onClose();
            }}
          />
        </div>
      </div>
    );
  }

  return (
    <StudioModal
      open={open}
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
      title={t`Retour, écart RDM7 & Studio Replay`}
      subtitle={t`100 % local-first · aucune donnée envoyée sans votre action`}
      size="lg"
      testId="feedback-modal"
      footerLeft={
        tab === "report" ? (
          <div className="flex flex-wrap items-center gap-1.5">
            <Button
              type="button"
              variant="outline"
              size="sm"
              data-testid="feedback-github"
              onClick={handleOpenGitHubIssue}
              className="gap-1.5 whitespace-nowrap"
            >
              <ExternalLink size={13} aria-hidden />
              <Trans>Ticket GitHub pré-rempli</Trans>
            </Button>
            <Button
              type="button"
              variant="outline"
              size="sm"
              data-testid="feedback-download"
              onClick={handleDownloadBundle}
              className="gap-1.5 whitespace-nowrap"
            >
              <Download size={13} aria-hidden />
              <Trans>.rdm-bug.json</Trans>
            </Button>
            <Button
              type="button"
              variant="outline"
              size="sm"
              data-testid="feedback-download-rdmrec"
              onClick={() => void handleDownloadRdmrec()}
              className="gap-1.5 whitespace-nowrap"
            >
              <Download size={13} aria-hidden />
              <Trans>Télécharger (.rdmrec)</Trans>
            </Button>
          </div>
        ) : null
      }
      footerRight={
        tab === "report" ? (
          <Button
            type="button"
            variant="primary"
            size="sm"
            data-testid={TEST_IDS.feedbackSubmitDirect}
            disabled={sending || submitted}
            onClick={() => void handleSubmitDirect()}
            className="gap-1.5 whitespace-nowrap"
          >
            {submitted ? <Check size={13} aria-hidden /> : <Send size={13} aria-hidden />}
            {submitted ? <Trans>Retour envoyé</Trans> : <Trans>Envoyer le retour</Trans>}
          </Button>
        ) : null
      }
      headerExtra={
        <div className="flex items-center gap-1 rounded-md border border-hairline bg-canvas p-0.5">
          <button
            type="button"
            data-testid="feedback-tab-report"
            onClick={() => setTab("report")}
            className={`rounded-sm px-2.5 py-1 text-[11.5px] font-medium transition-colors ${
              tab === "report"
                ? "bg-panel text-accent shadow-xs"
                : "text-ink-secondary hover:text-ink-primary"
            }`}
          >
            <Trans>Nouveau retour / Écart RDM7</Trans>
          </button>
          <button
            type="button"
            data-testid="feedback-tab-replay"
            onClick={() => setTab("replay")}
            className={`flex items-center gap-1 rounded-sm px-2.5 py-1 text-[11.5px] font-medium transition-colors ${
              tab === "replay"
                ? "bg-panel text-accent shadow-xs"
                : "text-ink-secondary hover:text-ink-primary"
            }`}
          >
            <Play size={11} aria-hidden />
            <Trans>Studio Replay</Trans>
          </button>
        </div>
      }
    >
      {tab === "report" ? (
        <div className="space-y-4">
          <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">
            <button
              type="button"
              data-testid="feedback-kind-ecart"
              onClick={() => setKind("ecart")}
              className={`flex items-start gap-2.5 rounded-md border px-3 py-2.5 text-left transition-colors ${
                kind === "ecart"
                  ? "border-accent bg-accent-tint/50 text-accent"
                  : "border-hairline bg-canvas text-ink-secondary hover:text-ink-primary"
              }`}
            >
              <Ruler size={15} className="mt-0.5 shrink-0" aria-hidden />
              <div>
                <div className="text-[12.5px] font-semibold">
                  <Trans>Écart calcul / RDM7</Trans>
                </div>
                <div className="text-[11px] opacity-80">
                  <Trans>Résultat différent de votre référence</Trans>
                </div>
              </div>
            </button>
            <button
              type="button"
              data-testid="feedback-kind-bug"
              onClick={() => setKind("bug")}
              className={`flex items-start gap-2.5 rounded-md border px-3 py-2.5 text-left transition-colors ${
                kind === "bug"
                  ? "border-accent bg-accent-tint/50 text-accent"
                  : "border-hairline bg-canvas text-ink-secondary hover:text-ink-primary"
              }`}
            >
              <Bug size={15} className="mt-0.5 shrink-0" aria-hidden />
              <div>
                <div className="text-[12.5px] font-semibold">
                  <Trans>Bug interface</Trans>
                </div>
                <div className="text-[11px] opacity-80">
                  <Trans>Comportement inattendu, erreur ou UI</Trans>
                </div>
              </div>
            </button>
            <button
              type="button"
              data-testid="feedback-kind-idea"
              onClick={() => setKind("idea")}
              className={`flex items-start gap-2.5 rounded-md border px-3 py-2.5 text-left transition-colors ${
                kind === "idea"
                  ? "border-accent bg-accent-tint/50 text-accent"
                  : "border-hairline bg-canvas text-ink-secondary hover:text-ink-primary"
              }`}
            >
              <Lightbulb size={15} className="mt-0.5 shrink-0" aria-hidden />
              <div>
                <div className="text-[12.5px] font-semibold">
                  <Trans>Idée</Trans>
                </div>
                <div className="text-[11px] opacity-80">
                  <Trans>Nouvelle norme, raccourci ou ergonomie</Trans>
                </div>
              </div>
            </button>
          </div>

          <div className="space-y-2.5">
            <div>
              <label
                htmlFor="feedback-title"
                className="mb-1 block text-[11.5px] font-medium text-ink-secondary"
              >
                <Trans>Titre court</Trans>
              </label>
              <Input
                id="feedback-title"
                data-testid="feedback-title"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                placeholder={
                  kind === "ecart"
                    ? t`Ex. : Moment d'about différent de RDM7 sur poutre mixte`
                    : kind === "bug"
                      ? t`Ex. : Flèche maximale incorrecte sur console avec charge répartie`
                      : t`Ex. : Ajouter un export DXF des diagrammes d'efforts`
                }
              />
            </div>
            <div>
              <label
                htmlFor="feedback-desc"
                className="mb-1 block text-[11.5px] font-medium text-ink-secondary"
              >
                <Trans>Description &amp; étapes de reproduction</Trans>
              </label>
              <Textarea
                id="feedback-desc"
                data-testid="feedback-description"
                rows={3}
                value={description}
                onChange={(e) => setDescription(e.target.value)}
                placeholder={t`1. Étape suivie… 2. Résultat observé… 3. Résultat attendu…`}
              />
            </div>
          </div>

          <div className="rounded-md border border-hairline bg-canvas p-3">
            <div className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-ink-secondary">
              <Trans>Pièces jointes (consentement explicite)</Trans>
            </div>
            <div className="grid gap-2.5 sm:grid-cols-2">
              <label className="flex min-w-0 cursor-pointer items-start gap-2.5 rounded-sm border border-hairline bg-panel p-2.5 text-[11.5px]">
                <Checkbox
                  checked={includeRdmrec}
                  onCheckedChange={setIncludeRdmrec}
                  className="mt-0.5 shrink-0"
                />
                <div className="min-w-0 flex-1">
                  <div className="font-medium text-ink-primary">
                    <Trans>Télémétrie &amp; timeline .rdmrec anonymisée</Trans>
                  </div>
                  <div className="font-data mt-0.5 text-[10.5px] leading-snug text-ink-muted">
                    <Trans>
                      aucun nom de projet ni cote client · {rdmrecFrameCount} événements
                      capturés
                    </Trans>
                  </div>
                </div>
              </label>

              <label className="flex min-w-0 cursor-pointer items-start gap-2.5 rounded-sm border border-hairline bg-panel p-2.5 text-[11.5px]">
                <Checkbox
                  checked={includeProject}
                  onCheckedChange={setIncludeProject}
                  className="mt-0.5 shrink-0"
                />
                <div className="min-w-0 flex-1">
                  <div className="font-medium text-ink-primary">
                    <Trans>Joindre le modèle de calcul actuel</Trans>
                  </div>
                  <div className="font-data mt-0.5 truncate text-[10.5px] leading-snug text-ink-muted">
                    <Trans>uniquement sur accord explicite</Trans> ·{" "}
                    {useProjectStore.getState().project.name}
                  </div>
                </div>
              </label>

              <label className="flex min-w-0 cursor-pointer items-start gap-2.5 rounded-sm border border-hairline bg-panel p-2.5 text-[11.5px]">
                <Checkbox
                  checked={includeLogs}
                  onCheckedChange={setIncludeLogs}
                  className="mt-0.5 shrink-0"
                />
                <div className="min-w-0 flex-1">
                  <div className="font-medium text-ink-primary">
                    <Trans>Logs console &amp; erreurs</Trans>
                  </div>
                  <div className="font-data mt-0.5 text-[10.5px] leading-snug text-ink-muted">
                    {snapshot.logs.length} <Trans>entrées capturées</Trans>
                  </div>
                </div>
              </label>

              <label className="flex min-w-0 cursor-pointer items-start gap-2.5 rounded-sm border border-hairline bg-panel p-2.5 text-[11.5px]">
                <Checkbox
                  checked={includeReplay}
                  onCheckedChange={setIncludeReplay}
                  className="mt-0.5 shrink-0"
                />
                <div className="min-w-0 flex-1">
                  <div className="font-medium text-ink-primary">
                    <Trans>Session Replay rrweb</Trans>
                  </div>
                  <div className="font-data mt-0.5 text-[10.5px] leading-snug text-ink-muted">
                    {snapshot.events.length} <Trans>événements</Trans> · ~{snapshot.durationSec}s
                  </div>
                </div>
              </label>
            </div>
          </div>

        </div>
      ) : (
        <div className="space-y-3 p-5">
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-accent/30 bg-accent-tint/30 px-3 py-2.5 text-[12px]">
            <div>
              <div className="font-semibold text-ink-primary">
                <Trans>Rejouer la vidéo de ma session (souris, clics & écrans)</Trans>
              </div>
              <div className="text-[11px] text-ink-secondary">
                <Trans>Lecteur rrweb local : mouvements du curseur, clics et navigation enregistrés dans cet onglet.</Trans>
              </div>
            </div>
            <Button
              type="button"
              variant="primary"
              size="sm"
              onClick={handleReplayCurrentSession}
              className="gap-1.5 whitespace-nowrap"
            >
              <Play size={13} aria-hidden />
              <Trans>Rejouer ma session ({snapshot.events.length} événements)</Trans>
            </Button>
          </div>
          <FileDropzone
            variant="full"
            accept=".rdmrec,.json,.rdm-bug.json"
            onFile={(file) => void handleLoadReplayFile(file)}
            label={
              <>
                <Trans>Glissez un container</Trans>{" "}
                <code className="font-data text-ink-primary">.rdmrec</code>{" "}
                <Trans>
                  (local, archive IndexedDB ou téléchargé du stockage cloud) ou un bundle{" "}
                </Trans>
                <code className="font-data text-ink-primary">.rdm-bug.json</code>{" "}
                <Trans>reçu d&apos;un collègue.</Trans>
              </>
            }
            hint=".rdmrec · .json · .rdm-bug.json"
          />
          {replaySession !== null ? (
            <div className="space-y-2">
              <div className="flex justify-end">
                <Button
                  type="button"
                  variant="primary"
                  size="sm"
                  onClick={() => setReplayDocked(true)}
                  className="gap-1.5"
                >
                  <Play size={13} aria-hidden />
                  <Trans>Afficher sur la scène 3D</Trans>
                </Button>
              </div>
              <ReplayStudio session={replaySession.session} sessionBytes={replaySession.bytes} />
            </div>
          ) : null}
          {loadedBundle ? (
            <div className="space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-hairline bg-panel-subtle px-3 py-2 text-[12px]">
                <div>
                  <span className="font-semibold text-ink-primary">{loadedBundle.title}</span>
                  <span className="font-data ml-1.5 text-[11px] text-ink-muted">
                    (v{loadedBundle.appVersion} · {loadedBundle.route})
                  </span>
                </div>
                {loadedBundle.project ? (
                  <Button
                    type="button"
                    variant="primary"
                    size="sm"
                    onClick={handleRestoreProjectFromBundle}
                    className="gap-1.5"
                  >
                    <FolderOpen size={13} aria-hidden />
                    <Trans>Charger le modèle dans l&apos;atelier</Trans>
                  </Button>
                ) : null}
              </div>
              {loadedBundle.rrwebEvents && loadedBundle.rrwebEvents.length >= 2 ? (
                <div
                  ref={playerHostRef}
                  data-testid="rrweb-player-host"
                  className="flex justify-center overflow-hidden rounded-md border border-hairline bg-canvas p-2"
                />
              ) : (
                <p className="text-[12px] text-ink-muted">
                  <Trans>Aucune piste vidéo rrweb dans ce fichier.</Trans>
                </p>
              )}
              {loadedBundle.consoleLogs && loadedBundle.consoleLogs.length > 0 ? (
                <div className="max-h-32 overflow-auto rounded-md border border-hairline bg-canvas p-2.5 font-data text-[11px]">
                  <div className="mb-1 flex items-center gap-1 font-semibold text-ink-secondary">
                    <Terminal size={12} aria-hidden />
                    <Trans>Logs console capturés</Trans> ({loadedBundle.consoleLogs.length})
                  </div>
                  {loadedBundle.consoleLogs.map((entry, idx) => (
                    <div key={idx} className="truncate py-0.5 text-ink-secondary">
                      <span className="text-ink-muted">[{entry.level}]</span> {entry.message}
                    </div>
                  ))}
                </div>
              ) : null}
            </div>
          ) : null}
        </div>
      )}
    </StudioModal>
  );
}
