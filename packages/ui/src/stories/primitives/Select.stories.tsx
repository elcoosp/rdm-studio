import {
  SelectContent,
  SelectItem,
  SelectRoot,
  SelectTrigger,
  SelectValue,
} from "../../primitives/Select";

export default { title: "Primitives/Select", tags: ["autodocs"] };

export const NationalAnnex = {
  render: () => (
    <SelectRoot defaultValue="FR">
      <SelectTrigger aria-label="Annexe nationale" className="w-40">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        <SelectItem value="FR">France (NF EN)</SelectItem>
        <SelectItem value="BE">Belgique (NBN)</SelectItem>
        <SelectItem value="DE">Allemagne (DIN)</SelectItem>
        <SelectItem value="UK">Royaume-Uni (BS)</SelectItem>
        <SelectItem value="EN">Recommandation EN</SelectItem>
      </SelectContent>
    </SelectRoot>
  ),
};
