import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Copy, ExternalLink, Trash2, UserPlus } from "lucide-react";
import Dialog from "../components/Dialog";
import { Avatar } from "../components/Icons";
import { useLibrary } from "../lib/library";
import type { Account } from "../lib/types";

interface DeviceCode { userCode: string; verificationUri: string; deviceCode: string; expiresIn: number; interval: number }

export default function Accounts() {
  const { accounts, account, instances, run, notify, refreshAccounts, switchAccount } = useLibrary();
  const [code, setCode] = useState<DeviceCode | null>(null);
  const [removing, setRemoving] = useState<Account | null>(null);

  async function add() {
    try {
      const c = await invoke<DeviceCode>("begin_login");
      setCode(c);
      const a = await invoke<Account>("finish_login", { deviceCode: c.deviceCode, expiresIn: c.expiresIn, interval: c.interval });
      notify("ok", `Signed in as ${a.name}.`);
    } catch (e) {
      if (!String(e).includes("cancelled")) notify("error", String(e));
    }
    setCode(null);
    refreshAccounts();
  }

  const usedBy = (a: Account) => instances.filter((i) => i.account === a.uuid).map((i) => i.name);

  return (
    <div className="page">
      <header className="row-between">
        <div>
          <h1>Accounts</h1>
          <p className="muted">Add as many as you own and switch from the sidebar. An instance can also be tied to one account in its settings.</p>
        </div>
        <button className="small-btn primary" disabled={code !== null} onClick={add}><UserPlus size={16} /> Add account</button>
      </header>

      {accounts.length === 0 ? (
        <section className="panel glass empty"><h2>No accounts yet</h2><p className="muted">Add the Microsoft account you bought Minecraft with.</p></section>
      ) : (
        <ul className="list glass">
          {accounts.map((a) => (
            <li key={a.uuid} className="item">
              <Avatar uuid={a.uuid} name={a.name} size={42} />
              <div className="grow">
                <strong className="ellipsis">{a.name}</strong>
                <span className="muted small ellipsis">{usedBy(a).length ? `Always used by ${usedBy(a).join(", ")}` : "Microsoft account"}</span>
              </div>
              {account?.uuid === a.uuid ? <span className="badge">Selected</span>
                : <button className="small-btn" onClick={() => switchAccount(a.uuid)}>Select</button>}
              <button className="icon-btn danger" aria-label={`Remove ${a.name}`} onClick={() => setRemoving(a)}><Trash2 size={16} /></button>
            </li>
          ))}
        </ul>
      )}
      <p className="muted small">You sign in on Microsoft's own page, so the launcher never sees a password. It only keeps a renewable token in your system's credential store.</p>

      {code && (
        <Dialog title="Finish signing in" onClose={() => { invoke("cancel_login").catch(() => {}); setCode(null); }}>
          <p className="muted">Open the Microsoft page, enter this code and approve. This window continues by itself.</p>
          <div className="code-box">
            <span>{code.userCode}</span>
            <button className="icon-btn" aria-label="Copy code" onClick={() => navigator.clipboard.writeText(code.userCode).then(() => notify("ok", "Code copied."))}><Copy size={18} /></button>
          </div>
          {accounts.length > 0 && <p className="muted small">Adding a different account? If Microsoft picks the one you already use, open the page in a private window.</p>}
          <div className="actions end">
            <button className="small-btn primary" onClick={() => run(() => invoke("open_url", { url: code.verificationUri }))}><ExternalLink size={15} /> Open Microsoft</button>
          </div>
        </Dialog>
      )}
      {removing && (
        <Dialog title={`Remove ${removing.name}?`} onClose={() => setRemoving(null)}>
          <p className="muted">The launcher forgets this sign-in. The account itself and your instances are not touched.</p>
          <div className="actions end">
            <button className="small-btn" data-first onClick={() => setRemoving(null)}>Keep it</button>
            <button className="small-btn danger solid" onClick={async () => { const a = removing; setRemoving(null); await run(() => invoke("remove_account", { uuid: a.uuid }), () => `Removed ${a.name}.`); refreshAccounts(); }}>Remove account</button>
          </div>
        </Dialog>
      )}
    </div>
  );
}
