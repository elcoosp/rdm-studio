import { ToggleGroupItem, ToggleGroupRoot } from "../../primitives/toggle-group";

export default { title: "Primitives/ToggleGroup", tags: ["autodocs"] };

export const DeformedShapeScale = {
  render: () => (
    <ToggleGroupRoot defaultValue={["svm"]} aria-label="Échelle de déformée">
      <ToggleGroupItem value="ec3">EC3</ToggleGroupItem>
      <ToggleGroupItem value="svm">Von Mises</ToggleGroupItem>
      <ToggleGroupItem value="auto">Auto</ToggleGroupItem>
    </ToggleGroupRoot>
  ),
};
