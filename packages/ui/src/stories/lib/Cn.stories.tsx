import { cn } from "../../lib/cn";

export default { title: "Lib/cn", tags: ["autodocs"], parameters: { layout: "padded" } };

export const Merge = {
  render: () => (
    <div className="bg-panel p-6 rounded-lg border border-hairline">
      <div
        className={cn(
          "rounded-sm border border-hairline p-3 text-[12px]",
          "border-accent bg-accent-tint",
        )}
      >
        tailwind-merge : border-hairline cède à border-accent
      </div>
    </div>
  ),
};
