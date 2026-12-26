import { useEffect, useState } from "react";
import { ipc } from "@/lib/ipc";
import { formatDuration } from "@/lib/format";
import { MusicIcon, NextIcon, PlayPauseIcon, PrevIcon } from "@/lib/icons";
import { useLive } from "@/state/live";

// TODO(lyrics): fetch https://lrclib.net/api/get?track_name&artist_name&duration
// on track change, parse the LRC lines and highlight by positionMs.

export function MediaPanel() {
  const media = useLive((s) => s.media);
  const position = useInterpolatedPosition();

  if (!media) {
    return <p className="empty">Nothing is playing. Start music in any app and it shows up here.</p>;
  }

  return (
    <div className="media">
      {media.artwork ? (
        <img className="art-lg" src={media.artwork} alt="" />
      ) : (
        <div className="art-lg art-placeholder">
          <MusicIcon size={28} />
        </div>
      )}
      <div className="media-body">
        <div className="media-title">{media.title || "Unknown title"}</div>
        <div className="media-sub">{[media.artist, media.album].filter(Boolean).join(" · ")}</div>
        {media.durationMs > 0 && (
          <div className="scrub">
            <span className="tabular">{formatDuration(position)}</span>
            <input
              type="range"
              min={0}
              max={media.durationMs}
              value={Math.min(position, media.durationMs)}
              onChange={(e) => ipc.media.seek(Number(e.target.value)).catch(console.error)}
            />
            <span className="tabular">{formatDuration(media.durationMs)}</span>
          </div>
        )}
        <div className="transport">
          <button className="icon-btn" aria-label="Previous" onClick={() => ipc.media.control("previous")}>
            <PrevIcon />
          </button>
          <button className="icon-btn icon-btn-lg" aria-label={media.playing ? "Pause" : "Play"} onClick={() => ipc.media.control("toggle-play")}>
            <PlayPauseIcon playing={media.playing} size={22} />
          </button>
          <button className="icon-btn" aria-label="Next" onClick={() => ipc.media.control("next")}>
            <NextIcon />
          </button>
        </div>
      </div>
    </div>
  );
}

/** The backend reports position every ~0.75 s; advance it smoothly between reports. */
function useInterpolatedPosition(): number {
  const media = useLive((s) => s.media);
  const [, tick] = useState(0);
  const [anchor, setAnchor] = useState({ at: Date.now(), pos: 0 });

  useEffect(() => {
    setAnchor({ at: Date.now(), pos: media?.positionMs ?? 0 });
  }, [media?.positionMs, media?.title]);

  useEffect(() => {
    if (!media?.playing) return;
    const id = window.setInterval(() => tick((n) => n + 1), 250);
    return () => window.clearInterval(id);
  }, [media?.playing]);

  if (!media) return 0;
  return media.playing ? anchor.pos + (Date.now() - anchor.at) : anchor.pos;
}
