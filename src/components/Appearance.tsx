import { useEffect, useState } from "react";
import { Download, RotateCcw, Trash2, Upload } from "lucide-react";
import { useLibrary } from "../lib/library";
import {
  ACCENTS, BUILT_IN, Colors, MAX_FILE, MAX_NAME, Preset, STYLES, THEMES, contrast, exportTheme, importTheme, isHex, shownColors, useTheme,
} from "../lib/theme";
import { Group, Row } from "./ui";

const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

function Switch({ label, on, disabled, onChange }: { label: string; on: boolean; disabled?: boolean; onChange: (on: boolean) => void }) {
  return <button className={on ? "switch on" : "switch"} role="switch" aria-checked={on} aria-label={label} disabled={disabled} onClick={() => onChange(!on)} />;
}

function ColorRow({ label, hint, value, custom, disabled, onChange }: {
  label: string; hint: string; value: string; custom: boolean; disabled?: boolean; onChange: (v: string | undefined) => void;
}) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  const type = (v: string) => {
    setDraft(v);
    const hex = v.trim().startsWith("#") ? v.trim() : `#${v.trim()}`;
    if (isHex(hex)) onChange(hex);
  };
  return (
    <Row label={label} hint={hint}>
      <div className="color-row">
        {custom && (
          <button className="icon-btn" aria-label={`Reset ${label.toLowerCase()} color`} title="Use the theme's color" disabled={disabled} onClick={() => onChange(undefined)}>
            <RotateCcw size={16} />
          </button>
        )}
        <input className="input" aria-label={`${label} hex code`} value={draft} maxLength={7} spellCheck={false} disabled={disabled}
          aria-invalid={!isHex(draft.startsWith("#") ? draft : `#${draft}`)}
          onChange={(e) => type(e.target.value)} onBlur={() => setDraft(value)} />
        <input className="color-well" type="color" aria-label={`${label} color`} value={value} disabled={disabled} onChange={(e) => onChange(e.target.value)} />
      </div>
    </Row>
  );
}

function ColorEditor() {
  const { colors, resolved, highContrast, setColor } = useTheme();
  const shown = shownColors();
  const own = colors[resolved];
  const ratio = contrast(shown.text, shown.background);
  const row = (key: keyof Colors, label: string, hint: string) => (
    <ColorRow label={label} hint={hint} value={shown[key]} custom={own[key] !== undefined}
      disabled={highContrast && key !== "accent"} onChange={(v) => setColor(key, v)} />
  );
  return (
    <Group title={`Colors in ${resolved} mode`}>
      {row("accent", "Accent", "The sun, the Play button and highlights.")}
      {row("background", "Background", "The landscape and every panel are mixed from it.")}
      {row("text", "Text", "Secondary text is a softer shade of it.")}
      {highContrast
        ? <p className="note">High contrast is on, so it picks the background and text.</p>
        : ratio < 4.5 && <p className="note warn" role="status">Text is hard to read on this background: contrast is {ratio.toFixed(1)}, aim for 4.5 or more.</p>}
    </Group>
  );
}

function PresetCard({ preset, onApply, onDelete }: { preset: Preset; onApply: () => void; onDelete?: () => void }) {
  const { choice, style, accent, colors } = preset.theme;
  const own = colors[choice === "light" ? "light" : "dark"];
  const base = style === "blocks" ? (choice === "light" ? "#c6c6c6" : "#313131") : choice === "light" ? "#f3f8fc" : "#16273a";
  return (
    <div className="preset glass">
      <button className="card-open" aria-label={`Use ${preset.name}`} onClick={onApply} />
      <span className={style === "blocks" ? "preset-chip square" : "preset-chip"} data-swatch={accent} aria-hidden="true"
        style={{ background: `linear-gradient(135deg, ${own.background ?? base} 50%, ${own.accent ?? "var(--accent-1)"} 50%)` }} />
      <strong className="grow ellipsis">{preset.name}</strong>
      {onDelete && <button className="icon-btn danger" aria-label={`Delete ${preset.name}`} onClick={onDelete}><Trash2 size={16} /></button>}
    </div>
  );
}

function Presets() {
  const { notify } = useLibrary();
  const { presets, applyTheme, savePreset, deletePreset } = useTheme();
  const [name, setName] = useState("");

  function onSave() {
    try {
      notify("ok", `Saved "${savePreset(name)}".`);
      setName("");
    } catch (e) { notify("error", errorText(e)); }
  }

  function onExport() {
    const url = URL.createObjectURL(new Blob([exportTheme()], { type: "application/json" }));
    const a = document.createElement("a");
    a.href = url;
    a.download = "resurgence-theme.json";
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 10_000);
    notify("ok", "Theme saved to your Downloads folder.");
  }

  async function onImport(file: File | undefined) {
    if (!file) return;
    try {
      if (file.size > MAX_FILE) throw new Error("That file is too big to be a theme.");
      const added = importTheme(await file.text());
      notify("ok", added ? `Theme applied, ${added} preset${added === 1 ? "" : "s"} added.` : "Theme applied.");
    } catch (e) { notify("error", errorText(e)); }
  }

  return (
    <section className="group">
      <h2>Presets</h2>
      <div className="presets">
        {BUILT_IN.map((p) => <PresetCard key={p.name} preset={p} onApply={() => applyTheme(p.theme)} />)}
        {presets.map((p) => <PresetCard key={`own/${p.name}`} preset={p} onApply={() => applyTheme(p.theme)} onDelete={() => deletePreset(p.name)} />)}
      </div>
      <form className="preset-save" onSubmit={(e) => { e.preventDefault(); onSave(); }}>
        <input className="input" aria-label="Preset name" placeholder="Name this look" maxLength={MAX_NAME} value={name} onChange={(e) => setName(e.target.value)} />
        <button className="small-btn" type="submit" disabled={!name.trim()}>Save preset</button>
        <span className="grow" />
        <label className="small-btn">
          <Download size={15} /> Import
          <input type="file" accept=".json,application/json" hidden onChange={(e) => { onImport(e.target.files?.[0]); e.target.value = ""; }} />
        </label>
        <button className="small-btn" type="button" onClick={onExport}><Upload size={15} /> Export</button>
      </form>
    </section>
  );
}

export default function Appearance() {
  const { choice, style, accent, colors, resolved, glass, highContrast, reduceMotion, systemCalm, setTheme, setAccent } = useTheme();
  const ownAccent = colors[resolved].accent !== undefined;
  return (
    <>
      <Group title="Theme">
        <Row label="Mode" hint="Light, dark, or follow your system. You can also switch from the top right corner.">
          <div className="seg" role="group" aria-label="Mode">
            {THEMES.map((t) => (
              <button key={t} className={choice === t ? "on" : ""} aria-pressed={choice === t} onClick={() => setTheme({ choice: t })}>
                {t === "system" ? "System" : t === "light" ? "Light" : "Dark"}
              </button>
            ))}
          </div>
        </Row>
        <Row label="Style" hint="Glass is soft and see-through. Blocks is square and beveled, like the game's menus.">
          <div className="seg" role="group" aria-label="Style">
            {STYLES.map((s) => (
              <button key={s} className={style === s ? "on" : ""} aria-pressed={style === s} onClick={() => setTheme({ style: s })}>
                {s === "glass" ? "Glass" : "Blocks"}
              </button>
            ))}
          </div>
        </Row>
        <Row label="Accent" hint="Pick one, or choose your own color below.">
          <div className="swatches" role="group" aria-label="Accent color">
            {ACCENTS.map((a) => {
              const on = accent === a && !ownAccent;
              return <button key={a} className={on ? "swatch on" : "swatch"} data-swatch={a} aria-label={a} aria-pressed={on} onClick={() => setAccent(a)} />;
            })}
          </div>
        </Row>
      </Group>
      <Presets />
      <ColorEditor />
      <Group title="Accessibility and effects">
        <Row label="High contrast" hint="Solid panels, clear borders and stronger text.">
          <Switch label="High contrast" on={highContrast} onChange={(v) => setTheme({ highContrast: v })} />
        </Row>
        <Row label="Reduce motion" hint={systemCalm ? "On because your system asks for it." : "No fades, slides or animated changes."}>
          <Switch label="Reduce motion" on={reduceMotion || systemCalm} disabled={systemCalm} onChange={(v) => setTheme({ reduceMotion: v })} />
        </Row>
        <Row label="Liquid glass" hint={style === "blocks" || highContrast ? "Only used by the Glass style without high contrast." : "Turn off to drop blur and refraction on older graphics cards or to save battery."}>
          <Switch label="Liquid glass" on={glass} disabled={style === "blocks" || highContrast} onChange={(v) => setTheme({ glass: v })} />
        </Row>
      </Group>
    </>
  );
}
