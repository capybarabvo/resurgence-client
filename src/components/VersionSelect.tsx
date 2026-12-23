import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

let cache: Promise<string[]> | null = null;
function versions() {
  cache ??= invoke<string[]>("list_game_versions").catch((e) => { cache = null; throw e; });
  return cache;
}

/** Minecraft releases. Offline it still offers the version already chosen. */
export default function VersionSelect({ value, onChange, id }: { value: string; onChange: (v: string) => void; id?: string }) {
  const [list, setList] = useState<string[]>([]);
  useEffect(() => {
    let alive = true;
    versions().then((v) => { if (alive) setList(v); }).catch(() => {});
    return () => { alive = false; };
  }, []);
  const all = list.includes(value) ? list : [value, ...list];
  return (
    <select id={id} className="select" aria-label="Minecraft version" value={value} onChange={(e) => onChange(e.target.value)}>
      {all.map((v) => <option key={v} value={v}>{v}</option>)}
    </select>
  );
}
