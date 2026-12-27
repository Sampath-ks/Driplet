import { useEffect, useState } from "react";
import { useLive } from "@/state/live";
import { FEATURE_TABS } from "@/features/registry";

export function ExpandedView() {
  const [active, setActive] = useState(FEATURE_TABS[0].id);
  const catalog = useLive((s) => s.features);
  const openTab = useLive((s) => s.openTab);
  useEffect(() => {
    if (openTab && FEATURE_TABS.some((t) => t.id === openTab)) setActive(openTab);
  }, [openTab]);
  const tab = FEATURE_TABS.find((t) => t.id === active) ?? FEATURE_TABS[0];
  // The island's height follows the tab (Island.tsx reads it).
  useEffect(() => {
    useLive.getState().set({ activeTab: tab.id });
  }, [tab.id]);
  const Panel = tab.Panel;

  const statusOf = (id: string) => catalog.find((f) => f.id === id)?.status ?? "planned";

  return (
    <div className="expanded">
      <nav className="tabs" role="tablist">
        {FEATURE_TABS.map((t) => (
          <button
            key={t.id}
            role="tab"
            aria-selected={t.id === active}
            className="tab"
            data-planned={t.backend.every((id) => statusOf(id) === "planned")}
            title={t.title}
            onClick={() => setActive(t.id)}
          >
            <span aria-hidden>{t.icon}</span>
          </button>
        ))}
      </nav>
      <section className="panel" role="tabpanel" aria-label={tab.title}>
        <Panel />
      </section>
    </div>
  );
}
