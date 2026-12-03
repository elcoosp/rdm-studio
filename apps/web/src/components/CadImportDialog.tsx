import { useRef } from "react";
import { Trans } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import { FileUp, Layers, PackageCheck } from "lucide-react";
import { Button } from "@rdm-studio/ui/primitives";
import { Checkbox } from "@rdm-studio/ui/primitives";
import { FileDropzone } from "@rdm-studio/ui";
import { StudioModal } from "@rdm-studio/ui/interior";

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
  const fileRef = useRef<HTMLDivElement>(null);

  const triggerImport = (file: File | undefined) => {
    if (file === undefined) return;
    const encastre = document.getElementById("cad-encastre-check") as HTMLInputElement | null;
    onImport(file, encastre?.checked ?? true);
  };

  return (
    <StudioModal
      open={open}
      onOpenChange={(next: boolean) => (next ? undefined : onClose())}
      title={t`Importer un modèle CAO / BIM`}
      subtitle={t`Importation locale instantanée dans l'atelier 3D — zéro envoi serveur.`}
      icon={<FileUp size={16} strokeWidth={1.7} aria-hidden />}
      size="md"
      testId="cad-import-dialog"
      footerLeft={
        <span className="font-data text-[10.5px] text-ink-muted">
          <Trans>Action annulable (Ctrl+Z)</Trans>
        </span>
      }
      footerRight={
        <>
          <Button variant="ghost" size="sm" onClick={onClose}>
            <Trans>Annuler</Trans>
          </Button>
          <Button
            size="sm"
            disabled={busy}
            data-testid="cad-choose"
            onClick={() => fileRef.current?.querySelector<HTMLElement>('[role="button"]')?.click()}
          >
            {busy ? "Import…" : <Trans>Choisir un fichier…</Trans>}
          </Button>
        </>
      }
    >
      <div className="space-y-3.5">
        {/* Interactive drag & drop zone */}
        <div ref={fileRef}>
          <FileDropzone
            variant="full"
            accept=".dxf,.step,.stp,.iges,.igs,.ifc,.json"
            onFile={triggerImport}
            label={<Trans>Glissez un fichier ici ou cliquez pour parcourir</Trans>}
            hint=".dxf · .step · .stp · .iges · .igs · .ifc · .saf.json"
            extension=".dxf"
            testId="cad-file-input"
          />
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

        {error !== null && error !== undefined && error !== "" ? (
          <div
            className="rounded-md border border-fail-border bg-fail-bg/40 px-3 py-2 text-[11.5px] text-fail-text"
            role="alert"
          >
            {error}
          </div>
        ) : null}
      </div>
    </StudioModal>
  );
}
