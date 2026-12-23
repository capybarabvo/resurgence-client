import { useRef } from "react";
import { Home, Compass, Shirt, Boxes, Gauge, Settings } from "lucide-react";
import { useGames } from "../lib/library";
import { useLens } from "../lib/useLens";
import AccountSwitcher from "./AccountSwitcher";

export type PageId = "home" | "discover" | "skins" | "instances" | "performance" | "settings" | "accounts";

const GROUPS = [
  { label: "Play", items: [
    { id: "home", label: "Home", Icon: Home },
    { id: "instances", label: "Instances", Icon: Boxes },
  ] },
  { label: "Library", items: [
    { id: "discover", label: "Discover", Icon: Compass },
    { id: "skins", label: "Skins", Icon: Shirt },
  ] },
  { label: "Launcher", items: [
    { id: "performance", label: "Performance", Icon: Gauge },
    { id: "settings", label: "Settings", Icon: Settings },
  ] },
] as const;

export default function Sidebar({ page, onNavigate }: { page: PageId; onNavigate: (p: PageId) => void }) {
  const ref = useRef<HTMLElement>(null);
  useLens(ref, { rim: 30, strength: 80, blur: 7 });
  const running = Object.values(useGames().games).filter((g) => g.phase === "running").length;

  return (
    <nav className="sidebar" aria-label="Main" ref={ref}>
      <div className="brand" data-tauri-drag-region>Resurgence</div>
      {GROUPS.map((group) => (
        <div key={group.label} className="nav-group">
          <div className="nav-label">{group.label}</div>
          <ul>
            {group.items.map(({ id, label, Icon }) => (
              <li key={id}>
                <button
                  className={page === id ? "nav active" : "nav"}
                  onClick={() => onNavigate(id)}
                  aria-current={page === id ? "page" : undefined}
                >
                  <Icon size={18} strokeWidth={1.75} />
                  {label}
                  {id === "instances" && running > 0 && <span className="live" title={`${running} running`}>{running}</span>}
                </button>
              </li>
            ))}
          </ul>
        </div>
      ))}
      <AccountSwitcher current={page === "accounts"} onManage={() => onNavigate("accounts")} />
    </nav>
  );
}
