import { invoke } from "@tauri-apps/api/core";

export type Version = { id: string; type: string; releaseTime: string; url: string };
export type Settings = {
  memoryMb: number;
  javaPath: string | null;
  jvmArgs: string;
  gameDir: string;
  portable: boolean;
};
export type ContentKind = "mod" | "shader" | "resourcepack";
export type ContentSource = "modrinth" | "curseforge";
export type ModHit = {
  projectId: string;
  slug: string;
  title: string;
  description: string;
  downloads: number;
  iconUrl: string | null;
  author: string;
};
export type ExportPackResult = { path: string; files: number; bytes: number };
export type ImportPackResult = {
  name: string;
  gameVersion: string;
  loader: string;
  files: number;
  versionId: string | null;
  installError: string | null;
};
export type ElyAccount = { id: string; username: string; uuid: string; skinUrl: string | null; active: boolean };
export type MsAccount = { id: string; username: string; uuid: string; skinUrl: string | null };
export type DeviceCode = {
  deviceCode: string;
  userCode: string;
  verificationUri: string;
  expiresIn: number;
  interval: number;
};
export type PollResult =
  | { status: "pending" }
  | { status: "slowdown" }
  | { status: "success"; account: MsAccount }
  | { status: "error"; message: string };
export type InstalledMod = {
  filename: string;
  name: string;
  enabled: boolean;
  size: number;
};

export const api = {
  versions: () => invoke<Version[]>("get_versions"),
  localVersions: (gameDir: string) => invoke<Version[]>("get_local_versions", { gameDir }),
  settings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  detectJava: () => invoke<string | null>("detect_java"),
  installFabric: (gameVersion: string, gameDir: string) =>
    invoke<string>("install_fabric", { gameVersion, gameDir }),
  installQuilt: (gameVersion: string, gameDir: string) =>
    invoke<string>("install_quilt", { gameVersion, gameDir }),
  installForge: (gameVersion: string, gameDir: string) =>
    invoke<string>("install_forge", { gameVersion, gameDir }),
  installNeoForge: (gameVersion: string, gameDir: string) =>
    invoke<string>("install_neoforge", { gameVersion, gameDir }),
  launch: (versionId: string, settings: Settings) => invoke<string>("launch_game", { versionId, settings }),
  diagnose: (log: string) => invoke<string[]>("diagnose_crash", { log }),
  searchContent: (source: ContentSource, query: string, gameVersion: string, loader: string, kind: ContentKind) =>
    invoke<ModHit[]>("search_content", { source, query, gameVersion, loader, kind }),
  installContent: (source: ContentSource, projectId: string, gameVersion: string, loader: string, gameDir: string, kind: ContentKind) =>
    invoke<string[]>("install_content", { source, projectId, gameVersion, loader, gameDir, kind }),
  listContent: (source: ContentSource, gameDir: string, kind: ContentKind) =>
    invoke<InstalledMod[]>("list_content", { source, gameDir, kind }),
  toggleContent: (source: ContentSource, gameDir: string, kind: ContentKind, filename: string, enabled: boolean) =>
    invoke<void>("toggle_content", { source, gameDir, kind, filename, enabled }),
  removeContent: (source: ContentSource, gameDir: string, kind: ContentKind, filename: string) =>
    invoke<void>("remove_content", { source, gameDir, kind, filename }),
  updateMods: (gameDir: string, gameVersion: string, loader: string) =>
    invoke<string[]>("update_mods", { gameDir, gameVersion, loader }),
  beginMicrosoftLogin: () => invoke<DeviceCode>("begin_microsoft_login"),
  pollMicrosoftLogin: (deviceCode: string) => invoke<PollResult>("poll_microsoft_login", { deviceCode }),
  listAccounts: () => invoke<{ active: string | null; accounts: MsAccount[] }>("list_accounts"),
  setActiveAccount: (id: string) => invoke<void>("set_active_account", { id }),
  removeAccount: (id: string) => invoke<void>("remove_account", { id }),
  loginEly: (username: string, password: string) => invoke<ElyAccount>("login_ely", { username, password }),
  listElyAccounts: () => invoke<ElyAccount[]>("list_ely_accounts"),
  setActiveEly: (id: string) => invoke<void>("set_active_ely", { id }),
  removeEly: (id: string) => invoke<void>("remove_ely", { id }),
  useOfflineAccount: (name: string) => invoke<void>("use_offline_account", { name }),
  exportModpack: (gameDir: string, output: string | null, name: string, gameVersion: string, loader: string) =>
    invoke<ExportPackResult>("export_modpack", { gameDir, output, name, gameVersion, loader }),
  importModpack: (path: string, gameDir: string) =>
    invoke<ImportPackResult>("import_modpack", { path, gameDir })
};
