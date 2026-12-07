import { UtilizationMeterList } from "../../interior/UtilizationMeterList";

export default {
  title: "Interior/UtilizationMeterList",
  component: UtilizationMeterList,
  tags: ["autodocs"],
};

export const Ec3Checks = {
  args: {
    meters: [
      { clause: "EN 1993-1-1:6.3.2", label: "Flambement y", ratio: 0.74 },
      { clause: "EN 1993-1-1:6.3.2", label: "Flambement z", ratio: 0.85 },
      { clause: "EN 1993-1-1:6.2", label: "Section", ratio: 1.25 },
    ],
  },
};
