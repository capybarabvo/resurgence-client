import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ArrowLeft, Copy, FileUp, Folder, Plus, RefreshCw, Search, Trash2, Upload } from "lucide-react";
import Dialog from "../components/Dialog";
import { InstanceIcon, ProjectIcon } from "../components/Icons";
import LaunchForm, { LaunchSettings } from "../components/LaunchForm";
import PlayButton from "../components/PlayButton";
import { Group, Row } from "../components/ui";
import VersionSelect, { useVersions } from "../components/VersionSelect";
import { lastPlayed, loaderName, playTime, plural, progressPct, progressText } from "../lib/format";
import { useGames, useLibrary } from "../lib/library";
import type { Installed, Instance } from "../lib/types";
import { useFileDrop, withExt } from "../lib/useFileDrop";
import type { Kind } from "./Discover";

type Tab = "mods" | "packs" | "settings" | "logs";

function Content({ instance, packs, stamp, onDiscover }: { instance: Instance; packs: boolean; stamp: number; onDiscover: (kind: Kind, target: string) => void }) {
  const { run, refresh: refreshLibrary } = useLibrary();
  const [items, setItems] = useState<Installed[] | null>(null);
  const [updates, setUpdates] = useState<Record<string, string>>({});
  const [checked, setChecked] = useState(false);
  const [busy, setBusy] = useState("");
  const [query, setQuery] = useState("");
  const [url, setUrl] = useState("");
  const id = instance.id;
  const noun = packs ? "resource pack" : "mod";

  const load = useCallback(async () => {
    setItems(await invoke<Installed[]>(packs ? "list_packs" : "list_mods", { instance: id }).catch(() => []));
  }, [id, packs]);
  useEffect(() => { load(); }, [load, stamp]);

  async function act(key: string, fn: () => Promise<unknown>, ok?: string) {
    setBusy(key);
    await run(fn, ok ? () => ok : undefined);
    setBusy("");
    await load();
    refreshLibrary();
  }

  async function check() {
    setBusy("check");
    const found = await run(() => invoke<{ file: string; version: string }[]>("check_mod_updates", { instance: id }));
    setBusy("");
    if (!found) return;
    setUpdates(Object.fromEntries(found.map((u) => [u.file, u.version])));
    setChecked(true);
  }

  async function updateAll() {
    setBusy("update");
    await run(() => invoke<number>("update_mods", { instance: id }), (n) => `Updated ${plural(n, "mod")}.`);
    setBusy("");
    setUpdates({});
    await load();
  }

  if (!packs && instance.loader === "vanilla") {
    return (
      <section className="panel glass empty">
        <h2>Vanilla can't load mods</h2>
        <p className="muted">Switch this instance to Fabric to add them. Your worlds stay where they are.</p>
        <button className="small-btn primary" disabled={busy !== ""} onClick={() => act("loader", () => invoke("set_instance_target", { id, loader: "fabric", version: instance.gameVersion }), "This instance now uses Fabric.")}>Switch to Fabric</button>
      </section>
    );
  }
  if (!items) return null;

  const pending = Object.keys(updates).length;
  const q = query.trim().toLowerCase();
  const shown = q ? items.filter((m) => m.name.toLowerCase().includes(q)) : items;

  return (
    <div className="stack">
      <div className="row-between">
        <label className="searchbox grow">
          <Search size={16} />
          <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder={`Search ${plural(items.length, noun)}`} aria-label={`Search installed ${noun}s`} />
        </label>
        {!packs && items.length > 0 && (pending > 0 ? (
          <button className="small-btn primary" disabled={busy !== ""} onClick={updateAll}><RefreshCw size={15} /> {busy === "update" ? "Updating…" : `Update ${plural(pending, "mod")}`}</button>
        ) : (
          <button className="small-btn" disabled={busy !== ""} onClick={check}><RefreshCw size={15} /> {busy === "check" ? "Checking…" : checked ? "All up to date" : "Check for updates"}</button>
        ))}
        <button className={items.length ? "small-btn" : "small-btn primary"} onClick={() => onDiscover(packs ? "resourcepack" : "mod", id)}><Plus size={15} /> Add {noun}s</button>
      </div>

      {items.length === 0 ? (
        <section className="panel glass empty">
          <h2>No {noun}s yet</h2>
          <p className="muted">Add some from Discover, or drop {packs ? ".zip" : ".jar"} files on this window.</p>
        </section>
      ) : (
        <ul className="list glass">
          {shown.map((m) => (
            <li key={m.file} className="item">
              <ProjectIcon src={m.icon} />
              <div className="grow">
                <strong className={m.enabled ? "ellipsis" : "ellipsis off"}>{m.name}</strong>
                <span className="muted small ellipsis">{updates[m.file] ? `Update available: ${updates[m.file]}` : m.file.replace(/\.disabled$/, "")}</span>
              </div>
              {!packs && (
                <button className={m.enabled ? "switch on" : "switch"} role="switch" aria-checked={m.enabled} aria-label={m.name} disabled={busy !== ""}
                  onClick={() => act("toggle", () => invoke("toggle_mod", { instance: id, file: m.file, enabled: !m.enabled }))} />
              )}
              <button className="icon-btn danger" aria-label={`Remove ${m.name}`} disabled={busy !== ""}
                onClick={() => act("remove", () => invoke(packs ? "remove_pack" : "remove_mod", { instance: id, file: m.file }), `Removed ${m.name}.`)}>
                <Trash2 size={16} />
              </button>
            </li>
          ))}
          {shown.length === 0 && <li className="item muted">Nothing matches “{query}”.</li>}
        </ul>
      )}

      <form className="searchbox" onSubmit={(e) => {
        e.preventDefault();
        if (url.trim()) act("url", () => invoke(packs ? "install_pack_url" : "install_from_url", { instance: id, url }), "Added.").then(() => setUrl(""));
      }}>
        <input value={url} onChange={(e) => setUrl(e.target.value)} placeholder={`Paste a direct https link to a ${packs ? ".zip" : ".jar"} file`} aria-label="Direct link" />
        <button className="small-btn" type="submit" disabled={busy !== "" || !url.trim()}>Add</button>
      </form>
    </div>
  );
}

function InstanceSettings({ instance, onDeleted }: { instance: Instance; onDeleted: () => void }) {
  const { run, refresh, accounts } = useLibrary();
  const [draft, setDraft] = useState<LaunchSettings | null>(null);
  const [name, setName] = useState(instance.name);
  const [deleting, setDeleting] = useState(false);
  const [busy, setBusy] = useState(false);
  const id = instance.id;
  const hasClient = useVersions("resurgence")?.includes(instance.gameVersion) ?? false;

  useEffect(() => {
    invoke<{ settings: LaunchSettings | null }>("get_instance_config", { id }).then((c) => setDraft(c.settings)).catch(() => {});
  }, [id]);

  const act = async <T,>(fn: () => Promise<T>, ok?: (r: T) => string) => {
    setBusy(true);
    const r = await run(fn, ok);
    setBusy(false);
    await refresh();
    return r;
  };
  const target = (loader: string, version: string) =>
    act(() => invoke("set_instance_target", { id, loader, version }), () =>
      instance.mods > 0 && version !== instance.gameVersion
        ? "Version changed. Check for mod updates: the installed ones were made for the old version."
        : "Saved.");

  return (
    <div className="stack">
      <Group title="General">
        <Row label="Name">
          <form className="actions" onSubmit={(e) => { e.preventDefault(); act(() => invoke("rename_instance", { id, name }), () => "Renamed."); }}>
            <input className="input" value={name} onChange={(e) => setName(e.target.value)} maxLength={40} aria-label="Instance name" />
            <button className="small-btn" type="submit" disabled={busy || !name.trim() || name === instance.name}>Rename</button>
          </form>
        </Row>
        <Row label="Minecraft version" hint="Going back to an older version can damage worlds. Duplicate the instance first.">
          <VersionSelect value={instance.gameVersion} onChange={(v) => target(instance.loader, v)} loader={instance.loader} />
        </Row>
        <Row label="Loader" hint={hasClient || instance.loader === "resurgence" ? "Resurgence Client is Fabric with our client built in." : `Resurgence Client is not out for ${instance.gameVersion}.`}>
          <div className="seg" role="group" aria-label="Loader">
            {["resurgence", "fabric", "vanilla"].map((l) => (
              <button key={l} disabled={busy || (l === "resurgence" && !hasClient)} className={instance.loader === l ? "on" : ""} aria-pressed={instance.loader === l} onClick={() => target(l, instance.gameVersion)}>{loaderName(l)}</button>
            ))}
          </div>
        </Row>
        <Row label="Account" hint="Pick one to always play this instance with it, whichever account is selected in the launcher.">
          <select className="select" aria-label="Account" value={instance.account ?? ""} onChange={(e) => act(() => invoke("set_instance_account", { id, account: e.target.value || null }))}>
            <option value="">Selected account</option>
            {accounts.map((a) => <option key={a.uuid} value={a.uuid}>{a.name}</option>)}
          </select>
        </Row>
      </Group>

      <Group title="Launch settings">
        <Row label="Java, memory and window">
          <div className="seg" role="group" aria-label="Launch settings">
            <button className={draft === null ? "on" : ""} aria-pressed={draft === null} onClick={() => { setDraft(null); act(() => invoke("set_instance_settings", { id, values: null }), () => "This instance follows the launcher defaults."); }}>Launcher defaults</button>
            <button className={draft !== null ? "on" : ""} aria-pressed={draft !== null} onClick={async () => { if (!draft) setDraft(await invoke<LaunchSettings>("get_defaults").catch(() => null)); }}>Own settings</button>
          </div>
        </Row>
      </Group>
      {draft && (
        <>
          <LaunchForm value={draft} onChange={setDraft} version={instance.gameVersion} />
          <div><button className="small-btn primary" disabled={busy} onClick={() => act(() => invoke("set_instance_settings", { id, values: draft }), () => "Settings saved.")}>Save settings</button></div>
        </>
      )}

      <Group title="Manage">
        <Row label="Duplicate" hint="Copies everything, including worlds.">
          <button className="small-btn" disabled={busy} onClick={() => act(() => invoke("duplicate_instance", { id }), () => "Instance duplicated.")}><Copy size={15} /> Duplicate</button>
        </Row>
        <Row label="Export" hint="Saves a .zip to your Desktop that you can move to another computer.">
          <button className="small-btn" disabled={busy} onClick={() => act(() => invoke<string>("export_instance", { id }), (p) => `Exported to ${p}`)}><Upload size={15} /> Export</button>
        </Row>
        <Row label="Delete" hint="Removes its mods, worlds and settings for good.">
          <button className="small-btn danger" disabled={busy} onClick={() => setDeleting(true)}><Trash2 size={15} /> Delete</button>
        </Row>
      </Group>

      {deleting && (
        <Dialog title={`Delete ${instance.name}?`} onClose={() => setDeleting(false)}>
          <p className="muted">Its worlds, mods and settings are erased from this computer. This can't be undone.</p>
          <div className="actions end">
            <button className="small-btn" data-first onClick={() => setDeleting(false)}>Keep it</button>
            <button className="small-btn danger solid" disabled={busy} onClick={async () => {
              setBusy(true);
              const done = await run(async () => { await invoke("delete_instance", { id }); return true; }, () => "Instance deleted.");
              setBusy(false);
              setDeleting(false);
              if (done) { onDeleted(); refresh(); }
            }}>Delete instance</button>
          </div>
        </Dialog>
      )}
    </div>
  );
}

function Logs({ id, running }: { id: string; running: boolean }) {
  const [kind, setKind] = useState<"game" | "launcher">("game");
  const [text, setText] = useState<string | null>(null);
  const box = useRef<HTMLPreElement>(null);

  useEffect(() => {
    let alive = true;
    const load = () => {
      if (document.hidden) return;
      invoke<string>("read_instance_log", { id, kind }).then((t) => { if (alive) setText(t); }).catch(() => { if (alive) setText(""); });
    };
    load();
    // Follow the log only while there is something to follow.
    const t = running ? setInterval(load, 2000) : 0;
    return () => { alive = false; clearInterval(t); };
  }, [id, kind, running]);
  useEffect(() => { box.current?.scrollTo(0, box.current.scrollHeight); }, [text]);

  return (
    <div className="stack">
      <div className="seg" role="group" aria-label="Log">
        <button className={kind === "game" ? "on" : ""} aria-pressed={kind === "game"} onClick={() => setKind("game")}>Game log</button>
        <button className={kind === "launcher" ? "on" : ""} aria-pressed={kind === "launcher"} onClick={() => setKind("launcher")}>Launch output</button>
      </div>
      {text === "" ? (
        <section className="panel glass empty"><p className="muted">Nothing here yet. The log appears after the first launch.</p></section>
      ) : (
        <pre className="log glass" ref={box} tabIndex={0}>{text}</pre>
      )}
    </div>
  );
}

export default function InstanceView({ instance, onBack, onDiscover }: { instance: Instance; onBack: () => void; onDiscover: (kind: Kind, target: string | null) => void }) {
  const { run, refresh } = useLibrary();
  const game = useGames().games[instance.id];
  const [tab, setTab] = useState<Tab>("mods");
  const [stamp, setStamp] = useState(0);
  const time = playTime(instance.playSecs);

  // .jar files are mods, .zip files are resource packs.
  const dragging = useFileDrop(async (paths) => {
    const jars = withExt(paths, ".jar");
    const zips = withExt(paths, ".zip");
    await run(async () => {
      if (!jars.length && !zips.length) throw "Drop .jar mods or .zip resource packs.";
      if (jars.length) await invoke("install_from_paths", { instance: instance.id, paths: jars });
      if (zips.length) await invoke("install_pack_paths", { instance: instance.id, paths: zips });
      return jars.length + zips.length;
    }, (n) => `Added ${plural(n, "file")}.`);
    setStamp((s) => s + 1);
    refresh();
  });

  return (
    <div className="page">
      <button className="back" onClick={onBack}><ArrowLeft size={16} /> Instances</button>
      <header className="inst-head">
        <InstanceIcon id={instance.id} icon={instance.icon} loader={instance.loader} size={76} />
        <div className="grow">
          <h1 className="ellipsis">{instance.name}</h1>
          <p className="muted" role="status">
            {game?.phase === "preparing" ? progressText(game.progress)
              : `${loaderName(instance.loader)} ${instance.gameVersion} · ${game ? "Running now" : lastPlayed(instance.lastPlayed)}${time ? ` · ${time} in total` : ""}`}
          </p>
        </div>
        <button className="small-btn" onClick={() => run(() => invoke("open_instance_folder", { id: instance.id }))}><Folder size={15} /> Folder</button>
        <PlayButton id={instance.id} name={instance.name} />
      </header>
      {game?.phase === "preparing" && <div className="bar"><div className="bar-fill" style={{ transform: `scaleX(${progressPct(game.progress) / 100})` }} /></div>}

      <div className="seg" role="tablist" aria-label="Instance">
        {([["mods", "Mods"], ["packs", "Resource packs"], ["settings", "Settings"], ["logs", "Logs"]] as const).map(([t, label]) => (
          <button key={t} role="tab" aria-selected={tab === t} className={tab === t ? "on" : ""} onClick={() => setTab(t)}>{label}</button>
        ))}
      </div>

      {tab === "settings" ? <InstanceSettings instance={instance} onDeleted={onBack} />
        : tab === "logs" ? <Logs id={instance.id} running={game !== undefined} />
        : <Content key={tab} instance={instance} packs={tab === "packs"} stamp={stamp} onDiscover={onDiscover} />}

      {dragging && <div className="drop-overlay"><FileUp size={32} /> Drop .jar mods or .zip resource packs</div>}
    </div>
  );
}
