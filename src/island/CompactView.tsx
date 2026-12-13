// What the collapsed island shows, by priority: call > media > clock.

import { useLive } from "@/state/live";
import { useNow } from "@/lib/useNow";
import { formatClock, formatDuration } from "@/lib/format";

export function CompactView() {
  const media = useLive((s) => s.media);
  const callStartedAt = useLive((s) => s.callStartedAt);
  const micMuted = useLive((s) => s.micMuted);
  const now = useNow(1000);

  if (callStartedAt) {
    return (
      <div className="compact">
        <span className={`dot ${micMuted ? "dot-muted" : "dot-live"}`} />
        <span className="compact-text">{micMuted ? "Muted" : "On a call"}</span>
        <span className="compact-meta tabular">{formatDuration(now - callStartedAt)}</span>
      </div>
    );
  }

  if (media?.playing) {
    return (
      <div className="compact">
        {media.artwork ? <img className="art-xs" src={media.artwork} alt="" /> : <span className="dot dot-live" />}
        <span className="compact-text">{media.title}</span>
        <span className="eq" aria-hidden>
          <i />
          <i />
          <i />
        </span>
      </div>
    );
  }

  return (
    <div className="compact compact-center">
      <span className="compact-meta tabular">{formatClock(now)}</span>
    </div>
  );
}
