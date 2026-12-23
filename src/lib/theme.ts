import { useSyncExternalStore } from "react";
import { flushSync } from "react-dom";

export type ThemeChoice = "light" | "dark" | "system";
export type Mode = "light" | "dark";
/** "glass" is the liquid glass look; "blocks" is square and bevelled, like the game's menus. */
export type Style = "glass" | "blocks";
export type Accent = "ember" | "blue" | "green" | "violet";
/** The user's own colours, as #rrggbb. A missing one keeps the theme's. */
export type Colors = { accent?: string; background?: string; text?: string };
/** Everything that can be saved as a preset or shared as a file. */
export type Theme = { choice: ThemeChoice; style: Style; accent: Accent; colors: Record<Mode, Colors> };
export type Preset = { name: string; theme: Theme };
/** What belongs to this computer and this person: never part of a shared theme. */
type Comfort = { glass: boolean; highContrast: boolean; reduceMotion: boolean };
type State = Theme & Comfort & { presets: Preset[] };

export const THEMES: readonly ThemeChoice[] = ["light", "dark", "system"];
export const STYLES: readonly Style[] = ["glass", "blocks"];
export const ACCENTS: readonly Accent[] = ["ember", "blue", "green", "violet"];
export const COLOR_KEYS = ["accent", "background", "text"] as const;
export const MAX_PRESETS = 24;
export const MAX_NAME = 32;
export const MAX_FILE = 64 * 1024;

const KEY = "resurgence.look";
const HEX = /^#[0-9a-f]{6}$/i;
const media = (q: string) => window.matchMedia(q);
const systemDark = media("(prefers-color-scheme: dark)");
const systemMotion = media("(prefers-reduced-motion: reduce)");

export const DEFAULT_THEME: Theme = { choice: "dark", style: "glass", accent: "ember", colors: { light: {}, dark: {} } };

export const BUILT_IN: readonly Preset[] = [
  { name: "Dusk", theme: DEFAULT_THEME },
  { name: "Overworld", theme: { choice: "light", style: "blocks", accent: "green", colors: { light: {}, dark: {} } } },
  { name: "Cave", theme: { choice: "dark", style: "blocks", accent: "ember", colors: { light: {}, dark: {} } } },
  { name: "Midnight", theme: { choice: "dark", style: "glass", accent: "violet", colors: { light: {}, dark: { background: "#0a0b10", text: "#eceef5" } } } },
];

// ---- reading what is stored or imported: nothing in it is trusted ----------------

type Dict = Record<string, unknown>;
const dict = (v: unknown): Dict => (v && typeof v === "object" && !Array.isArray(v) ? (v as Dict) : {});
const oneOf = <T extends string>(v: unknown, allowed: readonly T[], fallback: T): T =>
  allowed.includes(v as T) ? (v as T) : fallback;
const flag = (v: unknown, fallback: boolean) => (typeof v === "boolean" ? v : fallback);

export const isHex = (v: unknown): v is string => typeof v === "string" && HEX.test(v);

function parseColors(v: unknown): Colors {
  const out: Colors = {};
  for (const k of COLOR_KEYS) {
    const c = dict(v)[k];
    if (isHex(c)) out[k] = c.toLowerCase();
  }
  return out;
}

function parseTheme(v: unknown): Theme {
  const o = dict(v);
  const colors = dict(o.colors);
  return {
    choice: oneOf(o.choice, THEMES, DEFAULT_THEME.choice),
    style: oneOf(o.style, STYLES, DEFAULT_THEME.style),
    accent: oneOf(o.accent, ACCENTS, DEFAULT_THEME.accent),
    colors: { light: parseColors(colors.light), dark: parseColors(colors.dark) },
  };
}

const cleanName = (v: unknown) => (typeof v === "string" ? v.replace(/\s+/g, " ").trim().slice(0, MAX_NAME) : "");

function parsePresets(v: unknown): Preset[] {
  if (!Array.isArray(v)) return [];
  const out = new Map<string, Preset>();
  for (const p of v) {
    const name = cleanName(dict(p).name);
    if (name) out.set(name, { name, theme: parseTheme(dict(p).theme) });
  }
  return [...out.values()].slice(0, MAX_PRESETS);
}

function load(): State {
  let stored: Dict = {};
  try {
    const raw = localStorage.getItem(KEY);
    stored = raw ? dict(JSON.parse(raw)) : {
      // Before this file held everything, each setting had its own key.
      choice: localStorage.getItem("resurgence.theme"),
      accent: localStorage.getItem("resurgence.accent"),
      glass: { full: true, light: false }[localStorage.getItem("resurgence.effects") ?? ""],
    };
  } catch { /* storage unavailable or damaged: start from the defaults */ }
  return {
    ...parseTheme(stored),
    glass: flag(stored.glass, !media("(prefers-reduced-transparency: reduce)").matches),
    highContrast: flag(stored.highContrast, media("(prefers-contrast: more)").matches),
    reduceMotion: flag(stored.reduceMotion, false),
    presets: parsePresets(stored.presets),
  };
}

// ---- colour maths ----------------------------------------------------------------

function luminance(hex: string) {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG contrast ratio, from 1 (identical) to 21 (black on white). */
export function contrast(a: string, b: string) {
  const [x, y] = [luminance(a), luminance(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

// ---- state -----------------------------------------------------------------------

let state = load();
const subscribers = new Set<() => void>();

const modeOf = (choice: ThemeChoice): Mode =>
  choice === "system" ? (systemDark.matches ? "dark" : "light") : choice;
const calm = () => state.reduceMotion || systemMotion.matches;
/** Blur and refraction only make sense on the glass style, and never under high contrast. */
const hasGlass = () => state.glass && state.style === "glass" && !state.highContrast;

function setOrClear(name: string, css: string, value: string | undefined) {
  const root = document.documentElement;
  root.toggleAttribute(name, value !== undefined);
  if (value === undefined) root.style.removeProperty(css);
  else root.style.setProperty(css, value);
}

function apply() {
  const root = document.documentElement;
  const mode = modeOf(state.choice);
  const own = state.colors[mode];
  root.dataset.theme = mode;
  root.dataset.style = state.style;
  root.dataset.accent = state.accent;
  root.dataset.effects = hasGlass() ? "full" : "light";
  root.dataset.contrast = state.highContrast ? "high" : "normal";
  root.dataset.motion = calm() ? "reduced" : "full";
  setOrClear("data-user-accent", "--user-accent", own.accent);
  setOrClear("data-user-bg", "--user-bg", state.highContrast ? undefined : own.background);
  setOrClear("data-user-text", "--user-text", state.highContrast ? undefined : own.text);
  if (own.accent) root.style.setProperty("--on-accent", contrast(own.accent, "#000000") >= contrast(own.accent, "#ffffff") ? "#000000" : "#ffffff");
  else root.style.removeProperty("--on-accent");
}

function save() {
  try { localStorage.setItem(KEY, JSON.stringify(state)); } catch { /* storage unavailable */ }
}

function render() {
  apply();
  state = { ...state }; // new snapshot, so what is read from the page is read again
  subscribers.forEach((f) => f());
}

/** Changes the look. `fade` cross-fades the window once; colour pickers skip it to stay live. */
function update(patch: Partial<State>, fade = true) {
  const wasCalm = calm();
  state = { ...state, ...patch };
  save();
  if (!fade || wasCalm || calm() || !document.startViewTransition) return render();
  const t = document.startViewTransition(() => flushSync(render));
  t.ready.catch(() => { /* skipped by a newer change or a hidden window */ });
}

/** Call once before the first render, so there is no flash of the wrong theme. */
export function initTheme() {
  apply();
  systemDark.addEventListener("change", () => { if (state.choice === "system") update({}); });
  systemMotion.addEventListener("change", render);
}

const setTheme = (patch: Partial<Theme & Comfort>) => update(patch);

/** Sets one of the user's colours for the mode on screen; undefined goes back to the theme's. */
function setColor(key: keyof Colors, value: string | undefined) {
  const mode = modeOf(state.choice);
  const next = { ...state.colors[mode] };
  if (value === undefined) delete next[key];
  else if (isHex(value)) next[key] = value.toLowerCase();
  else return;
  update({ colors: { ...state.colors, [mode]: next } }, false);
}

const setAccent = (accent: Accent) => {
  const mode = modeOf(state.choice);
  const { accent: _own, ...rest } = state.colors[mode];
  update({ accent, colors: { ...state.colors, [mode]: rest } });
};

const themeOf = ({ choice, style, accent, colors }: Theme): Theme => ({ choice, style, accent, colors });

/** Saves the current theme under a name, replacing a preset that already has it. */
function savePreset(raw: string): string {
  const name = cleanName(raw);
  if (!name) throw new Error("Give the preset a name.");
  if (BUILT_IN.some((p) => p.name.toLowerCase() === name.toLowerCase())) throw new Error(`"${name}" is a built-in preset. Pick another name.`);
  const others = state.presets.filter((p) => p.name !== name);
  if (others.length >= MAX_PRESETS) throw new Error(`You can keep up to ${MAX_PRESETS} presets. Delete one first.`);
  update({ presets: [...others, { name, theme: themeOf(state) }] }, false);
  return name;
}

const deletePreset = (name: string) => update({ presets: state.presets.filter((p) => p.name !== name) }, false);
const applyTheme = (theme: Theme) => update(themeOf(theme));

export function exportTheme(): string {
  return JSON.stringify({ app: "resurgence-client", kind: "theme", version: 1, theme: themeOf(state), presets: state.presets }, null, 2);
}

/** Applies a theme file and adds its presets. Returns how many presets came with it. */
export function importTheme(text: string): number {
  let file: Dict;
  try { file = dict(JSON.parse(text)); } catch { throw new Error("That file is not valid JSON."); }
  if (file.app !== "resurgence-client" || file.kind !== "theme") throw new Error("That file is not a Resurgence theme.");
  if (file.version !== 1) throw new Error("That theme was made by a newer version of Resurgence.");
  const builtIn = new Set(BUILT_IN.map((p) => p.name.toLowerCase()));
  const incoming = parsePresets(file.presets).filter((p) => !builtIn.has(p.name.toLowerCase()));
  // A preset of yours is never overwritten by someone else's with the same name.
  const taken = new Set(state.presets.map((p) => p.name));
  const added = incoming.filter((p) => !taken.has(p.name)).slice(0, MAX_PRESETS - state.presets.length);
  update({ ...parseTheme(file.theme), presets: [...state.presets, ...added] });
  return added.length;
}

function subscribe(f: () => void) {
  subscribers.add(f);
  return () => { subscribers.delete(f); };
}

const actions = { setTheme, setColor, setAccent, savePreset, deletePreset, applyTheme };

export function useTheme() {
  const s = useSyncExternalStore(subscribe, () => state);
  return { ...s, ...actions, resolved: modeOf(s.choice), lens: hasGlass(), systemCalm: systemMotion.matches };
}

/** The colours on screen now: the user's, or the ones the theme's stylesheet defines. */
export function shownColors(): Required<Colors> {
  const css = getComputedStyle(document.documentElement);
  const pick = (own: string, base: string) => {
    const v = css.getPropertyValue(own).trim() || css.getPropertyValue(base).trim();
    return isHex(v) ? v : "#000000";
  };
  return { accent: pick("--user-accent", "--accent-1"), background: pick("--user-bg", "--glass-solid"), text: pick("--user-text", "--text") };
}
