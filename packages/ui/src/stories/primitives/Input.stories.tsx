import { Input } from "../../primitives/Input";

export default { title: "Primitives/Input", component: Input, tags: ["autodocs"] };

export const Default = { args: { placeholder: "Nom du modèle", "aria-label": "Nom du modèle" } };
export const WithValue = {
  args: { defaultValue: "Portique EC3 — R+1", "aria-label": "Nom du modèle" },
};
export const Disabled = {
  args: { disabled: true, value: "Lecture seule", "aria-label": "Lecture seule" },
};
