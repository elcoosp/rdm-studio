import { UtilizationProgress } from "../../primitives/Progress";

export default {
  title: "Primitives/UtilizationProgress",
  component: UtilizationProgress,
  tags: ["autodocs"],
};

export const Low = { args: { value: 0.35, "aria-label": "Taux de travail 0,35" } };
export const NearLimit = { args: { value: 0.86, "aria-label": "Taux de travail 0,86" } };
export const Over = { args: { value: 1.15, "aria-label": "Taux de travail 1,15" } };
