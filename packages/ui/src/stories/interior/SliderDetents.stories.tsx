
import { SliderDetents } from "../../interior/SliderDetents";

export default { title: "Interior/SliderDetents", component: SliderDetents, tags: ["autodocs"] };

export const CutStation = {
  args: {
    label: "Position de la coupe",
    min: 0,
    max: 1,
    step: 0.01,
    value: 0.5,
    onValueChange: () => {},
  },
};
