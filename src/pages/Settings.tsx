import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import Appearance from "../components/Appearance";
import GameOptions from "../components/GameOptions";
import LaunchForm, { LaunchSettings, factorySettings } from "../components/LaunchForm";
import { Group, Row } from "../components/ui";
import { AppInfo, getAppInfo } from "../lib/api";
import { useLibrary } from "../lib/library";

function LauncherDefaults() {
  const { notify, run } = useLibrary();
  const [minimize, setMinimize] = useState(false);
  useEffect(() => { invoke<boolean>("get_minimize_on_play").then(setMinimize).catch(() => {}); }, []);
  const [d, setD] = useState<LaunchSettings>(factorySettings);
  const [saved, setSaved] = useState<LaunchSettings>(factorySettings);

  useEffect(() => {
    invoke<LaunchSettings>("get_defaults").then((x) => { setD(x); setSaved(x); }).catch(() => {});
  }, []);

  const dirty = JSON.stringify(d) !== JSON.stringify(saved);

  async function save(values: LaunchSettings) {
    try {
      await invoke("set_defaults", { values });
      const fresh = await invoke<LaunchSettings>("get_defaults");
      setD(fresh);
      setSaved(fresh);
      notify("ok", "Saved. New instances start with these settings.");
    } catch (e) {
      notify("error", String(e));
    }
  }

  return (
    <>
      <Group title="While you play">
        <Row label="Minimize the launcher" hint="It comes back when the last game closes.">
          <button className={minimize ? "switch on" : "switch"} role="switch" aria-checked={minimize} aria-label="Minimize the launcher while playing"
            onClick={() => { const value = !minimize; setMinimize(value); run(() => invoke("set_minimize_on_play", { value })); }} />
        </Row>
      </Group>
      <LaunchForm value={d} onChange={setD} />
      <div className="actions">
        <button className="small-btn primary" disabled={!dirty} onClick={() => save(d)}>Save</button>
        <button className="small-btn" onClick={() => { setD(factorySettings); save(factorySettings); }}>Reset to defaults</button>
      </div>
    </>
  );
}

export default function Settings() {
  const [tab, setTab] = useState<"appearance" | "launcher" | "game">("appearance");
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => { getAppInfo().then(setInfo); }, []);
  return (
    <div className="page">
      <header>
        <h1>Settings</h1>
        <p className="muted">
          Appearance, and the defaults every new instance starts from. Each instance can be changed on its own later.
        </p>
      </header>
      <div className="seg" role="tablist" aria-label="Settings">
        <button className={tab === "appearance" ? "on" : ""} onClick={() => setTab("appearance")}>Appearance</button>
        <button className={tab === "launcher" ? "on" : ""} onClick={() => setTab("launcher")}>Launcher</button>
        <button className={tab === "game" ? "on" : ""} onClick={() => setTab("game")}>In-game</button>
      </div>
      {tab === "appearance" ? <Appearance /> : tab === "launcher" ? <LauncherDefaults /> : <GameOptions />}
      {info && <p className="muted small">{info.name} {info.version}</p>}
    </div>
  );
}
