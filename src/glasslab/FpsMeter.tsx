// Frame rate and frame time of the lab page itself: shows whether the test
// content behind the glass is moving smoothly. (The glass composites in its
// own process and does not report its frame times to the page.)

import { useRef, useState } from "react";
import { useFrame } from "./useFrame";

const HISTORY = 120;
const BUDGET_MS = 1000 / 60;

export function FpsMeter() {
  const times = useRef<number[]>([]);
  const last = useRef(0);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [stats, setStats] = useState({ fps: 0, avg: 0, worst: 0 });
  const lastReport = useRef(0);

  useFrame((_, now) => {
    if (last.current) {
      times.current.push(now - last.current);
      if (times.current.length > HISTORY) times.current.shift();
    }
    last.current = now;

    const c = canvas.current;
    const ctx = c?.getContext("2d");
    if (c && ctx) {
      ctx.clearRect(0, 0, c.width, c.height);
      const scale = c.height / (BUDGET_MS * 3);
      ctx.strokeStyle = "rgba(255,255,255,0.25)";
      ctx.beginPath();
      ctx.moveTo(0, c.height - BUDGET_MS * scale);
      ctx.lineTo(c.width, c.height - BUDGET_MS * scale);
      ctx.stroke();
      times.current.forEach((ms, i) => {
        ctx.fillStyle = ms > BUDGET_MS * 1.5 ? "#ff453a" : "#34c759";
        const barH = Math.min(c.height, ms * scale);
        ctx.fillRect((i * c.width) / HISTORY, c.height - barH, c.width / HISTORY, barH);
      });
    }

    if (now - lastReport.current > 500 && times.current.length) {
      lastReport.current = now;
      const recent = times.current.slice(-60);
      const avg = recent.reduce((a, b) => a + b, 0) / recent.length;
      setStats({ fps: 1000 / avg, avg, worst: Math.max(...recent) });
    }
  });

  return (
    <div className="lab-fps">
      <div className="lab-fps-numbers">
        <strong>{stats.fps.toFixed(0)} fps</strong>
        <span>{stats.avg.toFixed(1)} ms avg</span>
        <span>{stats.worst.toFixed(1)} ms worst</span>
      </div>
      <canvas ref={canvas} width={240} height={40} />
    </div>
  );
}
