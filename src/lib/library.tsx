import { createContext, ReactNode, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Account, AccountList, Game, Instance, Progress } from "./types";

type Toast = { id: number; kind: "ok" | "error"; text: string };

interface Library {
  loaded: boolean;
  instances: Instance[];
  active: Instance | null;
  accounts: Account[];
  account: Account | null;
  refresh: () => Promise<void>;
  refreshAccounts: () => Promise<void>;
  select: (id: string) => Promise<void>;
  switchAccount: (uuid: string) => Promise<void>;
  play: (id: string) => Promise<void>;
  stop: (id: string) => Promise<void>;
  notify: (kind: Toast["kind"], text: string) => void;
  /** Runs an action and reports the result as a toast. Resolves to undefined when it failed. */
  run: <T>(fn: () => Promise<T>, ok?: (r: T) => string) => Promise<T | undefined>;
}

const LibraryContext = createContext<Library | null>(null);
// Progress ticks often: kept apart so a download does not re-render every page.
const GamesContext = createContext<{ games: Record<string, Game>; pack: Progress | null }>({ games: {}, pack: null });
const ToastContext = createContext<{ toasts: Toast[]; dismiss: (id: number) => void }>({ toasts: [], dismiss: () => {} });

export function LibraryProvider({ children }: { children: ReactNode }) {
  const [loaded, setLoaded] = useState(false);
  const [instances, setInstances] = useState<Instance[]>([]);
  const [accounts, setAccounts] = useState<AccountList>({ accounts: [], active: null });
  const [games, setGames] = useState<Record<string, Game>>({});
  const [pack, setPack] = useState<Progress | null>(null);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const nextToast = useRef(1);

  const dismiss = useCallback((id: number) => setToasts((t) => t.filter((x) => x.id !== id)), []);
  const notify = useCallback((kind: Toast["kind"], text: string) => {
    const id = nextToast.current++;
    setToasts((t) => [...t.slice(-2), { id, kind, text }]);
    setTimeout(() => dismiss(id), kind === "error" ? 9000 : 4000);
  }, [dismiss]);

  const refresh = useCallback(async () => {
    try { setInstances(await invoke<Instance[]>("list_instances")); } catch { /* browser preview */ }
    setLoaded(true);
  }, []);
  const refreshAccounts = useCallback(async () => {
    try { setAccounts(await invoke<AccountList>("list_accounts")); } catch { /* browser preview */ }
  }, []);

  const run = useCallback(async <T,>(fn: () => Promise<T>, ok?: (r: T) => string) => {
    try {
      const r = await fn();
      if (ok) notify("ok", ok(r));
      return r;
    } catch (e) {
      notify("error", String(e));
      return undefined;
    }
  }, [notify]);

  const drop = useCallback((id: string) => setGames(({ [id]: _gone, ...rest }) => rest), []);

  useEffect(() => {
    refresh();
    refreshAccounts();
    invoke<Record<string, boolean>>("running_games")
      .then((g) => setGames(Object.fromEntries(Object.entries(g).map(([id, on]) => [id, { phase: on ? "running" : "preparing", progress: null }]))))
      .catch(() => {});
    const noop = () => {};
    const a = listen<Progress>("launch-progress", ({ payload }) => {
      if (!payload.instance) setPack(payload);
      else setGames((g) => (g[payload.instance]?.phase === "preparing" ? { ...g, [payload.instance]: { phase: "preparing", progress: payload } } : g));
    }).catch(() => noop);
    const b = listen<{ instance: string; code: number | null; stopped: boolean }>("game-exited", ({ payload }) => {
      drop(payload.instance);
      if (payload.code && !payload.stopped) {
        notify("error", `The game closed unexpectedly (code ${payload.code}). Open the instance and check Logs.`);
      }
      refresh();
    }).catch(() => noop);
    return () => { a.then((f) => f()); b.then((f) => f()); };
  }, [refresh, refreshAccounts, drop, notify]);

  const select = useCallback(async (id: string) => {
    await run(() => invoke("set_active_instance", { id }));
    await refresh();
  }, [run, refresh]);

  const switchAccount = useCallback(async (uuid: string) => {
    await run(() => invoke("set_active_account", { uuid }));
    await refreshAccounts();
  }, [run, refreshAccounts]);

  const play = useCallback(async (id: string) => {
    setGames((g) => ({ ...g, [id]: { phase: "preparing", progress: null } }));
    await select(id);
    try {
      await invoke("launch_game", { id });
      setGames((g) => (g[id] ? { ...g, [id]: { phase: "running", progress: null } } : g));
      refresh();
    } catch (e) {
      drop(id);
      if (!String(e).includes("cancelled")) notify("error", String(e));
    }
  }, [select, refresh, drop, notify]);

  const stop = useCallback(async (id: string) => { await run(() => invoke("stop_game", { id })); }, [run]);

  // A modpack install reports its progress until its command returns.
  const runPack = useCallback(async <T,>(fn: () => Promise<T>, ok?: (r: T) => string) => {
    try { return await run(fn, ok); } finally { setPack(null); }
  }, [run]);

  const library = useMemo<Library>(() => ({
    loaded, instances, accounts: accounts.accounts,
    active: instances.find((i) => i.active) ?? null,
    account: accounts.accounts.find((a) => a.uuid === accounts.active) ?? null,
    refresh, refreshAccounts, select, switchAccount, play, stop, notify, run: runPack,
  }), [loaded, instances, accounts, refresh, refreshAccounts, select, switchAccount, play, stop, notify, runPack]);
  const live = useMemo(() => ({ games, pack }), [games, pack]);
  const messages = useMemo(() => ({ toasts, dismiss }), [toasts, dismiss]);

  return (
    <LibraryContext.Provider value={library}>
      <GamesContext.Provider value={live}>
        <ToastContext.Provider value={messages}>{children}</ToastContext.Provider>
      </GamesContext.Provider>
    </LibraryContext.Provider>
  );
}

export function useLibrary() {
  const l = useContext(LibraryContext);
  if (!l) throw new Error("useLibrary outside LibraryProvider");
  return l;
}
export const useGames = () => useContext(GamesContext);
export const useToasts = () => useContext(ToastContext);
