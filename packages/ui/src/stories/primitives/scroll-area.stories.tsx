import { ScrollArea } from "../../primitives/scroll-area";

export default { title: "Primitives/ScrollArea", component: ScrollArea, tags: ["autodocs"] };

export const LongList = {
  render: () => (
    <ScrollArea className="h-40 w-64 rounded-md border border-hairline">
      <ul className="flex flex-col gap-1 p-3 text-[12px]">
        {Array.from({ length: 24 }, (_, i) => (
          <li key={i} className="text-ink-secondary">
            Barre B{i + 1} · IPE 200 · L = {(2 + i * 0.5).toFixed(1)} m
          </li>
        ))}
      </ul>
    </ScrollArea>
  ),
};
