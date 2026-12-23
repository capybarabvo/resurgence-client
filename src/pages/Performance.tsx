import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useLibrary } from "../lib/library";

interface Perf { launcherMb: number; totalMb: number; games: { id: string; mb: number; cpu: number; secs: number }[] }

const fmtMb = (mb: number) => (mb >= 1024 ? `${(mb / 1024).toFixed(1)} GB` : `${Math.round(mb)} MB`);
const fmtTime = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;

export default function Performance() {
  const { instances } = useLibrary();
  const [p, setP] = useState<Perf | null>(null);

  // Sampled only while this page is open and visible, so the launcher stays light in the background.
  useEffect(() => {
    let alive = true;
    const tick = async () => {
      if (document.hidden) return;
      try {
        const r = await invoke<Perf>("get_performance");
        if (alive) setP(r);
      } catch { /* browser preview */ }
    };
    tick();
    const t = setInterval(tick, 2000);
    return () => { alive = false; clearInterval(t); };
  }, []);

  return (
    <div className="page">
      <header>
        <h1>Performance</h1>
        <p className="muted">Memory and processor use, refreshed every two seconds while this page is open.</p>
      </header>

      <div className="perf-grid">
        <section className="panel glass stat">
          <span className="muted small">Launcher</span>
          <b>{p ? fmtMb(p.launcherMb) : "…"}</b>
          <span className="muted small">memory, including its window</span>
        </section>
        <section className="panel glass stat">
          <span className="muted small">Computer memory</span>
          <b>{p ? fmtMb(p.totalMb) : "…"}</b>
          <span className="muted small">installed in total</span>
        </section>
      </div>

      <section className="group">
        <h2>Running games</h2>
        {!p?.games.length ? (
          <div className="panel glass empty"><p className="muted">No game is running. Press Play to see live numbers.</p></div>
        ) : p.games.map((g) => (
          <div key={g.id} className="panel glass">
            <div className="row-between">
              <strong>{instances.find((i) => i.id === g.id)?.name ?? g.id}</strong>
              <span className="muted small">{fmtMb(g.mb)} · {g.cpu.toFixed(0)}% processor · running {fmtTime(g.secs)}</span>
            </div>
            <div className="bar" role="progressbar" aria-label="Share of your computer's memory" aria-valuenow={Math.round((g.mb / p.totalMb) * 100)}>
              <div className="bar-fill" style={{ transform: `scaleX(${Math.min(1, g.mb / p.totalMb)})` }} />
            </div>
          </div>
        ))}
      </section>
    </div>
  );
}
