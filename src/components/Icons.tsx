import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import logo from "../../src-tauri/icons/128x128.png";
import { hasHat } from "./SkinPreview";

/** Block textures drawn by the launcher (no Mojang art): base, shade, light, top layer. */
const BLOCKS = [
  ["#8a5a3b", "#6f452c", "#a06d49", "#6fa84f"], // meadow
  ["#7d8794", "#66707c", "#959fab", "#d8e4ee"], // snowy stone
  ["#c9a56b", "#b18d55", "#dcbc86", "#e8cf9f"], // sand
  ["#4f7f78", "#3d655f", "#66998f", "#c77b52"], // weathered copper
  ["#6b5a94", "#544677", "#8573b0", "#b79be0"], // geode
  ["#9c4a3c", "#7f382d", "#b56050", "#e88a4f"], // magma
  ["#4a6a8f", "#395475", "#5f82a8", "#a5cbe6"], // ice
  ["#5b6b45", "#475535", "#728459", "#a3b86a"], // moss
];
const drawn = new Map<string, string>();

function block(id: string): string {
  const hit = drawn.get(id);
  if (hit) return hit;
  let seed = 2166136261;
  for (const ch of id) seed = Math.imul(seed ^ ch.charCodeAt(0), 16777619) >>> 0;
  const next = () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 2 ** 32;
  const [base, shade, light, top] = BLOCKS[Math.floor(next() * BLOCKS.length)];
  const c = document.createElement("canvas");
  c.width = c.height = 12;
  const ctx = c.getContext("2d");
  if (!ctx) return "";
  for (let x = 0; x < 12; x++) {
    const edge = 3 + Math.floor(next() * 3);
    for (let y = 0; y < 12; y++) {
      const n = next();
      ctx.fillStyle = y < edge ? top : n < 0.22 ? shade : n > 0.82 ? light : base;
      ctx.fillRect(x, y, 1, 1);
      if (y < edge && n < 0.3) { ctx.fillStyle = "rgba(0,0,0,.1)"; ctx.fillRect(x, y, 1, 1); }
    }
  }
  const url = c.toDataURL();
  drawn.set(id, url);
  return url;
}

export function InstanceIcon({ id, icon, loader, size = 48 }: { id: string; icon?: string | null; loader: string; size?: number }) {
  const [broken, setBroken] = useState(false);
  const picture = icon && !broken ? icon : loader === "resurgence" ? logo : null;
  return (
    <img
      className={picture ? "tile" : "tile pixel"}
      src={picture ?? block(id)}
      onError={() => setBroken(true)}
      width={size} height={size} alt="" decoding="async" draggable={false}
    />
  );
}

export function ProjectIcon({ src }: { src?: string | null }) {
  const [broken, setBroken] = useState(false);
  return src && !broken
    ? <img src={src} alt="" className="icon" loading="lazy" decoding="async" onError={() => setBroken(true)} />
    : <div className="icon" />;
}

const faces = new Map<string, Promise<string>>();

/** Face and hat layer cut out of the full skin. */
function face(uuid: string): Promise<string> {
  let p = faces.get(uuid);
  if (!p) {
    p = invoke<string>("account_skin", { uuid }).then(async (src) => {
      const img = new Image();
      img.src = src;
      await img.decode();
      const c = document.createElement("canvas");
      c.width = c.height = 8;
      const ctx = c.getContext("2d")!;
      ctx.drawImage(img, 8, 8, 8, 8, 0, 0, 8, 8);
      if (hasHat(img)) ctx.drawImage(img, 40, 8, 8, 8, 0, 0, 8, 8);
      return c.toDataURL();
    });
    p.catch(() => faces.delete(uuid));
    faces.set(uuid, p);
  }
  return p;
}

/** The player's face, or their initial until it loads. */
export function Avatar({ uuid, name, size = 36 }: { uuid: string; name: string; size?: number }) {
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => {
    let alive = true;
    setSrc(null);
    face(uuid).then((s) => { if (alive) setSrc(s); }).catch(() => {});
    return () => { alive = false; };
  }, [uuid]);
  const style = { width: size, height: size, fontSize: size * 0.42 };
  return src
    ? <img className="avatar pixel" src={src} alt="" style={style} draggable={false} />
    : <span className="avatar" style={style} aria-hidden="true">{name.slice(0, 1).toUpperCase()}</span>;
}
