import { useMemo, useState } from "react";
import { I18nProvider } from "@lingui/react";
import { i18n } from "../i18n/i18n";
import { ExpandablePanel, StatusBadge } from "@rdm-studio/ui/interior";

export type FaqItem = { q: string; a: string; topic?: string };

export default function FaqAccordionIsland({ faq }: { faq: FaqItem[] }): React.ReactElement {
  const [selectedTopic, setSelectedTopic] = useState<string>("__all__");

  const topics = useMemo(() => {
    const seen = new Set<string>();
    const list: string[] = [];
    for (const item of faq) {
      if (item.topic && !seen.has(item.topic)) {
        seen.add(item.topic);
        list.push(item.topic);
      }
    }
    return list;
  }, [faq]);

  const visible = useMemo(() => {
    if (selectedTopic === "__all__") return faq;
    return faq.filter((item) => item.topic === selectedTopic);
  }, [faq, selectedTopic]);

  const allLabel = i18n._({
    id: "site.faq.filter.all",
    message: "Toutes ({count})",
    values: { count: faq.length },
  });

  return (
    <I18nProvider i18n={i18n}>
      {topics.length > 1 && (
        <div
          className="mb-4 flex flex-wrap items-center gap-1.5"
          role="tablist"
          aria-label={i18n._({
            id: "site.faq.filter.aria",
            message: "Filtrer les questions par thème",
          })}
        >
          <button
            type="button"
            onClick={() => setSelectedTopic("__all__")}
            className={
              selectedTopic === "__all__"
                ? "font-data rounded-sm border border-accent bg-accent px-2.5 py-1 text-[11px] font-semibold text-white transition-colors"
                : "font-data rounded-sm border border-hairline bg-canvas px-2.5 py-1 text-[11px] font-medium text-ink-secondary transition-colors hover:border-accent hover:text-accent"
            }
          >
            {allLabel}
          </button>
          {topics.map((topic) => {
            const active = selectedTopic === topic;
            return (
              <button
                key={topic}
                type="button"
                onClick={() => setSelectedTopic(topic)}
                className={
                  active
                    ? "font-data rounded-sm border border-accent bg-accent px-2.5 py-1 text-[11px] font-semibold text-white transition-colors"
                    : "font-data rounded-sm border border-hairline bg-canvas px-2.5 py-1 text-[11px] font-medium text-ink-secondary transition-colors hover:border-accent hover:text-accent"
                }
              >
                {topic}
              </button>
            );
          })}
        </div>
      )}

      <div className="divide-y divide-hairline overflow-hidden rounded-lg border border-hairline bg-canvas">
        {visible.map((item, idx) => {
          const num = String(idx + 1).padStart(2, "0");
          return (
            <div key={item.q} className="px-4 py-1">
              <ExpandablePanel
                defaultOpen={idx === 0}
                title={
                  <span className="flex flex-wrap items-center gap-2 text-[14px] font-semibold text-ink-primary">
                    <span className="font-data rounded-xs border border-hairline bg-panel px-1.5 py-0.5 text-[11px] font-medium text-accent">
                      {num}
                    </span>
                    <span>{item.q}</span>
                    {item.topic && (
                      <StatusBadge tone="accent" mono className="shrink-0">
                        {item.topic}
                      </StatusBadge>
                    )}
                  </span>
                }
              >
                <p className="pl-8 text-[13px] leading-6 text-ink-secondary">{item.a}</p>
              </ExpandablePanel>
            </div>
          );
        })}
      </div>
    </I18nProvider>
  );
}
