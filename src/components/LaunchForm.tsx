import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Group, Row } from "./ui";

export interface LaunchSettings {
  ramMb: number;
  javaPath: string;
  jvmArgs: string;
  width: number | null;
  height: number | null;
  fullscreen: boolean;
  gameArgs: string;
}

export const factorySettings: LaunchSettings = {
  ramMb: 4096, javaPath: "", jvmArgs: "", width: null, height: null, fullscreen: false, gameArgs: "",
};

interface JavaInfo { path: string; major: number }

/** The launch settings, shared by the launcher defaults and each instance. */
export default function LaunchForm({ value, onChange }: { value: LaunchSettings; onChange: (v: LaunchSettings) => void }) {
  const [java, setJava] = useState<JavaInfo | null | undefined>(undefined);
  useEffect(() => {
    invoke<JavaInfo | null>("detect_java").then(setJava).catch(() => setJava(null));
  }, []);

  const set = <K extends keyof LaunchSettings>(k: K, v: LaunchSettings[K]) => onChange({ ...value, [k]: v });
  const num = (v: string) => (v === "" ? null : Number(v));

  const javaHint =
    java === undefined ? "Looking for Java…"
    : java === null ? "No Java 21 on this computer. The launcher downloads one the first time you press Play, or paste the full path to java.exe."
    : `Automatic uses Java ${java.major}${java.path === "java" ? " from your system" : ` (${java.path})`}.`;

  return (
    <>
      <Group title="Java">
        <Row label="Java executable" hint={javaHint}>
          <input className="input" aria-label="Java executable" value={value.javaPath} onChange={(e) => set("javaPath", e.target.value)} placeholder="Automatic" />
        </Row>
      </Group>

      <Group title="Memory">
        <Row label="Memory for the game" hint="Vanilla runs well on 2 GB. With mods, 4–6 GB is usually plenty. Keep it under about half of your computer's memory.">
          <div className="slider-wrap">
            <input type="range" aria-label="Memory for the game" min={1024} max={16384} step={256} value={value.ramMb} onChange={(e) => set("ramMb", Number(e.target.value))} />
            <span className="slider-val">{(value.ramMb / 1024).toFixed(1)} GB</span>
          </div>
        </Row>
      </Group>

      <Group title="Window">
        <Row label="Width" hint="Set both width and height to use a custom size.">
          <input className="input short" type="number" min={320} aria-label="Width" value={value.width ?? ""} onChange={(e) => set("width", num(e.target.value))} placeholder="Auto" />
        </Row>
        <Row label="Height">
          <input className="input short" type="number" min={320} aria-label="Height" value={value.height ?? ""} onChange={(e) => set("height", num(e.target.value))} placeholder="Auto" />
        </Row>
        <Row label="Fullscreen" hint="Overrides width and height.">
          <button className={value.fullscreen ? "switch on" : "switch"} role="switch" aria-checked={value.fullscreen} aria-label="Fullscreen" onClick={() => set("fullscreen", !value.fullscreen)} />
        </Row>
      </Group>

      <Group title="Advanced">
        <Row label="JVM arguments" hint="Separate arguments with spaces. Only change these if you know what they do.">
          <input className="input" aria-label="JVM arguments" value={value.jvmArgs} onChange={(e) => set("jvmArgs", e.target.value)} placeholder="-XX:+UseG1GC" />
        </Row>
        <Row label="Launch arguments">
          <input className="input" aria-label="Launch arguments" value={value.gameArgs} onChange={(e) => set("gameArgs", e.target.value)} placeholder="--quickPlayMultiplayer example.com" />
        </Row>
      </Group>
    </>
  );
}
