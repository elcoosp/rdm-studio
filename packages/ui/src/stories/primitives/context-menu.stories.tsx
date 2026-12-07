import {
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuLabel,
  ContextMenuRoot,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "../../primitives/context-menu";

export default { title: "Primitives/ContextMenu", tags: ["autodocs"] };

export const NodeActions = {
  render: () => (
    <ContextMenuRoot>
      <ContextMenuTrigger className="flex h-32 w-64 items-center justify-center rounded-md border border-dashed border-hairline text-[12px] text-ink-muted">
        Clic droit sur le nœud N4
      </ContextMenuTrigger>
      <ContextMenuContent>
        <ContextMenuLabel>Nœud N4</ContextMenuLabel>
        <ContextMenuItem>Déplacer</ContextMenuItem>
        <ContextMenuItem>Verrouiller Uz</ContextMenuItem>
        <ContextMenuSeparator />
        <ContextMenuItem>Supprimer</ContextMenuItem>
      </ContextMenuContent>
    </ContextMenuRoot>
  ),
};
