
import { DialogClose, DialogContent, DialogDescription, DialogHeader, DialogRoot, DialogTitle, DialogTrigger } from "../../primitives/Dialog";
import { Button } from "../../primitives/Button";

export default { title: "Primitives/Dialog", tags: ["autodocs"] };

export const Triggered = {
  render: () => (
    <DialogRoot>
      <DialogTrigger asChild>
        <Button>Ouvrir la fenêtre</Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Importer un modèle .rdm</DialogTitle>
          <DialogDescription>
            Le fichier est validé par le schéma strict avant d'atteindre le solveur.
          </DialogDescription>
        </DialogHeader>
        <DialogClose asChild>
          <Button variant="secondary">Fermer</Button>
        </DialogClose>
      </DialogContent>
    </DialogRoot>
  ),
};
