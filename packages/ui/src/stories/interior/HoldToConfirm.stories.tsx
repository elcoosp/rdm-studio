
import { HoldToConfirm } from "../../interior/HoldToConfirm";

export default { title: "Interior/HoldToConfirm", component: HoldToConfirm, tags: ["autodocs"] };

export const ClearLoads = {
  args: {
    children: "Effacer toutes les charges",
    onConfirm: () => {},
    confirmLabel: "Vidées",
    testId: "clear-loads",
  },
};
