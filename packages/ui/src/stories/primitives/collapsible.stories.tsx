
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from "../../primitives/collapsible";
import { Button } from "../../primitives/Button";

export default { title: "Primitives/Collapsible", tags: ["autodocs"] };

export const Default = {
  render: () => (
    <Collapsible>
      <CollapsibleTrigger asChild>
        <Button variant="ghost" size="sm">Détails du calcul</Button>
      </CollapsibleTrigger>
      <CollapsibleContent>
        <p className="text-[12px] text-ink-secondary">χ·A·fy/γM1 — 9 étapes intermédiaires.</p>
      </CollapsibleContent>
    </Collapsible>
  ),
};
