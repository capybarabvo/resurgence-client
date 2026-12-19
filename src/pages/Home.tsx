import { Play } from "lucide-react";
import Scene from "../components/Scene";
import type { AppInfo } from "../lib/api";
import type { Launcher } from "../lib/useLauncher";

function stageText(p: { stage: string; done: number; total: number }) {
  if (p.stage.includes("Java")) return `${p.stage} · ${p.done}%`;
  return `${p.stage}${p.total > 1 ? ` · ${p.done}/${p.total}` : ""}`;
}

export default function Home({ info, launcher, accountName, instanceName }: { info: AppInfo; launcher: Launcher; accountName: string | null; instanceName: string | null }) {
  const { phase, progress, message, play } = launcher;
  const busy = phase === "preparing" || phase === "running";
  const pct = progress && progress.total > 0 ? (progress.done / progress.total) * 100 : 0;
  const label = phase === "preparing" ? "Preparing" : phase === "running" ? "Running" : "Play";

  return (
    <div className="page home">
      <section className="hero">
        <Scene />
        <div className="hero-body">
          <h1>Ready when you are.</h1>
          <p className="muted">Minecraft {info.minecraft} · Java {info.javaMajor}{instanceName ? ` · ${instanceName}` : ""}</p>

          <div className="play-row">
            <button className="play" disabled={busy} onClick={play}>
              <Play size={20} fill="currentColor" />
              {label}
            </button>
            <span className="muted small">
              {phase === "preparing" && progress
                ? stageText(progress)
                : phase === "preparing"
                ? "Getting things ready…"
                : phase === "running"
                ? "Game is running."
                : import.meta.env.DEV && !accountName
                ? "Developer test mode: offline, single-player only."
                : ""}
            </span>
          </div>

          {phase === "preparing" && (
            <div className="bar" role="progressbar" aria-valuenow={Math.round(pct)}>
              <div className="bar-fill" style={{ width: `${pct}%` }} />
            </div>
          )}
          {phase === "error" && <p className="error">{message}</p>}
        </div>
      </section>

      <div className="two-col">
        <section className="panel">
          <h2>Account</h2>
          <p className="muted">{accountName ? `Signed in as ${accountName}.` : "No account yet. Open Accounts to sign in with Microsoft."}</p>
        </section>
        <section className="panel">
          <h2>Recent activity</h2>
          <p className="muted">Nothing played yet. Your sessions will show up here.</p>
        </section>
      </div>
    </div>
  );
}
