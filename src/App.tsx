import { CSSProperties, useEffect, useMemo, useState } from "react";
import { api, ContentKind, ContentSource, DeviceCode, ElyAccount, InstalledMod, ModHit, MsAccount, Settings, Version } from "./api";
import { DEFAULT_SKIN } from "./defaultSkin";

const tabs = ["Играть", "Сборки", "Контент", "Аккаунт", "Настройки", "Диагностика"] as const;
type Tab = (typeof tabs)[number];

const kindLabels: Record<ContentKind, string> = {
  mod: "Моды",
  shader: "Шейдеры",
  resourcepack: "Ресурспаки"
};

const defaultLoader: Record<ContentKind, string> = {
  mod: "fabric",
  shader: "iris",
  resourcepack: "minecraft"
};

const versionTypes = ["all", "release", "snapshot", "old_beta", "old_alpha"] as const;
type VersionType = (typeof versionTypes)[number];

const versionTypeLabels: Record<VersionType, string> = {
  all: "Все",
  release: "Релизы",
  snapshot: "Снапшоты",
  old_beta: "Беты",
  old_alpha: "Альфы"
};

type UiPrefs = {
  sidebar: "left" | "right";
  snow: boolean;
  scale: number;
  nickname: string;
  accent: string;
  accentOn: boolean;
  cape: string;
  localSkin: string;
  theme: "dark" | "light";
};

const defaultPrefs: UiPrefs = { sidebar: "left", snow: true, scale: 100, nickname: "Steve", accent: "#ff4d9d", accentOn: true, cape: "", localSkin: "", theme: "dark" };

function hexToRgba(hex: string, alpha: number) {
  const h = hex.replace("#", "");
  const full = h.length === 3 ? h.split("").map(c => c + c).join("") : h;
  const n = parseInt(full, 16);
  return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${alpha})`;
}

function tint(hex: string, amount: number) {
  const h = hex.replace("#", "");
  const full = h.length === 3 ? h.split("").map(c => c + c).join("") : h;
  const n = parseInt(full, 16);
  const r = Math.round(((n >> 16) & 255) * (1 - amount) + 255 * amount);
  const g = Math.round(((n >> 8) & 255) * (1 - amount) + 255 * amount);
  const b = Math.round((n & 255) * (1 - amount) + 255 * amount);
  return `rgb(${r}, ${g}, ${b})`;
}

function loadPrefs(): UiPrefs {
  try {
    const raw = localStorage.getItem("seuuxd:prefs");
    return raw ? { ...defaultPrefs, ...JSON.parse(raw) } : defaultPrefs;
  } catch { return defaultPrefs; }
}

type Build = { id: string; name: string; version: string; loader: string; createdAt: string };
type Task = { id: string; label: string; progress: number; status: "running" | "done" | "error" };

function loadBuilds(): Build[] {
  try { return JSON.parse(localStorage.getItem("seuuxd:builds") || "[]"); }
  catch { return []; }
}

type FaceSpec = { cls: string; x: number; y: number; w: number; h: number; transform: string };

function boxFaces(w: number, h: number, d: number, uv: {
  front: [number, number, number, number];
  back: [number, number, number, number];
  right: [number, number, number, number];
  left: [number, number, number, number];
  top: [number, number, number, number];
  bottom: [number, number, number, number];
}): FaceSpec[] {
  const W = w * 10, H = h * 10, D = d * 10;
  const face = (cls: string, rect: [number, number, number, number], transform: string): FaceSpec => ({
    cls, x: rect[0], y: rect[1], w: rect[2], h: rect[3], transform
  });
  return [
    face("front", uv.front, `translateZ(${D / 2}px)`),
    face("back", uv.back, `rotateY(180deg) translateZ(${D / 2}px)`),
    face("right", uv.right, `rotateY(90deg) translateZ(${W / 2}px)`),
    face("left", uv.left, `rotateY(-90deg) translateZ(${W / 2}px)`),
    face("top", uv.top, `rotateX(90deg) translateZ(${H / 2}px)`),
    face("bottom", uv.bottom, `rotateX(-90deg) translateZ(${H / 2}px)`)
  ];
}

function Cube({ url, className, w, h, d, faces }: {
  url: string; className: string; w: number; h: number; d: number; faces: FaceSpec[];
}) {
  return (
    <div className={`cube ${className}`} style={{ width: w * 10, height: h * 10 }}>
      {faces.map(f => (
        <div key={f.cls} className={`cube-face cf-${f.cls}`} style={{
          width: f.w * 10,
          height: f.h * 10,
          backgroundImage: `url(${url})`,
          backgroundSize: "640px 640px",
          backgroundPosition: `-${f.x * 10}px -${f.y * 10}px`,
          transform: `translate(-50%, -50%) ${f.transform}`
        }} />
      ))}
    </div>
  );
}

function Skin3D({ url, nickname, cape }: { url: string; nickname: string; cape?: string }) {
  const head = boxFaces(8, 8, 8, {
    front: [8, 8, 8, 8], back: [24, 8, 8, 8], right: [0, 8, 8, 8],
    left: [16, 8, 8, 8], top: [8, 0, 8, 8], bottom: [16, 0, 8, 8]
  });
  const body = boxFaces(8, 12, 4, {
    front: [20, 20, 8, 12], back: [32, 20, 8, 12], right: [16, 20, 4, 12],
    left: [28, 20, 4, 12], top: [20, 16, 8, 4], bottom: [28, 16, 8, 4]
  });
  const rightArm = boxFaces(4, 12, 4, {
    front: [44, 20, 4, 12], back: [52, 20, 4, 12], right: [40, 20, 4, 12],
    left: [48, 20, 4, 12], top: [44, 16, 4, 4], bottom: [48, 16, 4, 4]
  });
  const leftArm = boxFaces(4, 12, 4, {
    front: [36, 52, 4, 12], back: [44, 52, 4, 12], right: [32, 52, 4, 12],
    left: [40, 52, 4, 12], top: [36, 48, 4, 4], bottom: [40, 48, 4, 4]
  });
  const rightLeg = boxFaces(4, 12, 4, {
    front: [4, 20, 4, 12], back: [12, 20, 4, 12], right: [0, 20, 4, 12],
    left: [8, 20, 4, 12], top: [4, 16, 4, 4], bottom: [8, 16, 4, 4]
  });
  const leftLeg = boxFaces(4, 12, 4, {
    front: [20, 52, 4, 12], back: [28, 52, 4, 12], right: [16, 52, 4, 12],
    left: [24, 52, 4, 12], top: [20, 48, 4, 4], bottom: [24, 48, 4, 4]
  });

  return (
    <div className="skin-wrap">
      <div className="skin-stage full">
        <div className="skin-model-3d">
          {cape && <div className="cape3d" style={{ backgroundImage: `url(${cape})` }} />}
          <Cube url={url} className="part head3d" w={8} h={8} d={8} faces={head} />
          <Cube url={url} className="part body3d" w={8} h={12} d={4} faces={body} />
          <Cube url={url} className="part arm-right" w={4} h={12} d={4} faces={rightArm} />
          <Cube url={url} className="part arm-left" w={4} h={12} d={4} faces={leftArm} />
          <Cube url={url} className="part leg-right" w={4} h={12} d={4} faces={rightLeg} />
          <Cube url={url} className="part leg-left" w={4} h={12} d={4} faces={leftLeg} />
          <div className="skin-shadow" />
        </div>
      </div>
      <p className="muted">Скин: <b>{nickname || "Steve"}</b> · Ely.by</p>
    </div>
  );
}

export default function App() {
  const [tab, setTab] = useState<Tab>("Играть");
  const [versions, setVersions] = useState<Version[]>([]);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [selected, setSelected] = useState<string>("");
  const [status, setStatus] = useState("Готов к запуску");
  const [log, setLog] = useState("");
  const [diagnosis, setDiagnosis] = useState<string[]>([]);
  const [query, setQuery] = useState("");
  const [versionType, setVersionType] = useState<VersionType>("all");
  const [kind, setKind] = useState<ContentKind>("mod");
  const [source, setSource] = useState<ContentSource>("modrinth");
  const [modQuery, setModQuery] = useState("");
  const [modResults, setModResults] = useState<ModHit[]>([]);
  const [installedMods, setInstalledMods] = useState<InstalledMod[]>([]);
  const [modLoader, setModLoader] = useState("fabric");
  const [modBusy, setModBusy] = useState(false);
  const [prefs, setPrefs] = useState<UiPrefs>(loadPrefs);
  const [builds, setBuilds] = useState<Build[]>(loadBuilds);
  const [newBuildName, setNewBuildName] = useState("");
  const [newBuildLoader, setNewBuildLoader] = useState("fabric");
  const [tasks, setTasks] = useState<Task[]>([]);
  const [logs, setLogs] = useState<string[]>([]);
  const [logsOpen, setLogsOpen] = useState(false);
  const [nickname, setNickname] = useState(prefs.nickname || "Steve");
  const [skinOk, setSkinOk] = useState(true);
  const [accounts, setAccounts] = useState<MsAccount[]>([]);
  const [activeAccountId, setActiveAccountId] = useState<string | null>(null);
  const activeAccount = accounts.find(a => a.id === activeAccountId) ?? null;
  const [device, setDevice] = useState<DeviceCode | null>(null);
  const [msBusy, setMsBusy] = useState(false);
  const [elyAccounts, setElyAccounts] = useState<ElyAccount[]>([]);
  const [elyUser, setElyUser] = useState("");
  const [elyPass, setElyPass] = useState("");
  const [elyBusy, setElyBusy] = useState(false);
  const [offlineName, setOfflineName] = useState(prefs.nickname || "Steve");
  const [packName, setPackName] = useState("My Modpack");
  const [importPath, setImportPath] = useState("");
  const [packBusy, setPackBusy] = useState(false);

  useEffect(() => {
    api.versions().then(v => {
      setVersions(v);
      const latestRelease = v.find(x => x.type === "release") ?? v[0];
      if (latestRelease) setSelected(latestRelease.id);
    }).catch(e => setStatus(String(e)));

    api.settings().then(s => {
      setSettings(s);
      api.localVersions(s.gameDir).then(local => {
        setVersions(prev => {
          const known = new Set(prev.map(v => v.id));
          return [...local.filter(v => !known.has(v.id)), ...prev];
        });
      }).catch(() => {});
    }).catch(() => {});

    api.listAccounts().then(r => { setAccounts(r.accounts); setActiveAccountId(r.active); }).catch(() => {});
    api.listElyAccounts().then(setElyAccounts).catch(() => {});
  }, []);

  useEffect(() => {
    localStorage.setItem("seuuxd:prefs", JSON.stringify(prefs));
    document.documentElement.style.setProperty("--ui-scale", String(prefs.scale / 100));
  }, [prefs]);

  useEffect(() => {
    localStorage.setItem("seuuxd:builds", JSON.stringify(builds));
  }, [builds]);

  const filtered = useMemo(
    () => versions.filter(v =>
      v.id.toLowerCase().includes(query.toLowerCase()) &&
      (versionType === "all" || v.type === versionType)
    ).slice(0, 2000),
    [versions, query, versionType]
  );

  const skinUrl = `https://skinsystem.ely.by/skins/${encodeURIComponent(nickname || "Steve")}.png`;
  const effectiveSkin = prefs.localSkin
    || activeAccount?.skinUrl
    || (nickname.trim() && skinOk ? skinUrl : DEFAULT_SKIN);

  useEffect(() => {
    const img = new Image();
    img.onload = () => setSkinOk(true);
    img.onerror = () => setSkinOk(false);
    img.src = skinUrl;
  }, [skinUrl]);

  function logLine(message: string) {
    const time = new Date().toLocaleTimeString("ru-RU", { hour: "2-digit", minute: "2-digit", second: "2-digit" });
    setLogs(prev => [...prev.slice(-249), `[${time}] ${message}`]);
  }

  async function runTask<T>(label: string, fn: () => Promise<T>): Promise<T> {
    const id = `${Date.now()}-${Math.random()}`;
    setTasks(prev => [...prev, { id, label, progress: 4, status: "running" }]);
    logLine(`Начато: ${label}`);
    const timer = setInterval(() => {
      setTasks(prev => prev.map(t => t.id === id && t.status === "running"
        ? { ...t, progress: Math.min(t.progress + 3 + Math.random() * 6, 92) } : t));
    }, 500);
    try {
      const result = await fn();
      clearInterval(timer);
      setTasks(prev => prev.map(t => t.id === id ? { ...t, progress: 100, status: "done" } : t));
      logLine(`Готово: ${label}`);
      setTimeout(() => setTasks(prev => prev.filter(t => t.id !== id)), 5000);
      return result;
    } catch (e) {
      clearInterval(timer);
      setTasks(prev => prev.map(t => t.id === id ? { ...t, status: "error" } : t));
      logLine(`Ошибка: ${label} — ${String(e)}`);
      throw e;
    }
  }

  async function launch() {
    try {
      if (!settings) return;
      setStatus("Проверяем Java, скачиваем файлы игры и запускаем...");
      const message = await runTask(`Запуск ${selected}`, () => api.launch(selected, settings));
      setStatus(message);
    } catch (e) { setStatus(String(e)); }
  }

  async function installFabric() {
    if (!settings) return;
    setStatus("Устанавливаем Fabric...");
    try {
      const id = await runTask("Установка Fabric", () => api.installFabric(selected, settings.gameDir));
      setVersions(prev => [{ id, type: "fabric", releaseTime: "", url: "" }, ...prev]);
      setSelected(id);
      setStatus(`Fabric установлен: ${id}`);
    } catch (e) { setStatus(String(e)); }
  }

  async function installQuilt() {
    if (!settings) return;
    setStatus("Устанавливаем Quilt...");
    try {
      const id = await runTask("Установка Quilt", () => api.installQuilt(selected, settings.gameDir));
      setVersions(prev => [{ id, type: "quilt", releaseTime: "", url: "" }, ...prev]);
      setSelected(id);
      setStatus(`Quilt установлен: ${id}`);
    } catch (e) { setStatus(String(e)); }
  }

  async function updateAllMods() {
    if (!settings) return;
    try {
      const updated = await runTask("Обновление модов", () => api.updateMods(settings.gameDir, selected, modLoader));
      setStatus(updated.length ? `Обновлено модов: ${updated.length}` : "Все моды актуальны");
      await refreshInstalled();
    } catch (e) { setStatus(String(e)); }
  }

  async function installForgeLoader(loader: "forge" | "neoforge") {
    if (!settings) return;
    setStatus(`Устанавливаем ${loader === "forge" ? "Forge" : "NeoForge"}...`);
    try {
      const id = loader === "forge"
        ? await runTask("Установка Forge", () => api.installForge(selected, settings.gameDir))
        : await runTask("Установка NeoForge", () => api.installNeoForge(selected, settings.gameDir));
      setVersions(prev => [{ id, type: loader, releaseTime: "", url: "" }, ...prev]);
      setSelected(id);
      setStatus(`${loader === "forge" ? "Forge" : "NeoForge"} установлен: ${id}`);
    } catch (e) { setStatus(String(e)); }
  }

  async function refreshAccounts() {
    const r = await api.listAccounts();
    setAccounts(r.accounts);
    setActiveAccountId(r.active);
  }

  async function loginMicrosoft() {
    setMsBusy(true);
    setStatus("Получаем код Microsoft...");
    try {
      const code = await api.beginMicrosoftLogin();
      setDevice(code);
      setStatus("Введите код на странице Microsoft");
      let delay = Math.max(2, code.interval) * 1000;
      for (;;) {
        await new Promise(resolve => setTimeout(resolve, delay));
        const result = await api.pollMicrosoftLogin(code.deviceCode);
        if (result.status === "pending") continue;
        if (result.status === "slowdown") { delay += 2000; continue; }
        if (result.status === "success") {
          setDevice(null);
          await refreshAccounts();
          setStatus(`Вход выполнен: ${result.account.username}`);
          logLine(`Microsoft: вход ${result.account.username}`);
          break;
        }
        setDevice(null);
        setStatus(result.message);
        break;
      }
    } catch (e) { setStatus(String(e)); }
    finally { setMsBusy(false); }
  }

  async function selectAccount(id: string) {
    await api.setActiveAccount(id);
    await refreshAccounts();
    setStatus("Активный аккаунт изменён");
  }

  async function deleteAccount(id: string) {
    await api.removeAccount(id);
    await refreshAccounts();
  }

  async function refreshEly() {
    setElyAccounts(await api.listElyAccounts());
  }

  async function loginEly() {
    if (!elyUser || !elyPass) return;
    setElyBusy(true);
    try {
      const account = await api.loginEly(elyUser, elyPass);
      setElyPass("");
      await refreshEly();
      setStatus(`Ely.by: вход выполнен (${account.username})`);
      logLine(`Ely.by: вход ${account.username}`);
    } catch (e) { setStatus(String(e)); }
    finally { setElyBusy(false); }
  }

  async function selectEly(id: string) {
    await api.setActiveEly(id);
    await refreshEly();
    setStatus("Активный Ely.by-аккаунт изменён");
  }

  async function deleteEly(id: string) {
    await api.removeEly(id);
    await refreshEly();
  }

  async function useOffline() {
    try {
      await api.useOfflineAccount(offlineName);
      setPrefs(p => ({ ...p, nickname: offlineName }));
      setNickname(offlineName);
      setActiveAccountId(null);
      await refreshEly();
      setStatus(`Офлайн-режим: ${offlineName}`);
    } catch (e) { setStatus(String(e)); }
  }

  async function exportPack() {
    if (!settings) return;
    setPackBusy(true);
    try {
      const result = await api.exportModpack(settings.gameDir, null, packName, selected || "", loader);
      setStatus(`Сборка сохранена: ${result.path} (${result.files} файлов)`);
      logLine(`Экспорт сборки: ${result.path}`);
    } catch (e) { setStatus(String(e)); }
    finally { setPackBusy(false); }
  }

  async function importPack() {
    if (!importPath.trim()) return;
    setPackBusy(true);
    try {
      const result = await api.importModpack(importPath.trim(), settings.gameDir);
      const local = await api.localVersions(settings.gameDir);
      setVersions(prev => {
        const known = new Set(prev.map(v => v.id));
        return [...local.filter(v => !known.has(v.id)), ...prev];
      });
      if (result.versionId) setSelected(result.versionId);
      setStatus(result.installError
        ? `Сборка «${result.name}» импортирована, но загрузчик не установлен: ${result.installError}`
        : `Сборка «${result.name}» импортирована, загрузчик установлен: ${result.versionId}`);
      logLine(`Импорт сборки: ${result.name}, ${result.files} файлов, версия ${result.versionId || "не установлена"}`);
      await refreshInstalled();
    } catch (e) { setStatus(String(e)); }
    finally { setPackBusy(false); }
  }

  async function save() {
    if (!settings) return;
    await api.saveSettings(settings);
    setStatus("Настройки сохранены");
    logLine("Настройки сохранены");
  }

  async function diagnose() {
    setDiagnosis(await api.diagnose(log));
  }

  function changeKind(next: ContentKind) {
    setKind(next);
    setModLoader(defaultLoader[next]);
    setModResults([]);
    setModQuery("");
  }

  async function searchContent() {
    if (!modQuery.trim()) return;
    setModBusy(true);
    try {
      setModResults(await api.searchContent(source, modQuery, selected, modLoader, kind));
      setStatus(`${kindLabels[kind]} найдены`);
      logLine(`Поиск: ${modQuery} (${source})`);
    } catch (e) { setStatus(String(e)); }
    finally { setModBusy(false); }
  }

  async function refreshInstalled() {
    if (!settings) return;
    try { setInstalledMods(await api.listContent(source, settings.gameDir, kind)); }
    catch (e) { setStatus(String(e)); }
  }

  async function installContent(projectId: string) {
    if (!settings) return;
    setModBusy(true);
    try {
      const installed = await runTask(`Установка ${kindLabels[kind].toLowerCase()}`,
        () => api.installContent(source, projectId, selected, modLoader, settings.gameDir, kind));
      setStatus(`Установлено: ${installed.join(", ")}`);
      await refreshInstalled();
    } catch (e) { setStatus(String(e)); }
    finally { setModBusy(false); }
  }

  async function toggleContent(mod: InstalledMod) {
    if (!settings) return;
    await api.toggleContent(source, settings.gameDir, kind, mod.filename, !mod.enabled);
    await refreshInstalled();
  }

  async function removeContent(mod: InstalledMod) {
    if (!settings) return;
    await api.removeContent(source, settings.gameDir, kind, mod.filename);
    await refreshInstalled();
  }

  function createBuild() {
    if (!newBuildName.trim() || !selected) return;
    const build: Build = {
      id: `${Date.now()}`,
      name: newBuildName.trim(),
      version: selected,
      loader: newBuildLoader,
      createdAt: new Date().toLocaleDateString("ru-RU")
    };
    setBuilds(prev => [build, ...prev]);
    setNewBuildName("");
    logLine(`Создана сборка: ${build.name}`);
  }

  function launchBuild(build: Build) {
    setSelected(build.version);
    setTab("Играть");
    setStatus(`Выбрана сборка: ${build.name}`);
  }

  function deleteBuild(id: string) {
    setBuilds(prev => prev.filter(b => b.id !== id));
  }

  useEffect(() => {
    if (tab === "Контент") refreshInstalled();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tab, settings, kind, source]);

  const effectiveAccent = prefs.accentOn ? prefs.accent : "#8b93a7";

  const flakes = useMemo(() => Array.from({ length: 70 }, () => ({
    left: Math.random() * 100,
    delay: Math.random() * 8,
    duration: 7 + Math.random() * 9,
    size: 4 + Math.random() * 9,
    opacity: 0.3 + Math.random() * 0.5
  })), []);

  return (
    <div className={`app ${prefs.sidebar === "right" ? "sidebar-right" : ""} ${prefs.theme === "light" ? "light" : ""}`}
      style={{
        zoom: prefs.scale / 100,
        "--accent": effectiveAccent,
        "--accent-soft": hexToRgba(effectiveAccent, 0.18),
        "--accent-border": hexToRgba(effectiveAccent, 0.55),
        "--accent-light": tint(effectiveAccent, 0.45)
      } as CSSProperties}>
      {prefs.snow && (
        <div className="snow" aria-hidden="true">
          {flakes.map((f, i) => (
            <span key={i} style={{
              left: `${f.left}%`,
              animationDelay: `${f.delay}s`,
              animationDuration: `${f.duration}s`,
              width: f.size,
              height: f.size,
              opacity: f.opacity
            }} />
          ))}
        </div>
      )}

      <aside className="sidebar">
        <div className="brand">
          <div className="logo-badge">S</div>
          <div className="brand-text">seuuxd<span> launcher</span></div>
        </div>
        <nav>
          {tabs.map(t => (
            <button key={t} className={tab === t ? "active" : ""} onClick={() => setTab(t)}>{t}</button>
          ))}
        </nav>
        <div className="sidebar-foot">
          <div className="mini-account">
            <div className="face" style={{ backgroundImage: `url(${activeAccount?.skinUrl || effectiveSkin})` }} />
            <div><b>{activeAccount?.username || nickname || "Steve"}</b><small>{activeAccount ? "Microsoft" : "Ely.by"}</small></div>
          </div>
          <button className="ghost small" onClick={() => setLogsOpen(v => !v)}>Логи ({logs.length})</button>
        </div>
        <div className="hint">Ctrl+K — командная палитра</div>
      </aside>

      <main className="content">
        <header>
          <div>
            <h1>{tab}</h1>
            <p className="muted">{status}</p>
          </div>
          <button className="primary" onClick={launch} disabled={!selected}>Запустить</button>
        </header>

        {tab === "Играть" && (
          <section className="grid">
            <div className="card">
              <h2>Версия Minecraft</h2>
              <input placeholder="Поиск версии..." value={query} onChange={e => setQuery(e.target.value)} />
              <div className="version-filters">
                {versionTypes.map(t => (
                  <button key={t} className={versionType === t ? "vfilter active" : "vfilter"} onClick={() => setVersionType(t)}>
                    {versionTypeLabels[t]}
                  </button>
                ))}
              </div>
              <div className="version-list">
                {filtered.map(v => (
                  <button key={v.id} className={selected === v.id ? "version selected" : "version"} onClick={() => setSelected(v.id)}>
                    <span>{v.id}</span><small>{versionTypeLabels[v.type as VersionType] ?? v.type}</small>
                  </button>
                ))}
              </div>
            </div>
            <div className="card">
              <h2>Быстрый запуск</h2>
              <p className="muted">Выбрано: <b>{selected || "—"}</b></p>
              <p className="muted">Найдено версий: {filtered.length}</p>
              <label>Память, МБ<input type="number" value={settings?.memoryMb ?? 4096}
                onChange={e => settings && setSettings({ ...settings, memoryMb: Number(e.target.value) })} /></label>
              <button className="primary wide" onClick={launch} disabled={!selected}>Играть</button>
              <div className="loader-buttons">
                <button className="ghost" onClick={installFabric}
                  disabled={!selected || selected.startsWith("fabric-loader-")}>Fabric</button>
                <button className="ghost" onClick={installQuilt}
                  disabled={!selected || selected.startsWith("quilt-loader-")}>Quilt</button>
                <button className="ghost" onClick={() => installForgeLoader("forge")}
                  disabled={!selected || selected.startsWith("forge-")}>Forge</button>
                <button className="ghost" onClick={() => installForgeLoader("neoforge")}
                  disabled={!selected || selected.startsWith("neoforge-")}>NeoForge</button>
              </div>
              <p className="muted small-note">Загрузчик ставится для выбранной версии игры.</p>
            </div>
          </section>
        )}

        {tab === "Сборки" && (
          <section>
            <div className="card create-build">
              <h2>Новая сборка</h2>
              <div className="build-form">
                <input placeholder="Название сборки" value={newBuildName} onChange={e => setNewBuildName(e.target.value)} />
                <select value={newBuildLoader} onChange={e => setNewBuildLoader(e.target.value)}>
                  <option value="vanilla">Vanilla</option>
                  <option value="fabric">Fabric</option>
                  <option value="forge">Forge</option>
                  <option value="neoforge">NeoForge</option>
                </select>
                <button className="primary" onClick={createBuild}>Создать</button>
              </div>
              <p className="muted">Версия: <b>{selected || "выберите во вкладке Играть"}</b></p>
            </div>
            <div className="build-grid">
              {builds.length === 0 && <div className="card"><p className="muted">Сборок пока нет.</p></div>}
              {builds.map(b => (
                <div className="card build-card" key={b.id}>
                  <div className="build-icon">{b.name.slice(0, 1).toUpperCase()}</div>
                  <div className="build-meta">
                    <b>{b.name}</b>
                    <small>{b.version} · {b.loader}</small>
                    <small>Создана {b.createdAt}</small>
                  </div>
                  <div className="build-actions">
                    <button className="primary" onClick={() => launchBuild(b)}>Играть</button>
                    <button className="danger" onClick={() => deleteBuild(b.id)}>×</button>
                  </div>
                </div>
              ))}
            </div>
          </section>
        )}

        {tab === "Контент" && (
          <section className={prefs.theme === "light" ? "content-light" : "content-dark"}>
            <div className="content-top">
              <div className="source-tabs">
                <button className={source === "modrinth" ? "source active" : "source"} onClick={() => { setSource("modrinth"); setModResults([]); }}>Modrinth</button>
                <button className={source === "curseforge" ? "source active" : "source"} onClick={() => { setSource("curseforge"); setModResults([]); }}>CurseForge</button>
              </div>
              <button className="ghost small" onClick={() => setPrefs(p => ({ ...p, theme: p.theme === "dark" ? "light" : "dark" }))}>
                {prefs.theme === "dark" ? "☀ Светлая тема" : "☾ Тёмная тема"}
              </button>
            </div>
            <div className="kind-tabs">
              {(Object.keys(kindLabels) as ContentKind[]).map(k => (
                <button key={k} className={kind === k ? "kind active" : "kind"} onClick={() => changeKind(k)}>
                  {kindLabels[k]}
                </button>
              ))}
            </div>

            <div className="mods-layout">
              <div className="card">
                <h2>Поиск в {source === "curseforge" ? "CurseForge" : "Modrinth"} — {kindLabels[kind].toLowerCase()}</h2>
                <div className="mod-controls">
                  <input placeholder={`Название: ${kindLabels[kind].toLowerCase()}...`} value={modQuery}
                    onChange={e => setModQuery(e.target.value)}
                    onKeyDown={e => e.key === "Enter" && searchContent()} />
                  <select value={modLoader} onChange={e => setModLoader(e.target.value)}>
                    {kind === "mod" && <>
                      <option value="fabric">Fabric</option>
                      <option value="forge">Forge</option>
                      <option value="neoforge">NeoForge</option>
                      <option value="quilt">Quilt</option>
                    </>}
                    {kind === "shader" && <>
                      <option value="iris">Iris</option>
                      <option value="optifine">OptiFine</option>
                    </>}
                    {kind === "resourcepack" && <option value="minecraft">Minecraft</option>}
                  </select>
                  <button className="primary" onClick={searchContent} disabled={modBusy || !selected}>Найти</button>
                </div>
                <p className="muted">Версия игры: <b>{selected || "не выбрана"}</b></p>
                <div className="mod-list">
                  {modResults.map(m => (
                    <div className="mod-row" key={m.projectId}>
                      {m.iconUrl && <img src={m.iconUrl} alt="" />}
                      <div className="mod-info">
                        <b>{m.title}</b>
                        <span>{m.description}</span>
                        <small>{m.author} · {m.downloads.toLocaleString("ru-RU")} загрузок</small>
                      </div>
                      <button className="ghost" onClick={() => installContent(m.projectId)} disabled={modBusy}>Установить</button>
                    </div>
                  ))}
                </div>
              </div>

              <div className="card">
                <h2>Установлено: {kindLabels[kind].toLowerCase()}</h2>
                <div className="installed-actions">
                  <button className="ghost" onClick={refreshInstalled}>Обновить список</button>
                  <button className="primary" onClick={updateAllMods}>Обновить моды</button>
                </div>
                <div className="mod-list installed">
                  {installedMods.length === 0 && <p className="muted">Пока пусто. Найдите контент слева.</p>}
                  {installedMods.map(m => (
                    <div className="mod-row" key={m.filename}>
                      <div className="mod-info">
                        <b>{m.name}</b>
                        <small>{(m.size / 1024 / 1024).toFixed(1)} МБ · {m.enabled ? "включён" : "отключён"}</small>
                      </div>
                      <button className="ghost" onClick={() => toggleContent(m)}>{m.enabled ? "Выкл" : "Вкл"}</button>
                      <button className="danger" onClick={() => removeContent(m)}>×</button>
                    </div>
                  ))}
                </div>
              </div>
            </div>

            <div className="card pack-card">
              <h2>Сборка модов</h2>
              <div className="pack-grid">
                <div>
                  <label>Название сборки<input value={packName} onChange={e => setPackName(e.target.value)} /></label>
                  <button className="primary" onClick={exportPack} disabled={packBusy || !selected}>
                    Экспорт .seuuxdpack
                  </button>
                  <p className="muted">Сохраняет моды, конфиги, ресурспаки, шейдеры и настройки в папку «Загрузки».</p>
                </div>
                <div>
                  <label>Путь к .seuuxdpack<input value={importPath} onChange={e => setImportPath(e.target.value)}
                    placeholder="C:\Users\...\modpack.seuuxdpack" /></label>
                  <button className="ghost" onClick={importPack} disabled={packBusy || !importPath.trim()}>
                    Импорт сборки
                  </button>
                  <p className="muted">Файлы распаковываются в текущую папку игры с заменой существующих.</p>
                </div>
              </div>
            </div>
          </section>
        )}

        {tab === "Аккаунт" && (
          <section className="account-grid">
            <div className="card account-ms">
              <h2>Microsoft-аккаунт</h2>
              <p className="muted">Вход по коду устройства. Нужен `MICROSOFT_CLIENT_ID` в переменных окружения.</p>
              {!device ? (
                <button className="primary" onClick={loginMicrosoft} disabled={msBusy}>
                  {msBusy ? "Ожидание входа..." : "Войти через Microsoft"}
                </button>
              ) : (
                <div className="device-box">
                  <p className="muted">Откройте страницу и введите код:</p>
                  <a href={device.verificationUri} target="_blank" rel="noreferrer">{device.verificationUri}</a>
                  <div className="device-code">{device.userCode}</div>
                  <small>Код действует {Math.round(device.expiresIn / 60)} мин. Окно можно не закрывать.</small>
                </div>
              )}
              <div className="accounts-list">
                {accounts.length === 0 && <p className="muted">Аккаунтов пока нет.</p>}
                {accounts.map(a => (
                  <div className={a.id === activeAccountId ? "account-row active" : "account-row"} key={a.id}>
                    <img src={a.skinUrl || DEFAULT_SKIN} alt="" />
                    <div className="account-meta">
                      <b>{a.username}</b>
                      <small>{a.uuid}</small>
                    </div>
                    {a.id === activeAccountId
                      ? <span className="badge">Активный</span>
                      : <button className="ghost small" onClick={() => selectAccount(a.id)}>Выбрать</button>}
                    <button className="danger" onClick={() => deleteAccount(a.id)}>×</button>
                  </div>
                ))}
              </div>
            </div>

            <div className="card">
              <h2>Ely.by — вход</h2>
              <label>Логин или e-mail<input value={elyUser} onChange={e => setElyUser(e.target.value)} placeholder="nickname" /></label>
              <label>Пароль<input type="password" value={elyPass} onChange={e => setElyPass(e.target.value)}
                onKeyDown={e => e.key === "Enter" && loginEly()} placeholder="••••••••" /></label>
              <div className="actions">
                <button className="primary" onClick={loginEly} disabled={elyBusy || !elyUser || !elyPass}>
                  {elyBusy ? "Входим..." : "Войти"}
                </button>
                <a className="ghost link-btn" href="https://account.ely.by/register" target="_blank" rel="noreferrer">Регистрация</a>
              </div>
              <div className="accounts-list">
                {elyAccounts.length === 0 && <p className="muted">Нет сохранённых Ely.by-аккаунтов.</p>}
                {elyAccounts.map(a => (
                  <div className={a.active ? "account-row active" : "account-row"} key={a.id}>
                    <img src={a.skinUrl || DEFAULT_SKIN} alt="" />
                    <div className="account-meta"><b>{a.username}</b><small>{a.uuid}</small></div>
                    {a.active ? <span className="badge">Активный</span>
                      : <button className="ghost small" onClick={() => selectEly(a.id)}>Выбрать</button>}
                    <button className="danger" onClick={() => deleteEly(a.id)}>×</button>
                  </div>
                ))}
              </div>
              <p className="muted">Токены Ely.by сохраняются локально. Для входа на серверы Ely.by может понадобиться authlib-injector.</p>
            </div>

            <div className="card">
              <h2>Офлайн-аккаунт</h2>
              <p className="muted">Для одиночной игры и серверов без лицензии.</p>
              <label>Ник<input value={offlineName} onChange={e => setOfflineName(e.target.value)} maxLength={16} /></label>
              <button className="primary" onClick={useOffline}>Играть офлайн</button>
              <p className="muted">UUID генерируется детерминированно из ника.</p>
            </div>
            <div className="card">
              <h2>3D-предпросмотр</h2>
              <Skin3D url={effectiveSkin} nickname={nickname} cape={prefs.cape} />
            </div>
            <div className="card">
              <h2>Скин</h2>
              <div className="big-face" style={{ backgroundImage: `url(${effectiveSkin})` }} />
              <label className="file-label" style={{ marginTop: 12 }}>
                Загрузить свой скин
                <input type="file" accept="image/png" onChange={e => {
                  const file = e.target.files?.[0];
                  if (!file) return;
                  const reader = new FileReader();
                  reader.onload = () => setPrefs(p => ({ ...p, localSkin: String(reader.result || "") }));
                  reader.readAsDataURL(file);
                }} />
              </label>
              <button className="ghost" onClick={() => setPrefs(p => ({ ...p, localSkin: "" }))}>Сбросить скин</button>
              <p className="muted">PNG 64×64. Если не выбран, берётся скин активного аккаунта или Steve.</p>
            </div>
            <div className="card">
              <h2>Плащ</h2>
              <p className="muted">PNG 64×32, как в OptiFine. Плащ виден в 3D-предпросмотре.</p>
              <label className="file-label">
                Загрузить плащ
                <input type="file" accept="image/png" onChange={e => {
                  const file = e.target.files?.[0];
                  if (!file) return;
                  const reader = new FileReader();
                  reader.onload = () => setPrefs(p => ({ ...p, cape: String(reader.result || "") }));
                  reader.readAsDataURL(file);
                }} />
              </label>
              <div className="cape-preview" style={{ backgroundImage: prefs.cape ? `url(${prefs.cape})` : undefined }}>
                {!prefs.cape && <span>Плащ не выбран</span>}
              </div>
              <div className="actions">
                <button className="ghost" onClick={() => setPrefs(p => ({ ...p, cape: "" }))}>Убрать плащ</button>
              </div>
            </div>
          </section>
        )}

        {tab === "Настройки" && settings && (
          <section className="settings-grid">
            <div className="card">
              <h2>Java и производительность</h2>
              <p className="muted">Если Java не указана, лаунчер скачает нужную версию сам.</p>
              <label>Путь к Java<input value={settings.javaPath ?? ""} placeholder="Определяется автоматически"
                onChange={e => setSettings({ ...settings, javaPath: e.target.value || null })} /></label>
              <label>JVM-аргументы<input value={settings.jvmArgs}
                onChange={e => setSettings({ ...settings, jvmArgs: e.target.value })} /></label>
              <label className="row"><input type="checkbox" checked={settings.portable}
                onChange={e => setSettings({ ...settings, portable: e.target.checked })} /> Портативный режим</label>
              <div className="actions">
                <button className="ghost" onClick={() => api.detectJava().then(p => p && setSettings({ ...settings, javaPath: p }))}>Найти Java</button>
                <button className="primary" onClick={save}>Сохранить</button>
              </div>
            </div>

            <div className="card">
              <h2>Интерфейс</h2>
              <label>Боковая панель
                <select value={prefs.sidebar} onChange={e => setPrefs(p => ({ ...p, sidebar: e.target.value as UiPrefs["sidebar"] }))}>
                  <option value="left">Слева</option>
                  <option value="right">Справа</option>
                </select>
              </label>
              <label>Тема
                <select value={prefs.theme} onChange={e => setPrefs(p => ({ ...p, theme: e.target.value as UiPrefs["theme"] }))}>
                  <option value="dark">Тёмная</option>
                  <option value="light">Светлая</option>
                </select>
              </label>
              <label className="row">
                <input type="checkbox" checked={prefs.accentOn} onChange={e => setPrefs(p => ({ ...p, accentOn: e.target.checked }))} />
                Использовать цветной акцент
              </label>
              <label>Основной цвет
                <div className="color-row">
                  <input type="color" value={prefs.accent} onChange={e => setPrefs(p => ({ ...p, accent: e.target.value }))} />
                  <code>{prefs.accent}</code>
                </div>
              </label>
              <div className="swatches">
                {["#ff4d9d", "#7c5cff", "#3b82f6", "#22c55e", "#f59e0b", "#ef4444", "#14b8a6"].map(c => (
                  <button key={c} className={prefs.accent === c ? "swatch active" : "swatch"}
                    style={{ background: c }} onClick={() => setPrefs(p => ({ ...p, accent: c }))} aria-label={c} />
                ))}
              </div>
              <label className="row">
                <input type="checkbox" checked={prefs.snow} onChange={e => setPrefs(p => ({ ...p, snow: e.target.checked }))} />
                Снег в интерфейсе
              </label>
              <label>Масштаб интерфейса: {prefs.scale}%
                <input type="range" min={80} max={130} step={5} value={prefs.scale}
                  onChange={e => setPrefs(p => ({ ...p, scale: Number(e.target.value) }))} />
              </label>
              <button className="ghost" onClick={() => setPrefs(defaultPrefs)}>Сбросить оформление</button>
            </div>
          </section>
        )}

        {tab === "Диагностика" && (
          <section className="card">
            <h2>Анализатор крашей</h2>
            <textarea rows={8} placeholder="Вставьте crash-report или лог..." value={log} onChange={e => setLog(e.target.value)} />
            <button className="primary" onClick={diagnose}>Разобрать</button>
            {diagnosis.length > 0 && <ul>{diagnosis.map((d, i) => <li key={i}>{d}</li>)}</ul>}
          </section>
        )}
      </main>

      {logsOpen && (
        <section className="log-panel">
          <div className="log-head">
            <b>Логи приложения</b>
            <div>
              <button className="ghost small" onClick={() => setLogs([])}>Очистить</button>
              <button className="ghost small" onClick={() => setLogsOpen(false)}>Закрыть</button>
            </div>
          </div>
          <div className="log-body">
            {logs.length === 0 ? <p className="muted">Пока пусто.</p> : logs.map((l, i) => <div key={i}>{l}</div>)}
          </div>
        </section>
      )}

      <div className="dock" role="navigation" aria-label="Быстрая навигация">
        {tabs.map((t, i) => (
          <button key={t} className={tab === t ? "dock-btn active" : "dock-btn"}
            data-label={t} onClick={() => setTab(t)} aria-label={t}>
            {["▶", "▦", "◈", "☺", "⚙", "⚠"][i]}
          </button>
        ))}
        <div className="dock-sep" />
        <button className="dock-btn" data-label={prefs.theme === "dark" ? "Светлая тема" : "Тёмная тема"}
          onClick={() => setPrefs(p => ({ ...p, theme: p.theme === "dark" ? "light" : "dark" }))} aria-label="Тема">
          {prefs.theme === "dark" ? "☀" : "☾"}
        </button>
        <button className="dock-btn" data-label="Логи" onClick={() => setLogsOpen(v => !v)} aria-label="Логи">≡</button>
        <button className="dock-btn" data-label={prefs.snow ? "Выключить снег" : "Включить снег"}
          onClick={() => setPrefs(p => ({ ...p, snow: !p.snow }))} aria-label="Снег">❄</button>
      </div>

      <div className="queue">
        {tasks.map(t => (
          <div className={`task ${t.status}`} key={t.id}>
            <div className="task-top"><span>{t.label}</span><small>{t.status === "done" ? "готово" : t.status === "error" ? "ошибка" : `${Math.round(t.progress)}%`}</small></div>
            <div className="bar"><div style={{ width: `${t.progress}%` }} /></div>
          </div>
        ))}
      </div>
    </div>
  );
}
