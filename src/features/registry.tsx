// The island's tabs. Add a feature: write its panel, add one entry here.
// `backend` lists the catalog ids (src-tauri/src/features/mod.rs) the tab
// depends on; a tab whose backends are all `planned` is shown dimmed.

import type { ComponentType } from "react";
import { MediaPanel } from "./media/MediaPanel";
import { ControlsPanel } from "./controls/ControlsPanel";
import { ClipboardPanel } from "./clipboard/ClipboardPanel";
import { ShelfPanel } from "./shelf/ShelfPanel";
import { RemindersPanel } from "./reminders/RemindersPanel";
import { WidgetsPanel } from "./widgets/WidgetsPanel";
import { plannedPanel } from "./planned/PlannedPanel";

export interface FeatureTab {
  id: string;
  title: string;
  icon: string;
  backend: string[];
  Panel: ComponentType;
}

export const FEATURE_TABS: FeatureTab[] = [
  { id: "media", title: "Now playing", icon: "♪", backend: ["media", "lyrics"], Panel: MediaPanel },
  { id: "controls", title: "Quick controls", icon: "◐", backend: ["volume", "mic-mute", "quick-settings", "capture"], Panel: ControlsPanel },
  { id: "clipboard", title: "Clipboard", icon: "⧉", backend: ["clipboard"], Panel: ClipboardPanel },
  { id: "shelf", title: "File shelf", icon: "⇩", backend: ["shelf"], Panel: ShelfPanel },
  { id: "reminders", title: "Reminders", icon: "⏰", backend: ["reminders"], Panel: RemindersPanel },
  { id: "widgets", title: "Widgets", icon: "▦", backend: ["widgets", "stats"], Panel: WidgetsPanel },
  {
    id: "phone",
    title: "Phone",
    icon: "📱",
    backend: ["send-to-phone", "phone-remote"],
    Panel: plannedPanel("Phone", ["send-to-phone", "phone-remote"]),
  },
  {
    id: "agents",
    title: "AI agents",
    icon: "✦",
    backend: ["agents"],
    Panel: plannedPanel("AI agents", ["agents"]),
  },
  {
    id: "notifications",
    title: "Notifications",
    icon: "🔔",
    backend: ["notifications"],
    Panel: plannedPanel("Notifications", ["notifications"]),
  },
  {
    id: "stream",
    title: "Stream & web",
    icon: "◉",
    backend: ["stream", "web-drawer"],
    Panel: plannedPanel("Stream & web drawer", ["stream", "web-drawer"]),
  },
];
