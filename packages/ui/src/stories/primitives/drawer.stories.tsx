import {
  DrawerClose,
  DrawerContent,
  DrawerDescription,
  DrawerRoot,
  DrawerTitle,
  DrawerTrigger,
} from "../../primitives/drawer";
import { Button } from "../../primitives/Button";

export default { title: "Primitives/Drawer", tags: ["autodocs"] };

export const BottomSheet = {
  render: () => (
    <DrawerRoot>
      <DrawerTrigger asChild>
        <Button>Ouvrir le panneau bas</Button>
      </DrawerTrigger>
      <DrawerContent>
        <DrawerTitle>Sélection de barres</DrawerTitle>
        <DrawerDescription>Filtre par famille de profils et par niveau.</DrawerDescription>
        <DrawerClose asChild>
          <Button variant="secondary">Fermer</Button>
        </DrawerClose>
      </DrawerContent>
    </DrawerRoot>
  ),
};
