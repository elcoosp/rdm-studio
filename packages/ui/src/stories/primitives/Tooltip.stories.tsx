
import { TooltipContent, TooltipProvider, TooltipRoot, TooltipTrigger } from "../../primitives/Tooltip";
import { Button } from "../../primitives/Button";

export default { title: "Primitives/Tooltip", tags: ["autodocs"] };

export const ProviderTooltip = {
  render: () => (
    <TooltipProvider delay={120}>
      <TooltipRoot>
        <TooltipTrigger asChild>
          <Button variant="outline">CalcTrace</Button>
        </TooltipTrigger>
        <TooltipContent>Formule complète + clause EN cliquable.</TooltipContent>
      </TooltipRoot>
    </TooltipProvider>
  ),
};
