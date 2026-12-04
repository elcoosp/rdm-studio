
import { MetrologySpecList, MetrologyStatGrid } from "../../interior/MetrologySpecList";

export default { title: "Interior/MetrologySpecList", tags: ["autodocs"] };

export const SnowLoad = {
  render: () => (
    <MetrologySpecList
      items={[
        { label: "qb", value: "0,65", unit: "kN/m²" },
        { label: "ce", value: "1,2" },
      ]}
    />
  ),
};

export const StatGrid = {
  render: () => (
    <MetrologyStatGrid
      stats={[
        { label: "N Ed", value: "124,8", unit: "kN" },
        { label: "M Ed", value: "48,1", unit: "kN·m" },
      ]}
      columns={4}
    />
  ),
};
