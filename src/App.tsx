import { useCallback, useEffect, useRef, useState } from "react";
import Dock from "./components/Dock";
import Scene from "./components/Scene";
import Sidebar, { PageId } from "./components/Sidebar";
import Titlebar from "./components/Titlebar";
import Toasts from "./components/Toasts";
import { useLibrary } from "./lib/library";
import Accounts from "./pages/Accounts";
import Discover, { Kind } from "./pages/Discover";
import Home from "./pages/Home";
import InstanceView from "./pages/InstanceView";
import Instances from "./pages/Instances";
import Performance from "./pages/Performance";
import Settings from "./pages/Settings";
import Skins from "./pages/Skins";

export default function App() {
  const { loaded, instances } = useLibrary();
  const [page, setPage] = useState<PageId>("home");
  /** Instance opened from the library; null shows the library itself. */
  const [opened, setOpened] = useState<string | null>(null);
  /** What Discover should start on when another page sends you there. */
  const [browse, setBrowse] = useState<{ kind: Kind; target: string | null }>({ kind: "mod", target: null });
  const content = useRef<HTMLElement>(null);

  const navigate = useCallback((p: PageId) => {
    setOpened(null);
    if (p === "discover") setBrowse({ kind: "mod", target: null });
    setPage(p);
  }, []);
  const openInstance = useCallback((id: string) => { setPage("instances"); setOpened(id); }, []);
  const discover = useCallback((kind: Kind, target: string | null) => {
    setBrowse({ kind, target });
    setOpened(null);
    setPage("discover");
  }, []);

  useEffect(() => { content.current?.scrollTo(0, 0); }, [page, opened]);

  if (!loaded) return <Scene />;
  const instance = opened ? instances.find((i) => i.id === opened) : undefined;

  const view = {
    home: () => <Home onOpen={openInstance} onNavigate={navigate} />,
    instances: () => instance
      ? <InstanceView key={instance.id} instance={instance} onBack={() => setOpened(null)} onDiscover={discover} />
      : <Instances onOpen={openInstance} onDiscover={discover} />,
    discover: () => <Discover initialKind={browse.kind} initialTarget={browse.target} onOpen={openInstance} />,
    skins: () => <Skins />,
    accounts: () => <Accounts />,
    performance: () => <Performance />,
    settings: () => <Settings />,
  }[page]();

  return (
    <>
      <Scene />
      <div className={page === "home" ? "veil" : "veil on"} />
      <div className="shell">
        <Titlebar />
        <Sidebar page={page} onNavigate={navigate} />
        <main className="content" ref={content}>
          <div key={`${page}/${opened ?? ""}`} className="enter">{view}</div>
        </main>
        <Dock hidden={page === "home" || instance !== undefined} onOpen={openInstance} />
      </div>
      <Toasts />
    </>
  );
}
