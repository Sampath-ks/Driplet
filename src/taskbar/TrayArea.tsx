// Right side of the bar: now playing, tray, language, status, clock, bell.
//
// Every system button DELEGATES to the real Windows surface (see
// taskbar/shell.rs) instead of imitating it, so Wi-Fi, volume, battery,
// the calendar and notifications keep all their native features:
//   chevron           → the real hidden-icons flyout, moved above it
//                       (Settings › Taskbar when Windows has no chevron)
//   language          → the input switcher (Win+Space)
//   Wi-Fi/vol/battery → Quick Settings (Win+A)
//   clock, bell       → Notification Center + calendar (Win+N)

import type { MouseEvent } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ipc, type ShellAction } from "@/lib/ipc";
import { MusicIcon, PlayPauseIcon } from "@/lib/icons";
import { useNow } from "@/lib/useNow";
import { useLive } from "@/state/live";

const ICON_PROPS = { width: 16, height: 16, viewBox: "0 0 24 24", fill: "none", stroke: "currentColor", strokeWidth: 2, strokeLinecap: "round" as const, strokeLinejoin: "round" as const };

const shell = (action: ShellAction) => () => ipc.shell.action(action).catch(console.error);

/** Opens the hidden-icons flyout centred above the button that was clicked. */
async function openOverflow(e: MouseEvent<HTMLButtonElement>) {
  const r = e.currentTarget.getBoundingClientRect();
  const scale = window.devicePixelRatio;
  const origin = await getCurrentWindow().outerPosition();
  const x = Math.round(origin.x + (r.left + r.width / 2) * scale);
  const top = Math.round(origin.y + r.top * scale);
  ipc.shell.trayOverflow(x, top).catch(console.error);
}

export function TrayArea() {
  const media = useLive((s) => s.media);
  const settings = useLive((s) => s.settings);
  const now = useNow(1000);
  const date = new Date(now);
  const [lang, region] = (navigator.language || "en-US").split("-");
  const showMedia = settings?.taskbarShowMedia ?? true;
  const showTray = settings?.taskbarShowTray ?? true;
  const showClock = settings?.taskbarShowClock ?? true;

  return (
    <>
      {showMedia && (
        <div className="tray-media">
          {media?.artwork ? (
            <img src={media.artwork} alt="" />
          ) : (
            <span className="tray-media-empty">
              <MusicIcon size={14} />
            </span>
          )}
          <button
            className="tray-btn"
            aria-label={media?.playing ? "Pause" : "Play"}
            onClick={() => ipc.media.control("toggle-play").catch(() => {})}
          >
            <PlayPauseIcon playing={media?.playing ?? false} size={16} />
          </button>
        </div>
      )}

      {showTray && (
        <>
          <button className="tray-btn" aria-label="Show hidden icons" title="Show hidden icons" onClick={(e) => void openOverflow(e)}>
            <svg {...ICON_PROPS}><path d="m6 15 6-6 6 6" /></svg>
          </button>

          <button className="tray-lang tray-btn" aria-label="Input language" onClick={shell("language")}>
            <span>{lang.toUpperCase()}</span>
            <small>{(region ?? "").toUpperCase()}</small>
          </button>

          <button className="tray-status tray-btn" aria-label="Quick Settings: network, volume, battery" onClick={shell("quick-settings")}>
            <svg {...ICON_PROPS}><path d="M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0" /><circle cx="12" cy="19.5" r="0.6" fill="currentColor" /></svg>
            <svg {...ICON_PROPS}><path d="M4 9v6h4l5 4V5L8 9H4z" /><path d="M16.5 8.5a5 5 0 0 1 0 7" /></svg>
            <svg {...ICON_PROPS}><rect x="3" y="7" width="16" height="10" rx="2" /><path d="M22 11v2" /><path d="m11 9-2 3h3l-2 3" /></svg>
          </button>
        </>
      )}

      {showClock && (
        <button className="tray-clock tabular tray-btn" aria-label="Calendar and notifications" onClick={shell("notifications")}>
          <span>{date.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}</span>
          <small>{date.toLocaleDateString("en-GB").replaceAll("/", "-")}</small>
        </button>
      )}

      <button className="tray-btn" aria-label="Notifications" onClick={shell("notifications")}>
        <svg {...ICON_PROPS}><path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9" /><path d="M10.3 21a1.94 1.94 0 0 0 3.4 0" /></svg>
      </button>
    </>
  );
}
