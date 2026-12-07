import { Alert } from "../../primitives/Alert";

export default { title: "Primitives/Alert", component: Alert, tags: ["autodocs"] };

export const Info = {
  args: { tone: "info", children: "Modèle vérifié : 12 nœuds, 14 barres, 4 appuis." },
};
export const Warn = {
  args: { tone: "warn", children: "Taux de travail 0,97 — approche de la limite élastique." },
};
export const Fail = {
  args: { tone: "fail", children: "Flambement z : χ = 0,42 — vérification EC3 non satisfaite." },
};
export const Pass = {
  args: { tone: "pass", children: "Toutes les combinaisons ELU/ELS sont vérifiées." },
};
