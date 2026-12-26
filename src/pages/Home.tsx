import { Boxes, Compass } from "lucide-react";
import type { PageId } from "../components/Sidebar";
import { InstanceIcon } from "../components/Icons";
import PlayButton from "../components/PlayButton";
import { useGames, useLibrary } from "../lib/library";
import { lastPlayed, loaderName, playTime, progressPct, progressText } from "../lib/format";

export default function Home({ onOpen, onNavigate }: { onOpen: (id: string) => void; onNavigate: (p: PageId) => void }) {
  const { instances, active, account, accounts } = useLibrary();
  const game = useGames().games[active?.id ?? ""];
  const recent = instances
    .filter((i) => i.id !== active?.id)
    .sort((a, b) => (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0))
    .slice(0, 4);
  if (!active) return null;

  const own = accounts.find((a) => a.uuid === active.account);
  const player = own ?? account;
  const time = playTime(active.playSecs);

  return (
    <div className="page home">
      <section className="hero">
        <InstanceIcon id={active.id} icon={active.icon} loader={active.loader} size={76} />
        <button className="hero-title" onClick={() => onOpen(active.id)}><h1>{active.name}</h1></button>
        <p className="hero-meta">
          {loaderName(active.loader)} {active.gameVersion} · {lastPlayed(active.lastPlayed)}{time && ` · ${time} in total`}
        </p>
        <div className="play-row">
          <PlayButton id={active.id} name={active.name} size="lg" />
          <span className="hero-meta small" role="status">
            {game?.phase === "preparing" ? progressText(game.progress)
              : game ? "The game is running."
              : player ? `Playing as ${player.name}`
              : import.meta.env.DEV ? "Developer test mode: offline, single-player only."
              : ""}
          </span>
        </div>
        {game?.phase === "preparing" && (
          <div className="bar" role="progressbar" aria-label="Preparing the game" aria-valuenow={Math.round(progressPct(game.progress))}>
            <div className="bar-fill" style={{ transform: `scaleX(${progressPct(game.progress) / 100})` }} />
          </div>
        )}
        {!player && <button className="small-btn" onClick={() => onNavigate("accounts")}>Sign in with Microsoft</button>}
      </section>

      <section className="group">
        <h2>{recent.length ? "Jump back in" : "Get started"}</h2>
        <div className="recent">
          {recent.map((i) => (
            <article key={i.id} className="recent-card glass">
              <button className="card-open" aria-label={`Open ${i.name}`} onClick={() => onOpen(i.id)} />
              <InstanceIcon id={i.id} icon={i.icon} loader={i.loader} size={44} />
              <div className="grow">
                <strong className="ellipsis">{i.name}</strong>
                <span className="muted small ellipsis">{loaderName(i.loader)} {i.gameVersion}</span>
              </div>
              <PlayButton id={i.id} name={i.name} size="sm" />
            </article>
          ))}
          {recent.length === 0 && (
            <>
              <button className="recent-card glass" onClick={() => onNavigate("instances")}>
                <Boxes size={22} /><span className="grow"><strong>Create another instance</strong><span className="muted small">Its own version, mods and worlds</span></span>
              </button>
              <button className="recent-card glass" onClick={() => onNavigate("discover")}>
                <Compass size={22} /><span className="grow"><strong>Find mods and modpacks</strong><span className="muted small">From Modrinth and CurseForge</span></span>
              </button>
            </>
          )}
        </div>
      </section>
    </div>
  );
}
