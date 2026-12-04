
import { DropdownMenuCheckboxItem, DropdownMenuContent, DropdownMenuItem, DropdownMenuLabel, DropdownMenuRoot, DropdownMenuSeparator, DropdownMenuTrigger } from "../../primitives/dropdown-menu";
import { Button } from "../../primitives/Button";

export default { title: "Primitives/DropdownMenu", tags: ["autodocs"] };

export const LayersMenu = {
  render: () => (
    <DropdownMenuRoot>
      <DropdownMenuTrigger asChild>
        <Button variant="outline">Calques</Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent>
        <DropdownMenuLabel>Affichage</DropdownMenuLabel>
        <DropdownMenuCheckboxItem checked>Nœuds</DropdownMenuCheckboxItem>
        <DropdownMenuCheckboxItem checked>Barres</DropdownMenuCheckboxItem>
        <DropdownMenuCheckboxItem>Dimensions</DropdownMenuCheckboxItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem>Réinitialiser la vue</DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenuRoot>
  ),
};
