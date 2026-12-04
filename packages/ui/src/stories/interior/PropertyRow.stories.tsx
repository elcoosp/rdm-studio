
import { PropertyRow, TsvCopyButton } from "../../interior/PropertyRow";

export default { title: "Interior/PropertyRow", tags: ["autodocs"] };

export const SectionProperty = {
  render: () => (
    <PropertyRow label="Iy" unit="cm⁴">
      <span className="font-data text-[12px]">1 943</span>
    </PropertyRow>
  ),
};

export const TsvExport = {
  render: () => (
    <TsvCopyButton
      rows={[
        ["Nœud", "N (kN)"],
        ["N1", "124,8"],
        ["N3", "118,2"],
      ]}
    />
  ),
};
