import { Badge } from "../../primitives/Badge";

export default { title: "Primitives/Badge", component: Badge, tags: ["autodocs"] };

export const Variants = {
  render: () => (
    <div className="flex flex-wrap items-center gap-2">
      <Badge>Neutral</Badge>
      <Badge variant="accent" mono>
        EN 1993-1-1
      </Badge>
      <Badge variant="pass">Pass</Badge>
      <Badge variant="fail">Fail</Badge>
      <Badge variant="warn">Warn</Badge>
      <Badge variant="outline" size="sm">
        outline sm
      </Badge>
    </div>
  ),
};
