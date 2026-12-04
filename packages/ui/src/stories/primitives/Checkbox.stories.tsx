
import { Checkbox } from "../../primitives/Checkbox";

export default { title: "Primitives/Checkbox", component: Checkbox, tags: ["autodocs"] };

export const Unchecked = { args: { "aria-label": "Inclure le poids propre" } };
export const Checked = { args: { "aria-label": "Inclure le poids propre", defaultChecked: true } };
export const Disabled = { args: { "aria-label": "Verrouillé", disabled: true } };
