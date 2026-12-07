import { Button } from "../../primitives/Button";

export default { title: "Primitives/Button", component: Button, tags: ["autodocs"] };

export const Variants = {
  render: () => (
    <div className="flex flex-wrap items-center gap-2">
      <Button>Calculer</Button>
      <Button variant="secondary">Secondaire</Button>
      <Button variant="outline">Contour</Button>
      <Button variant="ghost">Fantôme</Button>
      <Button variant="subtle">Subtil</Button>
      <Button variant="danger">Supprimer</Button>
    </div>
  ),
};

export const Sizes = {
  render: () => (
    <div className="flex flex-wrap items-center gap-2">
      <Button size="xs">XS</Button>
      <Button size="sm">SM</Button>
      <Button size="md">MD</Button>
      <Button size="lg">LG</Button>
    </div>
  ),
};

export const WithShortcut = { args: { shortcut: "Ctrl+K", children: "Palette de commandes" } };
export const Loading = { args: { loading: true, children: "Résolution…" } };
export const Active = { args: { active: true, children: "P-Δ activé" } };
export const AsChildLink = {
  render: () => (
    <Button asChild>
      <a href="https://rdm-studio.dev" target="_blank" rel="noreferrer">
        Ouvrir la doc
      </a>
    </Button>
  ),
};
