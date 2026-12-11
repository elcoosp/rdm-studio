import { StatusBadge } from "../../interior/StatusBadge";

export default { title: "Interior/StatusBadge", component: StatusBadge, tags: ["autodocs"] };

export const Tones = {
  render: () => (
    <div className="flex flex-wrap gap-2">
      <StatusBadge tone="pass">Vérifié</StatusBadge>
      <StatusBadge tone="fail">Non vérifié</StatusBadge>
      <StatusBadge tone="warn">Limite</StatusBadge>
      <StatusBadge tone="accent" mono>
        EN 1993-1-1
      </StatusBadge>
    </div>
  ),
};
