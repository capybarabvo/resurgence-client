import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

const cache = new Map<string, Promise<string[]>>();
function versions(command: string) {
  let p = cache.get(command);
  if (!p) {
    p = invoke<string[]>(command);
    // A failed or still empty list is asked for again next time.
    p.then((v) => { if (!v.length) cache.delete(command); }, () => cache.delete(command));
    cache.set(command, p);
  }
  return p;
}

/** Minecraft releases, or only those Resurgence Client is out for. null while loading. */
export function useVersions(loader: string): string[] | null {
  const command = loader === "resurgence" ? "list_client_versions" : "list_game_versions";
  const [got, setGot] = useState<{ command: string; list: string[] } | null>(null);
  useEffect(() => {
    let alive = true;
    const set = (list: string[]) => { if (alive) setGot({ command, list }); };
    versions(command).then(set, () => set([]));
    return () => { alive = false; };
  }, [command]);
  return got?.command === command ? got.list : null;
}

/** Offline it still offers the version already chosen. */
export default function VersionSelect({ value, onChange, loader }: { value: string; onChange: (v: string) => void; loader: string }) {
  const list = useVersions(loader) ?? [];
  const all = list.includes(value) ? list : [value, ...list];
  return (
    <select className="select" aria-label="Minecraft version" value={value} onChange={(e) => onChange(e.target.value)}>
      {all.map((v) => <option key={v} value={v}>{v}</option>)}
    </select>
  );
}
