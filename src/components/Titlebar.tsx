import { getCurrentWindow } from "@tauri-apps/api/window";
import { Moon, Sun } from "lucide-react";
import { useTheme } from "../lib/theme";
import Updates from "./Updates";

type Win = ReturnType<typeof getCurrentWindow>;

// No-op in a plain browser (npm run dev), where there is no native window.
const act = (fn: (w: Win) => Promise<void>) => () => {
  try {
    void fn(getCurrentWindow());
  } catch {
    /* browser preview */
  }
};

export default function Titlebar() {
  const { resolved, setTheme } = useTheme();
  const next = resolved === "dark" ? "light" : "dark";
  return (
    <header className="titlebar" data-tauri-drag-region>
      <div className="window-controls">
        <Updates />
        <button aria-label={`Switch to ${next} mode`} title={`Switch to ${next} mode`} onClick={() => setTheme({ choice: next })}>
          {resolved === "dark" ? <Sun /> : <Moon />}
        </button>
        <button aria-label="Minimize" onClick={act((w) => w.minimize())}>
          <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 6h7" /></svg>
        </button>
        <button aria-label="Maximize" onClick={act((w) => w.toggleMaximize())}>
          <svg viewBox="0 0 12 12" aria-hidden="true">
            <rect x="2.5" y="2.5" width="7" height="7" rx="2" />
          </svg>
        </button>
        <button className="close" aria-label="Close" onClick={act((w) => w.close())}>
          <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M3 3l6 6M9 3l-6 6" /></svg>
        </button>
      </div>
    </header>
  );
}
