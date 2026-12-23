import { useEffect, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";

/** Files dropped anywhere on the window. Returns whether something is being dragged over it. */
export function useFileDrop(onDrop: (paths: string[]) => void) {
  const [dragging, setDragging] = useState(false);
  const handler = useRef(onDrop);
  handler.current = onDrop;

  useEffect(() => {
    let un: (() => void) | undefined;
    let dead = false;
    try {
      getCurrentWebview()
        .onDragDropEvent(({ payload: p }) => {
          if (p.type === "enter") setDragging(true);
          else if (p.type === "leave") setDragging(false);
          else if (p.type === "drop") {
            setDragging(false);
            handler.current(p.paths);
          }
        })
        .then((f) => { if (dead) f(); else un = f; })
        .catch(() => {});
    } catch { /* browser preview */ }
    return () => { dead = true; un?.(); };
  }, []);

  return dragging;
}

export const withExt = (paths: string[], ...ext: string[]) =>
  paths.filter((p) => ext.some((e) => p.toLowerCase().endsWith(e)));
