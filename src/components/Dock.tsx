import { useRef } from "react";
import { useGames, useLibrary } from "../lib/library";
import { progressPct, progressText } from "../lib/format";
import { useLens } from "../lib/useLens";
import { InstanceIcon } from "./Icons";
import PlayButton from "./PlayButton";

/** Floating launch bar: the selected instance and whatever is downloading or running. */
export default function Dock({ hidden, onOpen }: { hidden: boolean; onOpen: (id: string) => void }) {
  const { instances, active } = useLibrary();
  const { games, pack } = useGames();
  const ref = useRef<HTMLDivElement>(null);
  useLens(ref, { rim: 22, strength: 60, blur: 4 });

  const preparing = instances.find((i) => games[i.id]?.phase === "preparing");
  const shown = preparing ?? active;
  // The current page already has its own Play button and progress.
  if (!pack && (hidden || !shown)) return null;

  const game = shown ? games[shown.id] : undefined;
  const progress = pack ?? game?.progress ?? null;
  const busy = pack !== null || game?.phase === "preparing";
  const others = Object.entries(games).filter(([id, g]) => g.phase === "running" && id !== shown?.id).length;

  return (
    <div className="dock" ref={ref}>
      {pack ? (
        <div className="grow dock-text" role="status">
          <strong>Installing modpack</strong>
          <span className="muted small">{progressText(pack)}</span>
        </div>
      ) : shown && (
        <>
          <button className="dock-open grow" onClick={() => onOpen(shown.id)}>
            <InstanceIcon id={shown.id} icon={shown.icon} loader={shown.loader} size={38} />
            <span className="dock-text">
              <strong className="ellipsis">{shown.name}</strong>
              <span className="muted small ellipsis" role="status">
                {busy ? progressText(progress) : game ? "Running" : `Minecraft ${shown.gameVersion}`}
                {others > 0 && ` · ${others} more running`}
              </span>
            </span>
          </button>
          <PlayButton id={shown.id} name={shown.name} />
        </>
      )}
      {busy && <div className="dock-bar" style={{ transform: `scaleX(${progressPct(progress) / 100})` }} />}
    </div>
  );
}
