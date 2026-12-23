import { useEffect, useRef, useState } from "react";
import { Check, ChevronsUpDown, Settings2, UserRound } from "lucide-react";
import { useLibrary } from "../lib/library";
import { Avatar } from "./Icons";

export default function AccountSwitcher({ current, onManage }: { current: boolean; onManage: () => void }) {
  const { accounts, account, switchAccount } = useLibrary();
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => { if (!box.current?.contains(e.target as Node)) setOpen(false); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(false); };
    window.addEventListener("mousedown", away);
    window.addEventListener("keydown", esc);
    return () => { window.removeEventListener("mousedown", away); window.removeEventListener("keydown", esc); };
  }, [open]);

  if (!account) {
    return (
      <button className={current ? "nav account active" : "nav account"} onClick={onManage}>
        <UserRound size={18} strokeWidth={1.75} /> Sign in
      </button>
    );
  }
  return (
    <div className="switcher" ref={box}>
      {open && (
        <div className="menu" role="group" aria-label="Accounts">
          {accounts.map((a) => (
            <button key={a.uuid} aria-pressed={a.uuid === account.uuid} onClick={() => { setOpen(false); if (a.uuid !== account.uuid) switchAccount(a.uuid); }}>
              <Avatar uuid={a.uuid} name={a.name} size={26} />
              <span className="grow ellipsis">{a.name}</span>
              {a.uuid === account.uuid && <Check size={16} />}
            </button>
          ))}
          <hr />
          <button onClick={() => { setOpen(false); onManage(); }}><Settings2 size={18} strokeWidth={1.75} /> Manage accounts</button>
        </div>
      )}
      <button className={current || open ? "nav account active" : "nav account"} aria-expanded={open} onClick={() => setOpen(!open)}>
        <Avatar uuid={account.uuid} name={account.name} size={28} />
        <span className="grow ellipsis">{account.name}</span>
        <ChevronsUpDown size={15} />
      </button>
    </div>
  );
}
