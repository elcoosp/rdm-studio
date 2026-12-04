
import { LoadingButton } from "../../interior/LoadingButton";

export default { title: "Interior/LoadingButton", component: LoadingButton, tags: ["autodocs"] };

export const Solve = {
  args: {
    children: "Résoudre",
    testId: "solve-button",
    onAction: () => Promise.resolve(),
  },
};
