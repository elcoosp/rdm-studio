
import { Textarea } from "../../primitives/Textarea";

export default { title: "Primitives/Textarea", component: Textarea, tags: ["autodocs"] };

export const Default = { args: { placeholder: "Note de calcul…", "aria-label": "Note de calcul" } };
export const Filled = {
  args: {
    defaultValue: "Appui enélastique k_z = 2,0e7 N/m — semelle EN 1997-1.",
    "aria-label": "Note de calcul",
  },
};
