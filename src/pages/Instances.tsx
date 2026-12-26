import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { FileUp, Package, Plus, Search } from "lucide-react";
import Dialog from "../components/Dialog";
import { InstanceIcon } from "../components/Icons";
import PlayButton from "../components/PlayButton";
import VersionSelect, { useVersions } from "../components/VersionSelect";
import { lastPlayed, loaderName, plural, progressText } from "../lib/format";
import { useGames, useLibrary } from "../lib/library";
import { useFileDrop, withExt } from "../lib/useFileDrop";
import type { Kind } from "./Discover";

type Sort = "played" | "name" | "version";

function NewInstance({ onClose, onCreated, onModpacks }: { onClose: () => void; onCreated: (id: string) => void; onModpacks: () => void }) {
  const { run, refresh, active } = useLibrary();
  const [name, setName] = useState("");
  const [loader, setLoader] = useState("fabric");
  const [version, setVersion] = useState(active?.gameVersion ?? "1.21.11");
  const [busy, setBusy] = useState(false);
  const clientVersions = useVersions("resurgence");
  const missing = loader === "resurgence" && !clientVersions?.length;

  function pick(l: string) {
    setLoader(l);
    if (l === "resurgence" && clientVersions?.length && !clientVersions.includes(version)) setVersion(clientVersions[0]);
  }

  async function create() {
    setBusy(true);
    const id = await run(() => invoke<string>("create_instance", { name: name.trim() || `${loaderName(loader)} ${version}`, loader, version }));
    setBusy(false);
    if (!id) return;
    await refresh();
    onCreated(id);
  }

  return (
    <Dialog title="New instance" onClose={onClose}>
      <form className="stack" onSubmit={(e) => { e.preventDefault(); create(); }}>
        <label className="field">Name
          <input className="input" data-first value={name} onChange={(e) => setName(e.target.value)} placeholder={`${loaderName(loader)} ${version}`} maxLength={40} />
        </label>
        <div className="field">Loader
          <div className="seg" role="group" aria-label="Loader">
            {["resurgence", "fabric", "vanilla"].map((l) => (
              <button key={l} type="button" className={loader === l ? "on" : ""} aria-pressed={loader === l} disabled={l === "resurgence" && !clientVersions} onClick={() => pick(l)}>{loaderName(l)}</button>
            ))}
          </div>
          <span className="muted small">{missing ? "Could not find a release of Resurgence Client. Check your connection and try again later."
            : loader === "resurgence" ? "Our client, built in and always up to date. You can still add Fabric mods."
            : loader === "fabric" ? "Needed for mods." : "The plain game, without mods."}</span>
        </div>
        <label className="field">Minecraft version
          <VersionSelect value={version} onChange={setVersion} loader={loader} />
        </label>
        <div className="row-between">
          <button type="button" className="small-btn" onClick={onModpacks}><Package size={15} /> Use a modpack</button>
          <button type="submit" className="small-btn primary" disabled={busy || missing}>Create instance</button>
        </div>
      </form>
    </Dialog>
  );
}

export default function Instances({ onOpen, onDiscover }: { onOpen: (id: string) => void; onDiscover: (kind: Kind, target: string | null) => void }) {
  const { instances, run, refresh } = useLibrary();
  const { games } = useGames();
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<Sort>("played");
  const [creating, setCreating] = useState(false);

  const dragging = useFileDrop(async (paths) => {
    const [path] = withExt(paths, ".zip", ".mrpack");
    const id = await run(async () => {
      if (!path) throw "Drop a .mrpack modpack or a .zip exported from Resurgence.";
      return invoke<string>("import_instance", { path });
    }, () => "Instance imported.");
    if (id) refresh();
  });

  const q = query.trim().toLowerCase();
  const shown = instances
    .filter((i) => !q || i.name.toLowerCase().includes(q) || i.gameVersion.startsWith(q))
    .sort((a, b) =>
      sort === "name" ? a.name.localeCompare(b.name)
      : sort === "version" ? b.gameVersion.localeCompare(a.gameVersion, "en", { numeric: true })
      : (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0));

  return (
    <div className="page">
      <header className="row-between">
        <div>
          <h1>Instances</h1>
          <p className="muted">Each one has its own version, mods, worlds and settings.</p>
        </div>
        <button className="small-btn primary" onClick={() => setCreating(true)}><Plus size={16} /> New instance</button>
      </header>

      <div className="row-between">
        <label className="searchbox grow">
          <Search size={16} />
          <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Search instances" aria-label="Search instances" />
        </label>
        <select className="select" aria-label="Sort by" value={sort} onChange={(e) => setSort(e.target.value as Sort)}>
          <option value="played">Last played</option>
          <option value="name">Name</option>
          <option value="version">Game version</option>
        </select>
      </div>

      <div className="inst-grid">
        {shown.map((i) => (
          <article key={i.id} className={i.active ? "inst-card glass sel" : "inst-card glass"}>
            <button className="card-open" aria-label={`Open ${i.name}`} onClick={() => onOpen(i.id)} />
            <div className="inst-top">
              <InstanceIcon id={i.id} icon={i.icon} loader={i.loader} size={54} />
              <PlayButton id={i.id} name={i.name} size="sm" />
            </div>
            <div>
              <strong className="ellipsis">{i.name}</strong>
              <p className="muted small ellipsis">{loaderName(i.loader)} {i.gameVersion}{i.loader !== "vanilla" && ` · ${plural(i.mods, "mod")}`}</p>
              <p className="muted small ellipsis">
                {games[i.id]?.phase === "preparing" ? progressText(games[i.id].progress) : games[i.id] ? "Running now" : lastPlayed(i.lastPlayed)}
              </p>
            </div>
          </article>
        ))}
      </div>
      {shown.length === 0 && <p className="muted">No instance matches “{query}”.</p>}

      <p className="muted small">Drop a .mrpack modpack or an exported .zip on this window to import it. Only import files from people you trust: mods can run code.</p>

      {creating && (
        <NewInstance
          onClose={() => setCreating(false)}
          onCreated={(id) => { setCreating(false); onOpen(id); }}
          onModpacks={() => { setCreating(false); onDiscover("modpack", null); }}
        />
      )}
      {dragging && <div className="drop-overlay"><FileUp size={32} /> Drop to import</div>}
    </div>
  );
}
