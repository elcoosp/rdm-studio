import {
  NumberFieldDecrement,
  NumberFieldGroup,
  NumberFieldIncrement,
  NumberFieldInput,
  NumberFieldRoot,
} from "../../primitives/NumberField";

export default { title: "Primitives/NumberField", tags: ["autodocs"] };

export const Stepper = {
  render: () => (
    <NumberFieldRoot defaultValue={120} min={0} max={600} step={10}>
      <NumberFieldGroup>
        <NumberFieldDecrement aria-label="Diminuer" />
        <NumberFieldInput aria-label="Charge q (kN/m)" />
        <NumberFieldIncrement aria-label="Augmenter" />
      </NumberFieldGroup>
    </NumberFieldRoot>
  ),
};
