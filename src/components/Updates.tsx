import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Download, RefreshCw } from "lucide-react";
import Dialog from "./Dialog";
import { Row } from "./ui";

interface ClientStatus { minecraft: string; installed: string | null; latest: string | null; outdated: boolean }
interface Found { current: string; launcher: { version: string; url: string } | null; client: ClientStatus[] }

const EVERY = 3 * 60 * 60 * 1000;

function clientHint({ installed, latest, outdated }: ClientStatus): string {
  if (outdated) return `Version ${latest} is out, you have ${installed}.`;
  if (installed) return latest ? `You have ${installed}.` : `You have ${installed}. No release found online.`;
  return latest ? `Version ${latest} is downloaded the first time you play.` : "Not out for this version yet.";
}

/** Title bar button. Looks for updates at startup, every few hours, and whenever it is opened. */
export default function Updates() {
  const [found, setFound] = useState<Found | null>(null);
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState<"" | "check" | "update">("");
  const [error, setError] = useState("");

  const act = useCallback(async (kind: "check" | "update") => {
    setBusy(kind);
    setError("");
    try {
      if (kind === "update") await invoke("update_client");
      setFound(await invoke<Found>("check_updates"));
    } catch (e) {
      setError(String(e));
    }
    setBusy("");
  }, []);

  useEffect(() => {
    act("check");
    const t = setInterval(() => act("check"), EVERY);
    return () => clearInterval(t);
  }, [act]);

  const outdated = found?.client.some((c) => c.outdated) ?? false;
  const any = outdated || !!found?.launcher;
  const label = any ? "Updates available" : "Check for updates";

  return (
    <>
      <button className={any ? "has-update" : undefined} aria-label={label} title={label} onClick={() => { setOpen(true); if (!busy) act("check"); }}>
        <RefreshCw />
      </button>
      {open && (
        <Dialog title="Updates" onClose={() => setOpen(false)}>
          <div className="stack">
            {found && (
              <div className="card">
                <Row label="Launcher" hint={found.launcher ? `Version ${found.launcher.version} is out, you have ${found.current}.` : `You have ${found.current}.`}>
                  {found.launcher
                    ? <button className="small-btn primary" onClick={() => invoke("open_url", { url: found.launcher!.url }).catch((e) => setError(String(e)))}><Download size={15} /> Get it</button>
                    : <span className="badge">Up to date</span>}
                </Row>
                {found.client.map((c) => (
                  <Row key={c.minecraft} label={`Resurgence Client for ${c.minecraft}`} hint={clientHint(c)}>
                    {!c.outdated && c.installed && c.latest && <span className="badge">Up to date</span>}
                  </Row>
                ))}
                {!found.client.length && <Row label="Resurgence Client in game" hint="You have no Resurgence Client instance yet.">{null}</Row>}
              </div>
            )}
            <p className={error ? "form-error" : "muted small"} role="status">
              {error || (busy === "check" ? "Checking…" : busy === "update" ? "Downloading…" : "Checked just now. The launcher also looks by itself while it is open.")}
            </p>
            <div className="actions end">
              <button className="small-btn" disabled={busy !== ""} onClick={() => act("check")}><RefreshCw size={15} /> Check again</button>
              {outdated && <button className="small-btn primary" disabled={busy !== ""} onClick={() => act("update")}><Download size={15} /> Update client</button>}
            </div>
          </div>
        </Dialog>
      )}
    </>
  );
}
