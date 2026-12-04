
import { PopoverClose, PopoverContent, PopoverRoot, PopoverTrigger } from "../../primitives/Popover";
import { Button } from "../../primitives/Button";

export default { title: "Primitives/Popover", tags: ["autodocs"] };

export const Triggered = {
  render: () => (
    <PopoverRoot>
      <PopoverTrigger asChild>
        <Button variant="outline">Pourquoi ?</Button>
      </PopoverTrigger>
      <PopoverContent>
        <p className="max-w-[260px] text-[12px] text-ink-secondary">
          χ_LT provient de EN 1993-1-1 §6.3.2.3 avec Cmi = 1 (Annexe A).
        </p>
        <PopoverClose asChild>
          <Button size="sm" variant="ghost">Fermer</Button>
        </PopoverClose>
      </PopoverContent>
    </PopoverRoot>
  ),
};
