// The island's tabs. Add a feature: write its panel, add one entry here.
// `backend` lists the catalog ids (src-tauri/src/features/mod.rs) the tab
// depends on; a tab whose backends are all `planned` is shown dimmed.

import type { ComponentType, ReactNode } from "react";
import {
  AlarmIcon,
  BellIcon,
  BroadcastIcon,
  ClipboardIcon,
  GridIcon,
  InboxIcon,
  MusicIcon,
  PhoneIcon,
  SlidersIcon,
  SparkleIcon,
} from "@/lib/icons";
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
  icon: ReactNode;
  backend: string[];
  Panel: ComponentType;
}

const TAB_ICON = 16;

export const FEATURE_TABS: FeatureTab[] = [
  { id: "media", title: "Now playing", icon: <MusicIcon size={TAB_ICON} />, backend: ["media", "lyrics"], Panel: MediaPanel },
  {
    id: "controls",
    title: "Quick controls",
    icon: <SlidersIcon size={TAB_ICON} />,
    backend: ["volume", "mic-mute", "quick-settings", "capture"],
    Panel: ControlsPanel,
  },
  { id: "clipboard", title: "Clipboard", icon: <ClipboardIcon size={TAB_ICON} />, backend: ["clipboard"], Panel: ClipboardPanel },
  { id: "shelf", title: "File shelf", icon: <InboxIcon size={TAB_ICON} />, backend: ["shelf"], Panel: ShelfPanel },
  { id: "reminders", title: "Reminders", icon: <AlarmIcon size={TAB_ICON} />, backend: ["reminders"], Panel: RemindersPanel },
  { id: "widgets", title: "Widgets", icon: <GridIcon size={TAB_ICON} />, backend: ["widgets", "stats"], Panel: WidgetsPanel },
  {
    id: "phone",
    title: "Phone",
    icon: <PhoneIcon size={TAB_ICON} />,
    backend: ["send-to-phone", "phone-remote"],
    Panel: plannedPanel("Phone", ["send-to-phone", "phone-remote"]),
  },
  {
    id: "agents",
    title: "AI agents",
    icon: <SparkleIcon size={TAB_ICON} />,
    backend: ["agents"],
    Panel: plannedPanel("AI agents", ["agents"]),
  },
  {
    id: "notifications",
    title: "Notifications",
    icon: <BellIcon size={TAB_ICON} />,
    backend: ["notifications"],
    Panel: plannedPanel("Notifications", ["notifications"]),
  },
  {
    id: "stream",
    title: "Stream & web",
    icon: <BroadcastIcon size={TAB_ICON} />,
    backend: ["stream", "web-drawer"],
    Panel: plannedPanel("Stream & web drawer", ["stream", "web-drawer"]),
  },
];
