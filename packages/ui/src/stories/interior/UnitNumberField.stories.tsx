import { UnitNumberField } from "../../interior/UnitNumberField";

export default {
  title: "Interior/UnitNumberField",
  component: UnitNumberField,
  tags: ["autodocs"],
};

export const WidthInput = {
  args: {
    label: "B",
    value: 0.5,
    scale: 1000,
    unit: "mm",
    min: 0,
    step: 10,
    onValueChange: () => {},
  },
};
