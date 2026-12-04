
import { MetrologyTable } from "../../interior/MetrologyTable";

export default { title: "Interior/MetrologyTable", component: MetrologyTable, tags: ["autodocs"] };

export const NodeForces = {
  args: {
    columns: [{ header: "Nœud" }, { header: "N_G (kN)", align: "right" }],
    rows: [
      ["N1", "12,4"],
      ["N2", "48,1"],
    ],
    selectedRowIndex: 1,
  },
};
