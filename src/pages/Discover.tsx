import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Check, Download, Search } from "lucide-react";
import { ProjectIcon } from "../components/Icons";
import { count, loaderName } from "../lib/format";
import { useGames, useLibrary } from "../lib/library";
import type { Hit, Installed } from "../lib/types";

export type Kind = "mod" | "resourcepack" | "modpack";
const KINDS: [Kind, string][] = [["mod", "Mods"], ["resourcepack", "Resource packs"], ["modpack", "Modpacks"]];
const PAGE = 20;

interface Props { initialKind: Kind; initialTarget: string | null; onOpen: (id: string) => void }

export default function Discover({ initialKind, initialTarget, onOpen }: Props) {
  const { instances, active, run, notify, refresh } = useLibrary();
  const { pack } = useGames();
  const [kind, setKind] = useState<Kind>(initialKind);
  const [target, setTarget] = useState(initialTarget ?? active?.id ?? "");
  const [source, setSource] = useState<"modrinth" | "curseforge">("modrinth");
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<Hit[]>([]);
  const [more, setMore] = useState(false);
  const [searching, setSearching] = useState(false);
  const [installed, setInstalled] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState<string | null>(null);
  const [hasKey, setHasKey] = useState(false);
  const [key, setKey] = useState("");
  const latest = useRef(0);

  const instance = instances.find((i) => i.id === target) ?? active;
  const id = instance?.id ?? "";
  const isPack = kind === "modpack";
  const from = isPack ? "modrinth" : source;
  const blocked = (kind === "mod" && instance?.loader === "vanilla") || (from === "curseforge" && !hasKey);
  const place = isPack ? "" : `${id}/${instance?.gameVersion}/${instance?.loader}`;

  useEffect(() => { invoke<boolean>("has_curseforge_key").then(setHasKey).catch(() => {}); }, []);

  const loadInstalled = useCallback(async () => {
    if (isPack || !id) { setInstalled(new Set()); return; }
    const list = await invoke<Installed[]>(kind === "mod" ? "list_mods" : "list_packs", { instance: id }).catch(() => []);
    setInstalled(new Set(list.map((m) => `${m.source}:${m.projectId}`)));
  }, [id, kind, isPack]);
  useEffect(() => { loadInstalled(); }, [loadInstalled]);

  const search = useCallback((offset: number) =>
    isPack ? invoke<Hit[]>("search_modpacks", { query, offset })
      : invoke<Hit[]>(kind === "mod" ? "search_mods" : "search_packs", { instance: id, source: from, query, offset }),
  [isPack, kind, id, from, query]);

  // Live search: popular items when the box is empty, results as you type.
  useEffect(() => {
    const turn = ++latest.current;
    if (blocked || (!isPack && !id)) { setHits([]); setMore(false); setSearching(false); return; }
    setSearching(true);
    const t = setTimeout(async () => {
      try {
        const r = await search(0);
        if (turn !== latest.current) return;
        setHits(r);
        setMore(r.length === PAGE);
      } catch (e) {
        if (turn === latest.current) { setHits([]); setMore(false); notify("error", String(e)); }
      } finally {
        if (turn === latest.current) setSearching(false);
      }
    }, query.trim() ? 300 : 0);
    return () => clearTimeout(t);
  }, [search, blocked, isPack, id, place, query, notify]);

  async function loadMore() {
    const turn = latest.current;
    setSearching(true);
    const r = await run(() => search(hits.length));
    if (turn !== latest.current) return;
    setSearching(false);
    if (!r) return;
    setHits((h) => [...h, ...r.filter((x) => !h.some((y) => y.id === x.id))]);
    setMore(r.length === PAGE);
  }

  async function install(h: Hit) {
    setBusy(h.id);
    if (isPack) {
      const made = await run(() => invoke<string>("install_modpack", { id: h.id }), () => `${h.name} is ready to play.`);
      setBusy(null);
      if (made) { await refresh(); onOpen(made); }
      return;
    }
    await run(() => invoke<string[] | string>(kind === "mod" ? "install_mod" : "install_pack", { instance: id, source: h.source, id: h.id }),
      (r) => {
        const extra = Array.isArray(r) ? r.length - 1 : 0;
        return `Added ${h.name}${extra > 0 ? ` and ${extra} it needs` : ""} to ${instance?.name}.`;
      });
    setBusy(null);
    await loadInstalled();
    refresh();
  }

  async function saveKey() {
    await run(() => invoke("set_curseforge_key", { key }));
    setKey("");
    setHasKey(await invoke<boolean>("has_curseforge_key").catch(() => false));
  }

  return (
    <div className="page">
      <header className="row-between">
        <div>
          <h1>Discover</h1>
          <p className="muted">{isPack ? "A modpack becomes a new instance with everything set up." : "Only what works with the instance you pick is shown."}</p>
        </div>
        {!isPack && (
          <label className="into">Add to
            <select className="select" value={id} onChange={(e) => setTarget(e.target.value)}>
              {instances.map((i) => <option key={i.id} value={i.id}>{i.name} ({loaderName(i.loader)} {i.gameVersion})</option>)}
            </select>
          </label>
        )}
      </header>

      <div className="row-between">
        <div className="seg" role="tablist" aria-label="Content type">
          {KINDS.map(([k, label]) => (
            <button key={k} role="tab" aria-selected={kind === k} className={kind === k ? "on" : ""} onClick={() => { setKind(k); setHits([]); }}>{label}</button>
          ))}
        </div>
        {!isPack && (
          <div className="seg" role="group" aria-label="Source">
            <button className={source === "modrinth" ? "on" : ""} aria-pressed={source === "modrinth"} onClick={() => setSource("modrinth")}>Modrinth</button>
            <button className={source === "curseforge" ? "on" : ""} aria-pressed={source === "curseforge"} onClick={() => setSource("curseforge")}>CurseForge</button>
          </div>
        )}
      </div>

      <label className="searchbox big">
        <Search size={18} />
        <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder={`Search ${KINDS.find(([k]) => k === kind)![1].toLowerCase()}`} aria-label="Search" />
        {searching && <span className="muted small">Searching…</span>}
      </label>

      {from === "curseforge" && !hasKey && (
        <section className="panel glass">
          <h2>CurseForge needs a key</h2>
          <p className="muted small">Get a free API key at console.curseforge.com and paste it here. It stays on this computer.</p>
          <form className="searchbox" onSubmit={(e) => { e.preventDefault(); saveKey(); }}>
            <input type="password" value={key} onChange={(e) => setKey(e.target.value)} placeholder="CurseForge API key" aria-label="CurseForge API key" />
            <button className="small-btn" type="submit" disabled={!key.trim()}>Save</button>
          </form>
        </section>
      )}
      {kind === "mod" && instance?.loader === "vanilla" && (
        <section className="panel glass empty">
          <h2>{instance.name} is Vanilla</h2>
          <p className="muted">Mods need Fabric. Pick another instance above, or switch this one.</p>
          <button className="small-btn primary" onClick={async () => { await run(() => invoke("set_instance_target", { id, loader: "fabric", version: instance.gameVersion }), () => `${instance.name} now uses Fabric.`); refresh(); }}>Switch to Fabric</button>
        </section>
      )}
      {!blocked && !searching && hits.length === 0 && <p className="muted">Nothing found{query.trim() ? ` for “${query}”` : ""}.</p>}

      {hits.length > 0 && (
        <ul className="list glass">
          {hits.map((h) => {
            const has = installed.has(`${h.source}:${h.id}`);
            return (
              <li key={h.source + h.id} className="item tall">
                <ProjectIcon src={h.iconUrl} />
                <div className="grow">
                  <button className="linklike" disabled={!h.url} title="Open its page" onClick={() => run(() => invoke("open_url", { url: h.url }))}>{h.name}</button>
                  <span className="muted small"> by {h.author} · {count(h.downloads)} downloads</span>
                  <p className="muted small clamp">{h.summary}</p>
                </div>
                <button className="small-btn" disabled={busy !== null || pack !== null || has} onClick={() => install(h)}>
                  {has ? <Check size={15} /> : <Download size={15} />} {has ? "Installed" : busy === h.id ? "Installing…" : "Install"}
                </button>
              </li>
            );
          })}
        </ul>
      )}
      {more && <button className="small-btn center" disabled={searching} onClick={loadMore}>Load more</button>}
    </div>
  );
}
