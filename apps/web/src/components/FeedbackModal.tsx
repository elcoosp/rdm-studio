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
  Terminal,
  Upload,
} from "lucide-react";
import {
  Button,
  Checkbox,
  DialogContent,
  DialogHeader,
  DialogRoot,
  DialogTitle,
  Input,
  Textarea,
} from "@rdm-studio/ui/primitives";
import { toast } from "sonner";
import type { SessionEvent } from "@/lib/sessionRecorder";
import { APP_VERSION } from "@/releases/userChangelog";
import { getSessionSnapshot, type DiagnosticLogEntry } from "@/lib/sessionRecorder";
import { useProjectStore, type ProjectData } from "@/state/projectStore";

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

export function FeedbackModal({ open, onClose }: Props) {
  const [tab, setTab] = useState<"report" | "replay">("report");
  const [kind, setKind] = useState<"bug" | "idea">("bug");
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [includeReplay, setIncludeReplay] = useState(true);
  const [includeLogs, setIncludeLogs] = useState(true);
  const [includeProject, setIncludeProject] = useState(true);
  const [exported, setExported] = useState(false);

  const [loadedBundle, setLoadedBundle] = useState<FeedbackBundle | null>(null);
  const playerHostRef = useRef<HTMLDivElement | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const snapshot = useMemo(
    () => (open ? getSessionSnapshot() : { events: [], logs: [], durationSec: 0 }),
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

  const buildBundle = (): FeedbackBundle => {
    const snap = getSessionSnapshot();
    const project = useProjectStore.getState().project;
    return {
      format: "rdm-studio-feedback-v1",
      kind,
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
    const blob = new Blob([json], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const dateTag = new Date().toISOString().slice(0, 10);
    const a = document.createElement("a");
    a.href = url;
    a.download = `rdm-studio-${bundle.kind}-${dateTag}.rdm-bug.json`;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
    setExported(true);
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

  const handleLoadReplayFile = async (file: File) => {
    try {
      const text = await file.text();
      const parsed = JSON.parse(text) as FeedbackBundle;
      if (parsed.format !== "rdm-studio-feedback-v1") {
        toast.error(t`Format de fichier .rdm-bug.json invalide`);
        return;
      }
      setLoadedBundle(parsed);
      toast.success(t`Session chargée (${parsed.rrwebEvents?.length ?? 0} événements)`);
    } catch {
      toast.error(t`Impossible de lire ce fichier JSON`);
    }
  };

  const handleRestoreProjectFromBundle = () => {
    if (!loadedBundle?.project) return;
    useProjectStore.getState().loadProject(loadedBundle.project);
    toast.success(t`Modèle « ${loadedBundle.project.name} » chargé dans l'atelier`);
    onClose();
  };

  return (
    <DialogRoot
      open={open}
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
    >
      <DialogContent className="max-w-3xl overflow-hidden p-0" data-testid="feedback-modal">
        <DialogHeader className="flex flex-row items-center justify-between border-b border-hairline bg-panel-subtle px-5 py-3.5">
          <div>
            <DialogTitle className="text-[15px] font-semibold text-ink-primary">
              <Trans>Signaler un bug, proposer une idée &amp; Replay</Trans>
            </DialogTitle>
            <p className="mt-0.5 text-[11.5px] text-ink-secondary">
              <Trans>100 % local-first · aucune donnée envoyée sans votre action</Trans>
            </p>
          </div>
          <div className="flex items-center gap-1 rounded-[5px] border border-hairline bg-canvas p-0.5">
            <button
              type="button"
              data-testid="feedback-tab-report"
              onClick={() => setTab("report")}
              className={`rounded-[4px] px-2.5 py-1 text-[11.5px] font-medium transition-colors ${
                tab === "report"
                  ? "bg-panel text-accent shadow-xs"
                  : "text-ink-secondary hover:text-ink-primary"
              }`}
            >
              <Trans>Nouveau retour</Trans>
            </button>
            <button
              type="button"
              data-testid="feedback-tab-replay"
              onClick={() => setTab("replay")}
              className={`flex items-center gap-1 rounded-[4px] px-2.5 py-1 text-[11.5px] font-medium transition-colors ${
                tab === "replay"
                  ? "bg-panel text-accent shadow-xs"
                  : "text-ink-secondary hover:text-ink-primary"
              }`}
            >
              <Play size={11} aria-hidden />
              <Trans>Relire un replay</Trans>
            </button>
          </div>
        </DialogHeader>

        {tab === "report" ? (
          <div className="space-y-4 p-5">
            <div className="grid grid-cols-2 gap-2">
              <button
                type="button"
                data-testid="feedback-kind-bug"
                onClick={() => setKind("bug")}
                className={`flex items-center gap-2.5 rounded-[6px] border px-3 py-2 text-left transition-colors ${
                  kind === "bug"
                    ? "border-accent bg-accent-tint/50 text-accent"
                    : "border-hairline bg-canvas text-ink-secondary hover:text-ink-primary"
                }`}
              >
                <Bug size={15} aria-hidden />
                <div>
                  <div className="text-[12.5px] font-semibold">
                    <Trans>Bug / Anomalie</Trans>
                  </div>
                  <div className="text-[11px] opacity-80">
                    <Trans>Comportement inattendu, erreur calcul ou UI</Trans>
                  </div>
                </div>
              </button>
              <button
                type="button"
                data-testid="feedback-kind-idea"
                onClick={() => setKind("idea")}
                className={`flex items-center gap-2.5 rounded-[6px] border px-3 py-2 text-left transition-colors ${
                  kind === "idea"
                    ? "border-accent bg-accent-tint/50 text-accent"
                    : "border-hairline bg-canvas text-ink-secondary hover:text-ink-primary"
                }`}
              >
                <Lightbulb size={15} aria-hidden />
                <div>
                  <div className="text-[12.5px] font-semibold">
                    <Trans>Idée / Amélioration</Trans>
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
                    kind === "bug"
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

            <div className="rounded-[6px] border border-hairline bg-canvas p-3">
              <div className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-ink-secondary">
                <Trans>Pièces jointes de diagnostic (locales)</Trans>
              </div>
              <div className="grid gap-2 sm:grid-cols-3">
                <label className="flex cursor-pointer items-start gap-2 rounded-[4px] border border-hairline bg-panel p-2 text-[11.5px]">
                  <Checkbox
                    checked={includeReplay}
                    onCheckedChange={setIncludeReplay}
                    className="mt-0.5"
                  />
                  <div>
                    <div className="font-medium text-ink-primary">
                      <Trans>Session Replay rrweb</Trans>
                    </div>
                    <div className="font-data text-[10.5px] text-ink-muted">
                      {snapshot.events.length} <Trans>événements</Trans> · ~{snapshot.durationSec}s
                    </div>
                  </div>
                </label>

                <label className="flex cursor-pointer items-start gap-2 rounded-[4px] border border-hairline bg-panel p-2 text-[11.5px]">
                  <Checkbox
                    checked={includeLogs}
                    onCheckedChange={setIncludeLogs}
                    className="mt-0.5"
                  />
                  <div>
                    <div className="font-medium text-ink-primary">
                      <Trans>Logs console & erreurs</Trans>
                    </div>
                    <div className="font-data text-[10.5px] text-ink-muted">
                      {snapshot.logs.length} <Trans>entrées capturées</Trans>
                    </div>
                  </div>
                </label>

                <label className="flex cursor-pointer items-start gap-2 rounded-[4px] border border-hairline bg-panel p-2 text-[11.5px]">
                  <Checkbox
                    checked={includeProject}
                    onCheckedChange={setIncludeProject}
                    className="mt-0.5"
                  />
                  <div>
                    <div className="font-medium text-ink-primary">
                      <Trans>Modèle .rdm courant</Trans>
                    </div>
                    <div className="font-data truncate text-[10.5px] text-ink-muted">
                      {useProjectStore.getState().project.name}
                    </div>
                  </div>
                </label>
              </div>
            </div>

            <div className="-mx-5 -mb-5 mt-4 flex items-center justify-end gap-2 border-t border-hairline bg-panel-subtle px-5 py-3">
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
                variant="primary"
                size="sm"
                data-testid="feedback-download"
                onClick={handleDownloadBundle}
                className="gap-1.5 whitespace-nowrap"
              >
                {exported ? <Check size={13} aria-hidden /> : <Download size={13} aria-hidden />}
                <Trans>Télécharger .rdm-bug.json</Trans>
              </Button>
            </div>
          </div>
        ) : (
          <div className="space-y-3 p-5">
            <div
              onDragOver={(e) => e.preventDefault()}
              onDrop={(e) => {
                e.preventDefault();
                const f = e.dataTransfer.files?.item(0);
                if (f) void handleLoadReplayFile(f);
              }}
              className="flex flex-wrap items-center justify-between gap-3 rounded-[6px] border border-dashed border-hairline bg-canvas px-4 py-3"
            >
              <div className="text-[12px] text-ink-secondary">
                <Trans>Glissez-déposez un fichier</Trans>{" "}
                <code className="font-data text-ink-primary">.rdm-bug.json</code>{" "}
                <Trans>
                  reçu d&apos;un collègue pour rejouer la session et charger son modèle.
                </Trans>
              </div>
              <input
                ref={fileInputRef}

                type="file"
                accept=".json,.rdm-bug.json"
                className="hidden"
                onChange={(e) => {
                  const f = e.target.files?.item(0);
                  if (f) void handleLoadReplayFile(f);
                }}
              />
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => fileInputRef.current?.click()}
                className="gap-1.5"
              >
                <Upload size={13} aria-hidden />
                <Trans>Choisir un fichier</Trans>
              </Button>
            </div>
            {loadedBundle ? (
              <div className="space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2 rounded-[6px] border border-hairline bg-panel-subtle px-3 py-2 text-[12px]">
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
                    className="flex justify-center overflow-hidden rounded-[6px] border border-hairline bg-canvas p-2"
                  />
                ) : (
                  <p className="text-[12px] text-ink-muted">
                    <Trans>Aucune piste vidéo rrweb dans ce fichier.</Trans>
                  </p>
                )}
                {loadedBundle.consoleLogs && loadedBundle.consoleLogs.length > 0 ? (
                  <div className="max-h-32 overflow-auto rounded-[6px] border border-hairline bg-canvas p-2.5 font-data text-[11px]">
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
      </DialogContent>
    </DialogRoot>
  );
}
