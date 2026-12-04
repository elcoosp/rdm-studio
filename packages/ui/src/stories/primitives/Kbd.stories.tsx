
import { Kbd } from "../../primitives/Kbd";

export default { title: "Primitives/Kbd", component: Kbd, tags: ["autodocs"] };

export const Shortcuts = {
  render: () => (
    <div className="flex items-center gap-2">
      <Kbd>Ctrl</Kbd>
      <span className="text-[12px] text-ink-muted">+</span>
      <Kbd>K</Kbd>
      <span className="text-[12px] text-ink-muted">Palette de commandes</span>
    </div>
  ),
};
