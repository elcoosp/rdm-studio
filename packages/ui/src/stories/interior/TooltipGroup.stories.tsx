import { Tooltip, TooltipGroup } from "../../interior/TooltipGroup";
import { Button } from "../../primitives/Button";

const PRESETS = ["Équilibré", "Poutre", "Console"];

export default { title: "Interior/TooltipGroup", component: TooltipGroup, tags: ["autodocs"] };

export const SupportPresets = {
  render: () => (
    <TooltipGroup className="flex gap-2">
      {PRESETS.map((preset) => (
        <Tooltip key={preset} label={`Appliquer « ${preset} » au nœud sélectionné`}>
          <Button variant="outline" size="sm">
            {preset}
          </Button>
        </Tooltip>
      ))}
    </TooltipGroup>
  ),
};
