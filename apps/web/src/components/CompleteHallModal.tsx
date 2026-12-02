import { Trans, useLingui } from "@lingui/react/macro";
import { Badge } from "@rdm-studio/ui/primitives";
import { PortalFrameIcon } from "@rdm-studio/ui/icons";
import {
  NumberFieldRoot,
  NumberFieldInput,
  SelectContent,
  SelectItem,
  SelectRoot,
  SelectTrigger,
  SelectValue,
} from "@rdm-studio/ui/primitives";
import { StudioModal } from "@rdm-studio/ui/interior";
import { toast } from "sonner";
import type { ReactElement } from "react";
import { useMemo, useState } from "react";
import { feaClient } from "@/wasmBridge/workerClient";
import { useProjectStore } from "@/state/projectStore";
import { buildHallDraft, draftToProject, type HallParams } from "@/modeling/parametricGenerators";

/**
 * M22.35 — Complete industrial hall template (_Hall industriel complet_):
 * one-click generation of the portal-frame hall skeleton (portiques +
 * sablières + contreventements de toiture) with pinned bases (Rx locked on
 * the first support per the collinear-X torsion invariant), loaded as a
 * solve-ready project. `FeaClient.hallTemplate` is called as a parity
 * witness — the engine-built skeleton counts must match the client draft.
 *
 * The M14 climate wizard (G/Q/W/S) and the second-order/imperfection
 * workflow are surfaced from the Charpente workbench (M22.34) once the
 * skeleton is loaded.
 */

const HEA_FALLBACK = ["HEA 200", "HEA 240", "HEA 280"];
const IPE_FALLBACK = ["IPE 300", "IPE 360", "IPE 400"];
const BRACING_FALLBACK = ["L50x50x5", "L70x70x7", "Ø48.3 CHS"];

const DEFAULT_HALL: HallParams = {
  span: 24,
  height: 6,
  bay: 5,
  nBays: 4,
  columnSection: "HEA 200",
  rafterSection: "IPE 300",
  bracingSection: "L50x50x5",
};

export function CompleteHallModal({
  open,
  onClose,
}: {
  open: boolean;
  onClose: () => void;
}): ReactElement {
  const { t } = useLingui();
  const loadProject = useProjectStore((s) => s.loadProject);
  const [params, setParams] = useState<HallParams>(DEFAULT_HALL);
  const [busy, setBusy] = useState(false);
  const [parity, setParity] = useState<string | null>(null);

  const draft = useMemo(() => buildHallDraft(params), [params]);
  const tensionOnly = useMemo(
    () => draft.beams.filter((b) => b.behavior === "TensionOnly").length,
    [draft.beams],
  );

  const update = <K extends keyof HallParams>(key: K, value: HallParams[K]): void => {
    setParams((prev) => ({ ...prev, [key]: value }));
  };

  const onGenerate = async (): Promise<void> => {
    setBusy(true);
    setParity(null);
    try {
      const project = draftToProject(draft);
      project.structure.self_weight_enabled = true;
      loadProject(project);
      // Parity witness: the engine `hall_template` counts must match the
      // client draft (same geometry — single source of truth is Rust).
      const engine = (await feaClient.hallTemplate(
        params.span,
        params.height,
        params.bay,
        params.nBays,
      )) as { nodes?: number; beams?: number; tension_only?: number };
      const ok =
        engine.nodes === draft.nodes.length &&
        engine.beams === draft.beams.length &&
        engine.tension_only === tensionOnly;
      setParity(ok ? t`Parité moteur ✓` : t`Parité moteur ✗`);
      toast.info(t`Hall généré : ${draft.name}`, {
        description: t`${draft.nodes.length} nœuds · ${draft.beams.length} poutres · ${tensionOnly} contreventements`,
      });
      if (!ok) {
        toast.warning(t`Écart de parité moteur — voir la console`);
      }
    } finally {
      setBusy(false);
      onClose();
    }
  };

  return (
    <StudioModal
      open={open}
      onOpenChange={(next) => next || onClose()}
      title={t`Hall industriel complet`}
      subtitle={t`Portiques + sablières + contreventements de toiture — bases rotulées, prêt pour l'assistant climatique M14.`}
      icon={<PortalFrameIcon size={18} />}
      size="md"
      testId="complete-hall-modal"
      footerLeft={
        <Badge size="sm" mono>
          {t`Unités SI strictes (m)`}
        </Badge>
      }
      footerRight={
        <>
          <button
            type="button"
            data-testid="complete-hall-generate"
            className="rounded-sm bg-accent px-3 py-1.5 text-[12px] font-semibold text-white transition-colors hover:bg-accent-strong disabled:opacity-50"
            disabled={busy}
            onClick={() => void onGenerate()}
          >
            {busy ? t`Génération…` : t`Générer le hall`}
          </button>
        </>
      }
    >
      <div className="grid grid-cols-2 gap-3">
        <NumberFieldRoot
          value={params.span}
          onValueChange={(v) => {
            if (v !== null) update("span", v);
          }}
          min={6}
          className="w-full"
        >
          <label className="mb-1 block text-[11.5px] text-ink-secondary">
            <Trans>Portée L (m)</Trans>
          </label>
          <NumberFieldInput data-testid="complete-hall-span" aria-label={t`Portée L (m)`} />
        </NumberFieldRoot>
        <NumberFieldRoot
          value={params.height}
          onValueChange={(v) => {
            if (v !== null) update("height", v);
          }}
          min={3}
          className="w-full"
        >
          <label className="mb-1 block text-[11.5px] text-ink-secondary">
            <Trans>Hauteur H (m)</Trans>
          </label>
          <NumberFieldInput data-testid="complete-hall-height" aria-label={t`Hauteur H (m)`} />
        </NumberFieldRoot>
        <NumberFieldRoot
          value={params.bay}
          onValueChange={(v) => {
            if (v !== null) update("bay", v);
          }}
          min={3}
          className="w-full"
        >
          <label className="mb-1 block text-[11.5px] text-ink-secondary">
            <Trans>Travée Ly (m)</Trans>
          </label>
          <NumberFieldInput data-testid="complete-hall-bay" aria-label={t`Travée Ly (m)`} />
        </NumberFieldRoot>
        <NumberFieldRoot
          value={params.nBays}
          onValueChange={(v) => {
            if (v !== null) update("nBays", Math.max(1, Math.round(v)));
          }}
          min={1}
          max={24}
          className="w-full"
        >
          <label className="mb-1 block text-[11.5px] text-ink-secondary">
            <Trans>Nombre de travées</Trans>
          </label>
          <NumberFieldInput data-testid="complete-hall-nbays" aria-label={t`Nombre de travées`} />
        </NumberFieldRoot>
      </div>

      <div className="mt-3 grid grid-cols-3 gap-2">
        <label className="flex flex-col gap-1 text-[11.5px] text-ink-secondary">
          <span>
            <Trans>Poteaux</Trans>
          </span>
          <SelectRoot
            value={params.columnSection}
            onValueChange={(v) => {
              if (v !== null) update("columnSection", v);
            }}
          >
            <SelectTrigger aria-label={t`Section poteaux`}>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {HEA_FALLBACK.map((s) => (
                <SelectItem key={s} value={s}>
                  {s}
                </SelectItem>
              ))}
            </SelectContent>
          </SelectRoot>
        </label>
        <label className="flex flex-col gap-1 text-[11.5px] text-ink-secondary">
          <span>
            <Trans>Traverses</Trans>
          </span>
          <SelectRoot
            value={params.rafterSection}
            onValueChange={(v) => {
              if (v !== null) update("rafterSection", v);
            }}
          >
            <SelectTrigger aria-label={t`Section traverses`}>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {IPE_FALLBACK.map((s) => (
                <SelectItem key={s} value={s}>
                  {s}
                </SelectItem>
              ))}
            </SelectContent>
          </SelectRoot>
        </label>
        <label className="flex flex-col gap-1 text-[11.5px] text-ink-secondary">
          <span>
            <Trans>Contreventements</Trans>
          </span>
          <SelectRoot
            value={params.bracingSection}
            onValueChange={(v) => {
              if (v !== null) update("bracingSection", v);
            }}
          >
            <SelectTrigger aria-label={t`Section contreventements`}>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {BRACING_FALLBACK.map((s) => (
                <SelectItem key={s} value={s}>
                  {s}
                </SelectItem>
              ))}
            </SelectContent>
          </SelectRoot>
        </label>
      </div>

      <div className="mt-3 flex items-center justify-between rounded border border-hairline bg-canvas px-2.5 py-1.5 text-[11.5px] text-ink-secondary">
        <span className="font-data">
          {draft.nodes.length} nœuds · {draft.beams.length} poutres · {tensionOnly} contreventements
        </span>
        {parity !== null && <span className="font-data text-ink-primary">{parity}</span>}
      </div>
    </StudioModal>
  );
}
