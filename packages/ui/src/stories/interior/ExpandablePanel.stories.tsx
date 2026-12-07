import { ExpandablePanel } from "../../interior/ExpandablePanel";

export default {
  title: "Interior/ExpandablePanel",
  component: ExpandablePanel,
  tags: ["autodocs"],
};

export const Moments = {
  args: {
    title: "Moments concentrés (Mx, My, Mz en N·m)",
    defaultOpen: true,
    children: <p className="text-[12px] text-ink-secondary">Mz = 4,8 kN·m à 1/3 de portée.</p>,
  },
};
