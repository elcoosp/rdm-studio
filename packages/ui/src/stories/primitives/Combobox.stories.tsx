import {
  ComboboxContent,
  ComboboxEmpty,
  ComboboxInput,
  ComboboxItem,
  ComboboxRoot,
  ComboboxTrigger,
} from "../../primitives/Combobox";

const SECTIONS = ["IPE 200", "IPE 300", "HEA 200", "UPN 200", "RHS 120×80"];

export default { title: "Primitives/Combobox", tags: ["autodocs"] };

export const SectionPicker = {
  render: () => (
    <ComboboxRoot>
      <ComboboxTrigger aria-label="Choisir un profil">Choisir un profil</ComboboxTrigger>
      <ComboboxContent>
        <ComboboxInput placeholder="Rechercher…" />
        {SECTIONS.map((s) => (
          <ComboboxItem key={s} value={s}>
            {s}
          </ComboboxItem>
        ))}
        <ComboboxEmpty>Aucun profil</ComboboxEmpty>
      </ComboboxContent>
    </ComboboxRoot>
  ),
};
