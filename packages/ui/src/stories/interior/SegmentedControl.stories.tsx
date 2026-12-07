import { SegmentedControl } from "../../interior/SegmentedControl";

export default {
  title: "Interior/SegmentedControl",
  component: SegmentedControl,
  tags: ["autodocs"],
};

export const SlsLimit = {
  args: {
    label: "Limite de flèche ELS",
    value: "250",
    onValueChange: () => {},
    options: [
      { value: "200", label: "L/200" },
      { value: "250", label: "L/250" },
      { value: "300", label: "L/300" },
    ],
  },
};
