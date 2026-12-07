import { TEST_IDS } from "../../testIds";

export default { title: "Lib/TestIds", tags: ["autodocs"], parameters: { layout: "padded" } };

export const Registry = {
  render: () => (
    <div className="w-[560px] bg-panel p-6 rounded-lg border border-hairline">
      <p className="mb-3 text-[12px] text-ink-secondary">
        {Object.keys(TEST_IDS).length} identifiants enregistrés (tri alphabétique, source de vérité
        E2E).
      </p>
      <ul className="grid grid-cols-2 gap-x-4 gap-y-1 font-data text-[10px] text-ink-muted">
        {Object.entries(TEST_IDS).map(([key, value]) => (
          <li key={key}>
            {key} → {value}
          </li>
        ))}
      </ul>
    </div>
  ),
};
