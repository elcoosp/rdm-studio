import {
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogRoot,
  DialogTitle,
  DialogTrigger,
} from "../../primitives/Dialog";
import { Button } from "../../primitives/Button";

export default { title: "Primitives/Dialog", tags: ["autodocs"] };

export const Triggered = {
  render: () => (
    <DialogRoot>
      <DialogTrigger render={<Button>Ouvrir la fenêtre</Button>} />
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Importer un modèle .rdm</DialogTitle>
          <DialogDescription>
            Le fichier est validé par le schéma strict avant d'atteindre le solveur.
          </DialogDescription>
        </DialogHeader>
        <DialogClose render={<Button variant="secondary">Fermer</Button>} />
      </DialogContent>
    </DialogRoot>
  ),
};
