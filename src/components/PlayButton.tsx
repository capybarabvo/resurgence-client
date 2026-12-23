import { Play, Square, X } from "lucide-react";
import { useGames, useLibrary } from "../lib/library";

/** Play, or cancel / stop when this instance is already on its way. */
export default function PlayButton({ id, name, size = "md" }: { id: string; name: string; size?: "sm" | "md" | "lg" }) {
  const { play, stop } = useLibrary();
  const game = useGames().games[id];
  const icon = size === "lg" ? 20 : 15;
  if (game) {
    const running = game.phase === "running";
    return (
      <button className={`play stop ${size}`} aria-label={`${running ? "Stop" : "Cancel"} ${name}`} onClick={(e) => { e.stopPropagation(); stop(id); }}>
        {running ? <Square size={icon - 2} fill="currentColor" /> : <X size={icon} />}
        {running ? "Stop" : "Cancel"}
      </button>
    );
  }
  return (
    <button className={`play ${size}`} aria-label={`Play ${name}`} onClick={(e) => { e.stopPropagation(); play(id); }}>
      <Play size={icon} fill="currentColor" /> Play
    </button>
  );
}
