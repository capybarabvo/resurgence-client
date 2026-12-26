export interface Instance {
  id: string;
  name: string;
  /** "resurgence", "fabric" or "vanilla". */
  loader: string;
  customSettings: boolean;
  active: boolean;
  mods: number;
  gameVersion: string;
  account: string | null;
  icon: string | null;
  /** Unix seconds. */
  lastPlayed: number | null;
  playSecs: number;
}

export interface Account { uuid: string; name: string }
export interface AccountList { accounts: Account[]; active: string | null }

/** `instance` is "" while a modpack is being turned into a new instance. */
export interface Progress { instance: string; stage: string; done: number; total: number }

export type Phase = "preparing" | "running";
export interface Game { phase: Phase; progress: Progress | null }

export interface Hit {
  source: string;
  id: string;
  name: string;
  summary: string;
  author: string;
  iconUrl?: string | null;
  downloads: number;
  url?: string | null;
}

export interface Installed {
  file: string;
  enabled: boolean;
  name: string;
  source?: string | null;
  projectId?: string | null;
  icon?: string | null;
}
