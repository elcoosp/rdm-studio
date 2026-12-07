import {
  formatFr,
  formatFrNumber,
  formatNumber,
  formatNumberWithUnit,
  formatTsv,
} from "../../lib/format";

export default { title: "Lib/Format", tags: ["autodocs"], parameters: { layout: "padded" } };

export const EngineeringValues = {
  render: () => (
    <ul className="flex w-[460px] flex-col gap-1 bg-panel p-6 rounded-lg border border-hairline font-data text-[12px] text-ink-secondary">
      <li>formatFr(1234.56) : {formatFr(1234.56)}</li>
      <li>formatFrNumber(0.85) : {formatFrNumber(0.85)}</li>
      <li>formatNumber(124860) : {formatNumber(124860)}</li>
      <li>formatNumberWithUnit(48.12, "kN·m") : {formatNumberWithUnit(48.12, "kN·m")}</li>
      <li className="whitespace-pre-wrap">
        formatTsv :
        {formatTsv([
          ["Nœud", "N (kN)"],
          ["N1", "124,8"],
        ])}
      </li>
    </ul>
  ),
};
