
import { LikeBurst } from "../../interior/LikeBurst";

export default { title: "Interior/LikeBurst", component: LikeBurst, tags: ["autodocs"] };

export const Recommend = {
  args: {
    label: "Soutenir",
    activeLabel: "Recommandé",
    onCommit: () => Promise.resolve(),
  },
};
