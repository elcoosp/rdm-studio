
import { DataTable } from "../../primitives/data-table";

type Row = { id: number; name: string; ratio: number };

const COLUMNS = [
  { accessorKey: "id", header: "ID" },
  { accessorKey: "name", header: "Barre" },
  { accessorKey: "ratio", header: "Taux" },
];

const DATA: Row[] = [
  { id: 1, name: "P1 · IPE 200", ratio: 0.42 },
  { id: 2, name: "P2 · IPE 200", ratio: 0.58 },
  { id: 3, name: "T1 · HEA 200", ratio: 0.94 },
];

export default { title: "Primitives/DataTable", component: DataTable, tags: ["autodocs"] };

export const Members = {
  args: {
    columns: COLUMNS,
    data: DATA,
  },
};
