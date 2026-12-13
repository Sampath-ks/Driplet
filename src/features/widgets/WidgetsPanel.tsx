import { useLive } from "@/state/live";
import { useNow } from "@/lib/useNow";

// TODO(widgets): world clock, weather, to-do, photos, device batteries,
// focus timer, and "pin to desktop" (a separate always-on-bottom window).

export function WidgetsPanel() {
  const stats = useLive((s) => s.stats);
  const now = useNow(1000);
  const date = new Date(now);

  return (
    <div className="widgets">
      <div className="widget">
        <div className="widget-big tabular">
          {date.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}
        </div>
        <div className="muted">{date.toLocaleDateString([], { weekday: "long", month: "long", day: "numeric" })}</div>
      </div>
      <div className="widget">
        <div className="widget-label">CPU</div>
        <div className="widget-big tabular">{stats ? `${Math.round(stats.cpuPercent)}%` : "–"}</div>
      </div>
      <div className="widget">
        <div className="widget-label">Memory</div>
        <div className="widget-big tabular">
          {stats ? `${(stats.ramUsedMb / 1024).toFixed(1)} GB` : "–"}
        </div>
        {stats && <div className="muted">of {(stats.ramTotalMb / 1024).toFixed(0)} GB</div>}
      </div>
      <div className="widget">
        <div className="widget-label">GPU</div>
        <div className="widget-big tabular">{stats?.gpuPercent != null ? `${Math.round(stats.gpuPercent)}%` : "–"}</div>
      </div>
    </div>
  );
}
