import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "../../primitives/table";

export default { title: "Primitives/Table", tags: ["autodocs"] };

export const Reactions = {
  render: () => (
    <Table className="w-[320px]">
      <TableHeader>
        <TableRow>
          <TableHead>Appui</TableHead>
          <TableHead>N (kN)</TableHead>
          <TableHead>Vz (kN)</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        <TableRow>
          <TableCell>N1</TableCell>
          <TableCell>124,8</TableCell>
          <TableCell>-42,1</TableCell>
        </TableRow>
        <TableRow>
          <TableCell>N3</TableCell>
          <TableCell>118,2</TableCell>
          <TableCell>-40,6</TableCell>
        </TableRow>
      </TableBody>
    </Table>
  ),
};
