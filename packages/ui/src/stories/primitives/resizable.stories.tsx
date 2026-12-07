import { DesktopSplit } from "../../primitives/resizable";

export default { title: "Primitives/DesktopSplit", component: DesktopSplit, tags: ["autodocs"] };

export const StudioLayout = {
  render: () => (
    <div className="h-64 w-[720px]">
      <DesktopSplit
        main={
          <div className="flex h-full items-center justify-center bg-canvas text-[12px] text-ink-muted">
            Vue 3D
          </div>
        }
        inspector={
          <div className="flex h-full items-center justify-center bg-panel-subtle text-[12px] text-ink-muted">
            Inspecteur
          </div>
        }
      />
    </div>
  ),
};
