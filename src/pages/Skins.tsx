import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { FileUp, Trash2, Upload } from "lucide-react";
import SkinPreview from "../components/SkinPreview";
import { useLibrary } from "../lib/library";
import { useFileDrop, withExt } from "../lib/useFileDrop";

interface Skin { id: string; name: string; variant: "classic" | "slim"; dataUrl: string }
interface SkinList { skins: Skin[]; selected: string | null }

function toBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(String(r.result).split(",")[1] ?? "");
    r.onerror = () => reject(new Error("Could not read the file"));
    r.readAsDataURL(file);
  });
}

export default function Skins() {
  const [list, setList] = useState<SkinList>({ skins: [], selected: null });
  const { account, run: report } = useLibrary();
  const signedIn = account !== null;
  const [username, setUsername] = useState("");
  const [busy, setBusy] = useState(false);

  const refresh = useCallback(async () => {
    try { setList(await invoke<SkinList>("list_skins")); } catch { /* browser preview */ }
  }, []);

  const run = useCallback(async (fn: () => Promise<unknown>, ok?: string) => {
    setBusy(true);
    await report(fn, ok ? () => ok : undefined);
    setBusy(false);
    refresh();
  }, [refresh, report]);

  useEffect(() => { refresh(); }, [refresh]);

  const dragging = useFileDrop((paths) => {
    const pngs = withExt(paths, ".png");
    run(async () => {
      if (!pngs.length) throw "Only .png skin files can be dropped here.";
      for (const path of pngs) await invoke("add_skin_path", { path });
    }, "Skin added.");
  });

  async function onFiles(files: FileList | null) {
    if (!files) return;
    const picked = Array.from(files);
    run(async () => {
      for (const f of picked) {
        await invoke("add_skin_data", { name: f.name.replace(/\.png$/i, ""), data: await toBase64(f) });
      }
    }, "Skin added.");
  }

  const selected = list.skins.find((s) => s.id === list.selected) ?? null;

  return (
    <div className="page">
      <header>
        <h1>Skins</h1>
        <p className="muted">Collect skins, preview them, and apply one to your account.</p>
      </header>

      <div className="row-between">
        <label className="small-btn">
          <Upload size={14} /> Add .png
          <input type="file" accept="image/png" multiple hidden onChange={(e) => { onFiles(e.target.files); e.target.value = ""; }} />
        </label>
        <form className="searchbox" onSubmit={(e) => { e.preventDefault(); if (username.trim()) run(() => invoke("add_skin_username", { name: username }), "Skin added."); setUsername(""); }}>
          <input value={username} onChange={(e) => setUsername(e.target.value)} placeholder="Copy a player's skin by name" />
          <button className="small-btn" type="submit" disabled={busy}>Add</button>
        </form>
      </div>

      {list.skins.length === 0 ? (
        <section className="panel glass empty"><p className="muted">No skins yet. Add a .png, drop one into this window, or copy a player's skin by name.</p></section>
      ) : (
        <div className="skins-layout">
          <ul className="skin-grid">
            {list.skins.map((s) => (
              <li key={s.id}>
                <button className={s.id === list.selected ? "skin-card glass sel" : "skin-card glass"} onClick={() => run(() => invoke("select_skin", { id: s.id }))}>
                  <SkinPreview src={s.dataUrl} slim={s.variant === "slim"} scale={4} />
                  <span className="small">{s.name}</span>
                </button>
              </li>
            ))}
          </ul>

          {selected && (
            <aside className="panel glass skin-side">
              <SkinPreview src={selected.dataUrl} slim={selected.variant === "slim"} scale={9} />
              <strong>{selected.name}</strong>
              <div className="seg" role="group" aria-label="Arm model">
                <button className={selected.variant === "classic" ? "on" : ""} onClick={() => run(() => invoke("set_skin_variant", { id: selected.id, variant: "classic" }))}>Classic</button>
                <button className={selected.variant === "slim" ? "on" : ""} onClick={() => run(() => invoke("set_skin_variant", { id: selected.id, variant: "slim" }))}>Slim</button>
              </div>
              <button className="small-btn" disabled={busy || !signedIn} onClick={() => run(() => invoke("apply_skin", { id: selected.id }), "Skin applied to your account.")}>
                {account ? `Apply to ${account.name}` : "Apply to account"}
              </button>
              {!signedIn && <p className="muted small">Sign in on the Accounts page to apply skins.</p>}
              <button className="icon-btn danger" aria-label="Delete skin" onClick={() => run(() => invoke("remove_skin", { id: selected.id }))}>
                <Trash2 size={16} />
              </button>
            </aside>
          )}
        </div>
      )}

      {dragging && <div className="drop-overlay"><FileUp size={32} /> Drop .png skins to add them</div>}
    </div>
  );
}
