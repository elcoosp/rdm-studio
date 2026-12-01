import { useRef, useState } from "react";
import { Trans } from "@lingui/react/macro";
import { FileUp, Layers, PackageCheck } from "lucide-react";
import {
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogRoot,
  DialogTitle,
} from "@rdm-studio/ui/primitives";
import { Button } from "@rdm-studio/ui/primitives";
import { Checkbox } from "@rdm-studio/ui/primitives";

/**
 * CAD & BIM import dialog (v1.3.0 Step 1, redesigned with Swiss Metrology
 * visual hierarchy): structured CAO vs BIM format cards, drag-and-drop zone,
 * and dedicated restraint option card.
 */
export function CadImportDialog({
  open,
  onClose,
  onImport,
  busy,
  error,
}: {
  open: boolean;
  onClose: () => void;
  onImport: (file: File, encastreLeft: boolean) => void;
  busy?: boolean;
  error?: string | null;
}) {
  const fileRef = useRef<HTMLInputElement>(null);
  const [dragOver, setDragOver] = useState(false);

  const triggerImport = (file: File | undefined) => {
    if (file === undefined) return;
    const encastre = document.getElementById("cad-encastre-check") as HTMLInputElement | null;
    onImport(file, encastre?.checked ?? true);
  };

  return (
    <DialogRoot open={open} onOpenChange={(next: boolean) => (next ? undefined : onClose())}>
      <DialogContent
        className="max-h-[92dvh] w-[min(540px,95vw)] max-w-none gap-0 overflow-y-auto rounded-lg border-hairline p-0"
        data-testid="cad-import-dialog"
      >
        <DialogHeader className="border-b border-hairline bg-canvas/60 px-5 py-4">
          <div className="flex items-center gap-2.5">
            <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-accent-ring bg-accent-tint text-accent">
              <FileUp size={16} strokeWidth={1.7} aria-hidden />
            </span>
            <div className="min-w-0">
              <DialogTitle className="text-[15px] font-semibold text-ink-primary">
                <Trans>Importer un modèle CAO / BIM</Trans>
              </DialogTitle>
              <DialogDescription className="mt-0.5 text-[11.5px] text-ink-secondary">
                <Trans>
                  Importation locale instantanée dans l'atelier 3D — zéro envoi serveur.
                </Trans>
              </DialogDescription>
            </div>
          </div>
        </DialogHeader>

        <div className="space-y-3.5 p-5">
          {/* Interactive drag & drop zone */}
          <div
            role="button"
            tabIndex={0}
            onClick={() => fileRef.current?.click()}
            onKeyDown={(e) => {
              if (e.key === "Enter" || e.key === " ") {
                e.preventDefault();
                fileRef.current?.click();
              }
            }}
            onDragOver={(e) => {
              e.preventDefault();
              setDragOver(true);
            }}
            onDragLeave={() => setDragOver(false)}
            onDrop={(e) => {
              e.preventDefault();
              setDragOver(false);
              triggerImport(e.dataTransfer.files?.[0]);
            }}
            className={`flex cursor-pointer flex-col items-center justify-center rounded-lg border border-dashed px-4 py-5 text-center transition-colors ${
              dragOver
                ? "border-accent bg-accent-tint/40"
                : "border-hairline bg-canvas/55 hover:border-accent-ring hover:bg-accent-tint/20"
            }`}
          >
            <div className="flex h-9 w-9 items-center justify-center rounded-full border border-hairline bg-panel text-accent shadow-[0_1px_2px_rgba(15,23,42,0.04)]">
              <FileUp size={17} strokeWidth={1.7} aria-hidden />
            </div>
            <p className="mt-2 text-[12.5px] font-medium text-ink-primary">
              <Trans>Glissez un fichier ici ou cliquez pour parcourir</Trans>
            </p>
            <p className="font-data mt-1 text-[10.5px] text-ink-muted">
              .dxf · .step · .stp · .iges · .igs · .ifc · .saf.json
            </p>
          </div>

          {/* 2-column format breakdown */}
          <div className="grid grid-cols-2 gap-2.5">
            <div className="rounded-md border border-hairline bg-panel p-2.5">
              <div className="flex items-center gap-1.5 text-[11.5px] font-semibold text-ink-primary">
                <Layers size={13} className="text-accent" aria-hidden />
                <span>
                  <Trans>Filaire CAO</Trans>
                </span>
                <span className="font-data ml-auto rounded-sm bg-canvas px-1.5 py-px text-[9.5px] font-medium text-ink-muted">
                  mm → m
                </span>
              </div>
              <p className="mt-1 text-[11px] leading-relaxed text-ink-secondary">
                <Trans>
                  DXF (LINE/POLYLINE), STEP (LINE/TRIMMED_CURVE) et IGES (110) convertis en barres.
                </Trans>
              </p>
            </div>

            <div className="rounded-md border border-hairline bg-panel p-2.5">
              <div className="flex items-center gap-1.5 text-[11.5px] font-semibold text-ink-primary">
                <PackageCheck size={13} className="text-accent" aria-hidden />
                <span>
                  <Trans>BIM bidirectionnel</Trans>
                </span>
                <span className="font-data ml-auto rounded-sm bg-accent-tint px-1.5 py-px text-[9.5px] font-medium text-accent">
                  Complet
                </span>
              </div>
              <p className="mt-1 text-[11px] leading-relaxed text-ink-secondary">
                <Trans>
                  IFC4 (.ifc) et SAF (.saf.json) restaurés avec profilés, matériaux et appuis.
                </Trans>
              </p>
            </div>
          </div>

          {/* Boundary condition card */}
          <label
            htmlFor="cad-encastre-check"
            className="flex cursor-pointer items-start gap-2.5 rounded-md border border-hairline bg-canvas/50 px-3 py-2.5 transition-colors hover:border-accent-ring"
          >
            <Checkbox
              defaultChecked
              id="cad-encastre-check"
              data-testid="cad-encastre"
              className="mt-0.5"
            />
            <div className="min-w-0">
              <span className="block text-[12px] font-medium text-ink-primary">
                <Trans>Encastrer le nœud le plus à gauche</Trans>
              </span>
              <span className="block text-[11px] text-ink-muted">
                <Trans>
                  Stabilise automatiquement les filaires CAO bruts par un appui 6 DDL à l'origine.
                </Trans>
              </span>
            </div>
          </label>

          <input
            ref={fileRef}
            type="file"
            accept=".dxf,.step,.stp,.iges,.igs,.ifc,.json"
            className="hidden"
            data-testid="cad-file-input"
            onChange={(e) => {
              triggerImport(e.currentTarget.files?.[0]);
              e.currentTarget.value = "";
            }}
          />

          {error !== null && error !== undefined && error !== "" ? (
            <div
              className="rounded-md border border-fail-border bg-fail-bg/40 px-3 py-2 text-[11.5px] text-fail-text"
              role="alert"
            >
              {error}
            </div>
          ) : null}
        </div>

        <div className="flex items-center justify-between border-t border-hairline bg-canvas/50 px-5 py-3">
          <span className="font-data text-[10.5px] text-ink-muted">
            <Trans>Action annulable (Ctrl+Z)</Trans>
          </span>
          <div className="flex items-center gap-2">
            <DialogClose
              render={
                <Button variant="ghost" size="sm">
                  <Trans>Annuler</Trans>
                </Button>
              }
            />
            <Button
              size="sm"
              disabled={busy}
              data-testid="cad-choose"
              onClick={() => fileRef.current?.click()}
            >
              {busy ? "Import…" : <Trans>Choisir un fichier…</Trans>}
            </Button>
          </div>
        </div>
      </DialogContent>
    </DialogRoot>
  );
}
