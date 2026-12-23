import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { CATEGORIES, Def } from "../lib/gameOptions";
import { codeToKey, keyLabel, mouseToKey } from "../lib/keys";
import { useLibrary } from "../lib/library";

type Opts = Record<string, string>;

export default function GameOptions() {
  const [opts, setOpts] = useState<Opts>({});
  const [saved, setSaved] = useState<Opts>({});
  const [cat, setCat] = useState(CATEGORIES[0].id);
  const [capturing, setCapturing] = useState<string | null>(null);
  const { notify } = useLibrary();

  useEffect(() => {
    invoke<Opts>("get_game_options").then((x) => { setOpts(x); setSaved(x); }).catch(() => {});
  }, []);

  const set = (key: string, value: string) => setOpts((p) => ({ ...p, [key]: value }));
  const dirty = JSON.stringify(opts) !== JSON.stringify(saved);
  const customized = Object.keys(opts).length;

  // Rebinding a key: the next key press or mouse button becomes the binding.
  useEffect(() => {
    if (!capturing) return;
    const down = (e: KeyboardEvent) => {
      e.preventDefault();
      if (e.code === "Escape") { setCapturing(null); return; }
      const k = e.code === "Backspace" || e.code === "Delete" ? "key.keyboard.unknown" : codeToKey(e.code);
      if (k) { set(capturing, k); setCapturing(null); }
    };
    const mouse = (e: MouseEvent) => { e.preventDefault(); set(capturing, mouseToKey(e.button)); setCapturing(null); };
    const menu = (e: Event) => e.preventDefault();
    window.addEventListener("keydown", down, true);
    window.addEventListener("mousedown", mouse, true);
    window.addEventListener("contextmenu", menu, true);
    return () => {
      window.removeEventListener("keydown", down, true);
      window.removeEventListener("mousedown", mouse, true);
      window.removeEventListener("contextmenu", menu, true);
    };
  }, [capturing]);

  async function save(values: Opts = opts) {
    try {
      await invoke("set_game_options", { values });
      setOpts(values);
      setSaved(values);
      notify("ok", "Saved. New instances will start with these options.");
      return true;
    } catch (e) {
      notify("error", String(e));
      return false;
    }
  }

  async function applyExisting() {
    if (dirty && !(await save())) return;
    try {
      const n = await invoke<number>("apply_game_options");
      notify("ok", n === 0 ? "No existing instance has an options file yet; they will pick these up on first launch." : `Updated ${n} existing instance${n > 1 ? "s" : ""}. Close the game first, or it will overwrite them when it closes.`);
    } catch (e) {
      notify("error", String(e));
    }
  }

  function row(d: Def) {
    const v = opts[d.key] ?? d.def;
    let control;
    if (d.kind === "toggle") {
      const on = v === d.on;
      control = <button className={on ? "switch on" : "switch"} role="switch" aria-checked={on} aria-label={d.label} onClick={() => set(d.key, on ? d.off : d.on)} />;
    } else if (d.kind === "slider") {
      const n = d.from ? d.from(v) : Number(v);
      control = (
        <div className="slider-wrap">
          <input type="range" min={d.min} max={d.max} step={d.step} value={Number.isFinite(n) ? n : d.min} aria-label={d.label}
            onChange={(e) => {
              const x = Number(e.target.value);
              set(d.key, d.to ? d.to(x) : d.int ? String(Math.round(x)) : String(Math.round(x * 1000) / 1000));
            }} />
          <span className="small muted slider-val">{d.show(Number.isFinite(n) ? n : d.min)}</span>
        </div>
      );
    } else if (d.kind === "select") {
      control = (
        <select className="select" value={v} aria-label={d.label} onChange={(e) => set(d.key, e.target.value)}>
          {d.options.map(([val, label]) => <option key={val} value={val}>{label}</option>)}
        </select>
      );
    } else {
      control = (
        <button className="small-btn keybtn" onClick={() => setCapturing(capturing === d.key ? null : d.key)}>
          {capturing === d.key ? "Press a key…" : keyLabel(v)}
        </button>
      );
    }
    return (
      <div key={d.key} className="opt-row">
        <div className="grow">
          <span>{d.label}</span>
          {d.key in opts && <span className="dot" title="Customized" />}
        </div>
        {control}
      </div>
    );
  }

  const current = CATEGORIES.find((c) => c.id === cat) ?? CATEGORIES[0];
  const toggles = current.items.filter((d) => d.kind !== "key");
  const keys = current.items.filter((d) => d.kind === "key");

  return (
    <>
      <p className="muted small">
        The game's own options. They are written when an instance is first created and never overwrite what you change in game later.
        {customized > 0 && ` ${customized} customized.`}
      </p>

      <div className="seg" role="tablist" style={{ justifySelf: "start", flexWrap: "wrap" }}>
        {CATEGORIES.map((c) => (
          <button key={c.id} className={cat === c.id ? "on" : ""} onClick={() => { setCat(c.id); setCapturing(null); }}>{c.label}</button>
        ))}
      </div>

      <section className="panel glass">
        {toggles.map(row)}
        {keys.length > 0 && <h2>Key bindings</h2>}
        {keys.map(row)}
        {keys.length > 0 && <p className="muted small">Click a key, then press the new one. Backspace unbinds, Escape cancels.</p>}
      </section>

      <div className="actions">
        <button className="small-btn primary" disabled={!dirty} onClick={() => save()}>Save</button>
        <button className="small-btn" onClick={applyExisting}>Apply to existing instances</button>
        <button className="small-btn" disabled={customized === 0} onClick={() => save({})}>Reset all</button>
      </div>
    </>
  );
}
