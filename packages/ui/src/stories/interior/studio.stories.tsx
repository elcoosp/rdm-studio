import {
  InspectorSection,
  KpiStrip,
  PresetChipGroup,
  StudioModal,
  SurfacePanel,
} from "../../interior/studio";

export default { title: "Interior/Studio chrome", tags: ["autodocs"] };

export const Modal = {
  render: () => (
    <StudioModal
      open
      onOpenChange={() => {}}
      title="Déverrouiller ce livrable"
      subtitle="Export DOCX — licence Pro requise"
    >
      <p className="text-[12px] text-ink-secondary">
        La clé RDM-LIC2 est vérifiée 100% hors ligne (Ed25519).
      </p>
    </StudioModal>
  ),
};

export const SurfacePanelSubtle = {
  render: () => (
    <SurfacePanel tone="subtle" padding="sm" radius="sm">
      <p className="text-[11px] text-ink-secondary">
        Métier de départ (ordre et chapitres issus du moteur)
      </p>
    </SurfacePanel>
  ),
};

export const ResultsKpis = {
  render: () => (
    <KpiStrip
      items={[
        { label: "Masse totale", value: 2.46, unit: "t", precision: 2 },
        { label: "Flèche max ELS", value: 8.4, unit: "mm", tone: "pass", precision: 1 },
        { label: "Taux max EC3", value: 0.97, tone: "warn", precision: 2 },
        { label: "1er mode propre", value: 4.82, unit: "Hz", precision: 2 },
      ]}
    />
  ),
};

export const Inspector = {
  render: () => (
    <InspectorSection title="Appuis" badge={<span className="font-data text-[10px]">4</span>}>
      <p className="text-[12px] text-ink-secondary">Encastrement N1 · glissière N3</p>
    </InspectorSection>
  ),
};

export const PresetChips = {
  render: () => (
    <PresetChipGroup
      items={[
        { id: "encastrement", label: "Encastrement" },
        { id: "glissiere", label: "Glissière" },
        { id: "articule", label: "Articulé" },
      ]}
      value="encastrement"
      onSelect={() => {}}
    />
  ),
};
