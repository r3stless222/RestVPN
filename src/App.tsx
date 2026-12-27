import { useEffect, useEffectEvent, useRef, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { version } from "../package.json";
import {
  Activity,
  Check,
  ChevronRight,
  ClipboardPaste,
  Cpu,
  FileText,
  House,
  PanelBottomClose,
  Languages,
  ExternalLink,
  Link2,
  LoaderCircle,
  Minus,
  Plus,
  RefreshCw,
  Search,
  Server as ServerIcon,
  Settings2,
  ShieldCheck,
  Terminal,
  Trash2,
  X,
  Zap,
} from "lucide-react";
import {
  desktop,
  openProviderLink,
  showMain,
  runningApps,
  type Split,
  type Subscription,
  systemButton,
  type Mode,
  type Route as RouteKey,
  type Server,
} from "./client";
import { Dashboard, Flag, cleanServerName, protocol, routes } from "./Dashboard";
import { locale, localizePlace, setLang, t, useLang, type TKey } from "./i18n";
import { useVpn, type Vpn } from "./useVpn";

const tabs = [
  { icon: House, label: "tab.home" },
  { icon: ServerIcon, label: "tab.servers" },
  { icon: Settings2, label: "tab.settings" },
] as const satisfies readonly { icon: unknown; label: TKey }[];
type Dialog = "select" | "route" | "add" | "demo" | "logs" | "admin";
type Removal = { id: string; name: string; subscription: boolean };

function Switch({ enabled }: { enabled: boolean }) {
  return (
    <span aria-hidden className={"toggle " + (enabled ? "enabled" : "")}>
      <i />
    </span>
  );
}

function SortControl({ vpn }: { vpn: Vpn }) {
  return (
    <div className="sort-bar">
      <span className="sort-label">{t("sort.label")}</span>
      <div
        className="segmented small sort"
        role="group"
        aria-label={t("sort.aria")}
      >
        {(
          [
            ["ping", "sort.ping"],
            ["source", "sort.source"],
          ] as const
        ).map(([value, label]) => (
          <button
            key={value}
            aria-pressed={vpn.sortOrder === value}
            disabled={!!vpn.busy}
            onClick={() => vpn.setSortOrder(value)}
          >
            {t(label)}
          </button>
        ))}
      </div>
    </div>
  );
}

function Sheet({
  title,
  children,
  close,
}: {
  title: string;
  children: ReactNode;
  close: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const el = dialog.current!;
    el.showModal();
    return () => el.close();
  }, []);
  return (
    <dialog
      ref={dialog}
      onCancel={close}
      aria-label={title}
      onClick={(e) => {
        if (e.target === e.currentTarget) close();
      }}
    >
      <div className="veil" onClick={close} />
      <div className="sheet">
        <div className="sheet-head">
          <h2>{title}</h2>
          <button
            className="icon-btn sheet-close"
            onClick={close}
            aria-label={t("sheet.close")}
          >
            <X size={16} />
          </button>
        </div>
        {children}
      </div>
    </dialog>
  );
}

function ServerRows({
  vpn,
  pick,
  remove,
}: {
  vpn: Vpn;
  pick: (s?: Server) => void;
  remove?: (arg: Removal) => void;
}) {
  const [query, setQuery] = useState("");
  const normalize = (s: string) => s.normalize("NFKC").toLowerCase().replace(/ё/g,"е");
  const words = normalize(query.trim()).split(/\s+/).filter(Boolean);
  const results = words.length ? vpn.servers.filter(s => {
    const text = normalize([s.name, cleanServerName(s.name), s.city, localizePlace(s.city), s.flag, protocol(s), s.protocol].join(" "));
    return words.every(word => text.includes(word));
  }) : vpn.servers;
  return (
    <>
    <label className="server-search">
      <Search size={16}/>
      <input type="search" value={query} onChange={e=>setQuery(e.currentTarget.value)}
        placeholder={t("servers.search")} aria-label={t("servers.search")}
        onKeyDown={e=>{if(e.key==="Escape" && query){e.preventDefault();setQuery("");}}}/>
      {!!words.length && <span aria-live="polite">{results.length}/{vpn.servers.length}</span>}
    </label>
    <div className={"glass rows"+(remove?"":" picker-results")}>
      {!results.length && <p className="p-5 text-center muted">{t("servers.noMatch")}</p>}
      {!words.length && <button
        className="row"
        onClick={() => pick()}
        disabled={!!vpn.busy || !vpn.servers.some(s=>!s.unsupported)}
        aria-pressed={vpn.auto}
      >
        <span className="symbol accent">
          <Zap size={18} />
        </span>
        <span className="flex-1 text-left">
          <b>{t("servers.auto")}</b>
          <span className="sub block">{t("servers.autoHint")}</span>
        </span>
        {vpn.busy === "select" ? (
          <LoaderCircle className="animate-spin" size={17} />
        ) : (
          vpn.auto && <Check size={18} className="accent" />
        )}
      </button>}
      {results.map((s) => {
        const ms = vpn.latency(s);
        const selected = s.id === vpn.server?.id;
        return (
          <div className={"row " + (selected ? "selected" : "")} key={s.id}>
            <button
              className="flex min-w-0 flex-1 items-center gap-3 text-left"
              disabled={!!vpn.busy || s.unsupported}
              title={s.unsupported ? t("servers.unsupported") : s.name}
              aria-pressed={selected}
              onClick={() => pick(s)}
            >
              <Flag server={s} />
              <span className="min-w-0 flex-1">
                <b className="block truncate">{cleanServerName(s.name)}</b>
                <span className="sub block truncate">
                  {[localizePlace(s.city), protocol(s)]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
              </span>
              {selected && !vpn.auto && <Check className="accent" size={16} />}
              <span className={"ping " + (ms && ms < 100 ? "accent" : "muted")}>
                {vpn.busy === "ping"
                  ? "…"
                  : ms
                    ? ms + " " + t("common.ms")
                    : "—"}
              </span>
            </button>
            {remove && (
              <button
                className="icon-btn delete"
                disabled={!!vpn.busy}
                aria-label={t("common.deleteNamed", {
                  name: cleanServerName(s.name),
                })}
                onClick={() => remove({ ...s, subscription: false })}
              >
                <Trash2 size={15} />
              </button>
            )}
          </div>
        );
      })}
    </div>
    </>
  );
}

function ProviderDetails({sub, vpn}:{sub: Subscription; vpn: Vpn}) {
  const m = sub.metadata;
  if (!m) return null;
  const size = (n: number) => {
    const unit = Math.min(4, Math.floor(Math.log(Math.max(1,n))/Math.log(1024)));
    return (n/1024**unit).toLocaleString(locale(),{maximumFractionDigits:1})+
      " "+["B","KB","MB","GB","TB"][unit];
  };
  const link = (url:string, label:string, key:string|number) =>
    <button type="button" className="provider-link" key={key} title={url}
      onClick={()=>void openProviderLink(url).catch(()=>vpn.notify(t("provider.error")))}>
      {label}<ExternalLink size={11}/>
    </button>;
  const message = m.description?.replace(/\\n/g,"\n").split(/(https?:\/\/[^\s<>"'\]]+|\bt\.me\/[\w/?=+.-]+|(?<![\w.])@[a-zA-Z0-9_]{4,32}\b)/gi);
  return <div className="provider-details">
    {(m.used!=null || m.expire!=null) && <div className="provider-info">
      {m.used!=null && <span>{size(m.used)}{m.total!=null && " / "+(m.total ? size(m.total) : "∞")}</span>}
      {!!m.expire && <span>{t("provider.until")} {new Date(m.expire*1000).toLocaleDateString(locale())}</span>}
    </div>}
    {m.used!=null && !!m.total && <progress max={m.total} value={m.used}/>}
    {message && <div className="provider-message">{message.map((part,i)=>{
      if(i%2===0) return part;
      const label=part.replace(/[.,!;:?)]+$/,"");
      const url=label.startsWith("@") ? "https://t.me/"+label.slice(1) :
        /^t\.me\//i.test(label) ? "https://"+label : label;
      return <span key={i}>{link(url,label,i)}{part.slice(label.length)}</span>;
    })}</div>}
    {(m.support || m.website) && <div className="provider-links">
      {m.support && link(m.support,t("provider.support"),"support")}
      {m.website && m.website!==m.support && link(m.website,t("provider.site"),"web")}
    </div>}
  </div>;
}

function Servers({
  vpn,
  add,
  remove,
}: {
  vpn: Vpn;
  add: () => void;
  remove: (r: Removal) => void;
}) {
  return (
    <section className="page">
      <h1>{t("servers.title")}</h1>
      <div className="actions grid grid-cols-2 gap-2.5">
        <button
          className="primary"
          onClick={() => vpn.add()}
          disabled={!!vpn.busy}
        >
          {vpn.busy === "import" ? (
            <LoaderCircle className="animate-spin" size={17} />
          ) : (
            <ClipboardPaste size={17} />
          )}
          {t("servers.fromClipboard")}
        </button>
        <button className="glass action" onClick={add} disabled={!!vpn.busy}>
          <Plus size={18} />
          {t("servers.addUrl")}
        </button>
      </div>
      <div className="section-title">
        <h3>{t("servers.subscriptions")}</h3>
        <span title={t("servers.hwidTitle")}>
          {desktop ? t("servers.hwidPrefix") : ""}
          {t("servers.autorefresh")}
        </span>
      </div>
      {vpn.subscriptions.length ? (
        <div className="glass rows">
          {vpn.subscriptions.map((sub) => (
            <section className="provider" key={sub.id}>
            <div className="row">
              <span className="symbol">
                <Link2 size={17} />
              </span>
              <span className="min-w-0 flex-1">
                <b className="block" title={sub.name}>{sub.name}</b>
                <span className="sub block truncate">
                  {t("servers.subMeta", {
                    count: sub.count,
                    date: new Date(sub.updated * 1000).toLocaleString(locale(), {
                      day: "2-digit",
                      month: "2-digit",
                      hour: "2-digit",
                      minute: "2-digit",
                    }),
                  })}
                </span>
              </span>
              <button
                className="text-btn"
                onClick={() => vpn.refresh(sub.id)}
                disabled={!!vpn.busy}
              >
                <RefreshCw
                  size={13}
                  className={vpn.busy === sub.id ? "animate-spin" : ""}
                />
                {t("servers.refresh")}
              </button>
              <button
                className="icon-btn delete"
                aria-label={t("common.deleteNamed", { name: sub.name })}
                onClick={() => remove({ ...sub, subscription: true })}
                disabled={!!vpn.busy}
              >
                <Trash2 size={15} />
              </button>
            </div>
            <ProviderDetails sub={sub} vpn={vpn}/>
            </section>
          ))}
        </div>
      ) : (
        <button className="glass empty" onClick={add}>
          {t("servers.addSubscription")}
        </button>
      )}
      <div className="section-title">
        <h3>{t("servers.titleCount", { count: vpn.servers.length })}</h3>
        <button
          className="text-btn"
          disabled={!!vpn.busy || !vpn.servers.length}
          onClick={vpn.test}
        >
          <Activity
            size={15}
            className={vpn.busy === "ping" ? "animate-pulse" : ""}
          />
          {vpn.busy === "ping" ? t("servers.pingBusy") : t("servers.pingAll")}
        </button>
      </div>
      {!!vpn.servers.length && <SortControl vpn={vpn} />}
      {vpn.servers.length ? (
        <ServerRows vpn={vpn} pick={(s) => vpn.select(s)} remove={remove} />
      ) : (
        <div className="glass empty">{t("servers.empty")}</div>
      )}
    </section>
  );
}

function Journal({ vpn, full = false }: { vpn: Vpn; full?: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = ref.current!;
    el.scrollTop = el.scrollHeight;
  }, [vpn.logs]);
  return (
    <div
      className={"journal glass " + (full ? "full" : "")}
      ref={ref}
      role="log"
    >
      {!vpn.logs.length && <span className="muted">{t("journal.empty")}</span>}
      {vpn.logs.map((line, i) => (
        <div key={i}>
          <time>{new Date(line.at).toLocaleTimeString(locale())}</time>{" "}
          {typeof line.text === "function" ? line.text() : line.text}
        </div>
      ))}
    </div>
  );
}

function AppRouting({ vpn, close }: { vpn: Vpn; close: () => void }) {
  const ru = useLang() === "ru";
  const [split, setSplit] = useState<Split>(vpn.mode.split ?? {kind:"off", apps:[]});
  const [running, setRunning] = useState<string[]>([]);
  const [query, setQuery] = useState("");
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    void runningApps().then(setRunning).catch(() => setFailed(true));
  }, []);
  const key = (name:string) => name.toLowerCase();
  const selected = new Set(split.apps.map(key));
  const input = query.trim().split(/[\\/]/).pop() ?? "";
  const candidate = /\.exe$/i.test(input) ? input : input + ".exe";
  const names = new Map([...running,...split.apps].map(name => [key(name),name]));
  const canAdd = input && candidate.length > 4 && candidate.length <= 255 &&
    !/[<>:"|?*\u0000-\u001f]/.test(candidate) && !names.has(key(candidate));
  const results = [...names.values()].filter(name => key(name).includes(key(input)))
    .sort((a,b) => Number(selected.has(key(b))) - Number(selected.has(key(a))) || a.localeCompare(b));
  function toggle(name:string) {
    const apps = selected.has(key(name))
      ? split.apps.filter(app => key(app) !== key(name))
      : [...split.apps,name];
    setSplit({...split,apps});
  }
  const labels = ru ? ["Выкл.", "В обход VPN", "Только в VPN"] : ["Off","Bypass VPN","VPN only"];
  return <Sheet title={ru ? "Раздельное туннелирование" : "Split tunneling"} close={close}>
    <div className="glass segmented app-tabs">
      {(["off","exclude","include"] as const).map((kind,i) =>
        <button key={kind} aria-pressed={split.kind===kind} onClick={()=>setSplit({...split,kind})}>{labels[i]}</button>)}
    </div>
    <p className="hint">{split.kind==="off"
      ? ru ? "Все приложения используют выбранный маршрут TUN." : "All apps follow the selected TUN route."
      : split.kind==="exclude"
        ? ru ? "Выбранные приложения идут напрямую. Остальные используют маршрут TUN." : "Selected apps connect directly. Others follow the TUN route."
        : ru ? "Только выбранные приложения используют маршрут TUN. Остальные идут напрямую." : "Only selected apps follow the TUN route. Others connect directly."}</p>
    {split.kind!=="off" && <>
      <input className="app-filter" type="search" value={query} onChange={e=>setQuery(e.target.value)}
        placeholder={ru ? "Поиск или имя .exe" : "Search or enter an .exe name"}
        aria-label={ru ? "Имя процесса" : "Process name"} />
      {failed && <p className="error">{ru ? "Список недоступен. Введите имя вручную." : "List unavailable. Enter a name manually."}</p>}
      <div className="flex items-center justify-between my-2">
        <span className="muted text-xs">{ru ? "Выбрано" : "Selected"} · {split.apps.length}/256</span>
        <button className="text-btn" disabled={!split.apps.length} onClick={()=>setSplit({...split,apps:[]})}>{ru ? "Очистить" : "Clear"}</button>
      </div>
      <div className="glass rows app-processes">
        {canAdd && <button className="row" disabled={split.apps.length>=256} onClick={()=>{toggle(candidate);setQuery("");}}>
          <Plus size={16}/><span className="truncate">{ru ? "Добавить" : "Add"} {candidate}</span>
        </button>}
        {results.map(name => <button key={key(name)} className="row" role="checkbox" aria-checked={selected.has(key(name))}
          disabled={!selected.has(key(name)) && split.apps.length>=256} onClick={()=>toggle(name)}>
          <span className="truncate flex-1 text-left" title={name}>{name}</span>
          {selected.has(key(name)) && <Check size={16} color="var(--ok)"/>}
        </button>)}
      </div>
    </>}
    <p className="hint">{!vpn.mode.tun ? (ru ? "Правила начнут действовать при включении TUN." : "Rules apply when TUN is enabled.")
      : vpn.on ? (ru ? "При сохранении VPN переподключится." : "Saving reconnects the VPN.") : null}</p>
    <button className="primary w-full mt-3" disabled={!!vpn.busy || (split.kind!=="off" && !split.apps.length)}
      onClick={()=>{close();void vpn.configure({...vpn.mode,split});}}>{ru ? "Сохранить" : "Save"}</button>
  </Sheet>;
}

function Settings({
  vpn,
  configure,
  showLogs,
}: {
  vpn: Vpn;
  configure: (mode: Mode) => void;
  showLogs: () => void;
}) {
  const { mode, env } = vpn;
  const lang = useLang();
  const [editingApps,setEditingApps]=useState(false);
  return (
    <section className="page">
      <h1>{t("settings.title")}</h1>
      <h3>{t("settings.mode")}</h3>
      <div className="glass segmented">
        {[false, true].map((tun) => (
          <button
            key={String(tun)}
            aria-pressed={mode.tun === tun}
            disabled={!!vpn.busy}
            onClick={() =>
              configure({
                ...mode,
                tun,
                routing: mode.routing === "proxy" ? "global" : mode.routing,
              })
            }
          >
            {tun ? <ShieldCheck size={16} /> : <ServerIcon size={15} />}
            {tun ? t("settings.modeTun") : t("settings.modeProxy")}
          </button>
        ))}
      </div>
      <p className="hint">
        {mode.routing === "proxy"
          ? t("settings.hintProxy")
          : mode.tun
            ? t("settings.hintTun")
            : t("settings.hintSystem")}
      </p>
      <div className="glass rows mt-4">
        <button className="row" disabled={!!vpn.busy} onClick={()=>setEditingApps(true)}>
          <PanelBottomClose size={18} className="muted"/>
          <b className="flex-1 text-left">{lang==="ru" ? "Раздельное туннелирование" : "Split tunneling"}</b>
          <span className="muted text-xs">{mode.split && mode.split.kind!=="off" ? (mode.tun ? mode.split.apps.length : "TUN") : lang==="ru" ? "Выкл." : "Off"}</span>
          <ChevronRight size={15}/>
        </button>
        {editingApps && <AppRouting vpn={vpn} close={()=>setEditingApps(false)}/>}
        <div className="row">
          <Languages size={18} className="muted" />
          <b className="flex-1">{t("settings.language")}</b>
          <div
            className="segmented small lang"
            role="group"
            aria-label={t("settings.language")}
          >
            <button
              aria-pressed={lang === "ru"}
              onClick={() => setLang("ru")}
            >
              Русский
            </button>
            <button
              aria-pressed={lang === "en"}
              onClick={() => setLang("en")}
            >
              English
            </button>
          </div>
        </div>
        <button
          className="row"
          onClick={() => vpn.autostart(!env?.autostart, !!env?.minimized)}
          role="switch"
          aria-checked={env?.autostart}
          disabled={!!vpn.busy}
        >
          <Cpu size={18} className="muted" />
          <b className="flex-1 text-left">{t("settings.autostart")}</b>
          <Switch enabled={!!env?.autostart} />
        </button>
        {env?.autostart && (
          <button
            className="row"
            role="switch"
            aria-checked={env.minimized}
            disabled={!!vpn.busy}
            onClick={() => vpn.autostart(true, !env.minimized)}
          >
            <PanelBottomClose size={18} className="muted" />
            <b className="flex-1 text-left">{t("settings.minimized")}</b>
            <Switch enabled={env.minimized} />
          </button>
        )}
        <div className="row">
          <Activity size={18} className="muted" />
          <b className="flex-1">{t("settings.pingCheck")}</b>
          <div
            className="segmented small"
            role="group"
            aria-label={t("settings.pingCheck")}
          >
            {[false, true].map((value) => (
              <button
                key={String(value)}
                aria-pressed={vpn.http === value}
                disabled={!!vpn.busy}
                onClick={() => vpn.changeHttp(value)}
              >
                {value ? "HTTP" : "TCP"}
              </button>
            ))}
          </div>
        </div>
      </div>
      <div className="section-title">
        <button className="flex items-center gap-1.5" onClick={showLogs}>
          <Terminal size={16} />
          <h3>{t("settings.coreLogs")}</h3>
          <ChevronRight size={14} />
        </button>
        <button className="text-btn" onClick={vpn.clearLogs}>
          {t("settings.clear")}
        </button>
      </div>
      <Journal vpn={vpn} />
      <div className="version">
        RestVPN {version} · {env?.demo ? t("common.demo") : "sing-box"}
      </div>
    </section>
  );
}

function ImportForm({ vpn, close }: { vpn: Vpn; close: () => void }) {
  const [text, setText] = useState("");
  const [error, setError] = useState(false);
  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        if (await vpn.add(text.trim())) close();
        else setError(true);
      }}
    >
      <p className="hint mb-3">
        {desktop ? t("import.desktopHint") : t("import.browserHint")}
      </p>
      <textarea
        autoFocus
        spellCheck={false}
        aria-label={t("import.aria")}
        autoComplete="off"
        placeholder={t("import.placeholder")}
        rows={4}
        value={text}
        onChange={(e) => {
          setText(e.target.value);
          setError(false);
        }}
      />
      {error &&
        (() => {
          const last = vpn.logs.at(-1);
          const text =
            typeof last?.text === "function" ? last.text() : last?.text;
          return (
            <p role="alert" className="error">
              {text}
            </p>
          );
        })()}
      <button
        className="primary mt-3 w-full"
        disabled={!!vpn.busy || !text.trim()}
      >
        {vpn.busy ? t("import.busy") : t("import.submit")}
      </button>
    </form>
  );
}

export default function App() {
  const vpn = useVpn();
  useLang();
  const [tab, setTab] = useState(0);
  const [dialog, setDialog] = useState<Dialog>();
  const [removal, setRemoval] = useState<Removal>();
  const [hidden, setHidden] = useState<"minimize" | "close">();
  const close = () => {
    setDialog(undefined);
    setRemoval(undefined);
  };
  function configure(mode: Mode) {
    close();
    if (mode.tun && !vpn.env?.demo && !vpn.env?.admin) setDialog("admin");
    else if (mode.tun !== vpn.mode.tun || mode.routing !== vpn.mode.routing)
      void vpn.configure(mode);
  }
  function toggle() {
    if (!vpn.server) {
      close();
      setTab(1);
      return false;
    }
    if (!vpn.on && vpn.mode.tun && !vpn.env?.demo && !vpn.env?.admin) {
      setDialog("admin");
      return false;
    }
    return vpn.toggle();
  }
  const trayToggle = useEffectEvent(async () => {
    if (!vpn.busy && !(await toggle())) await showMain();
  });
  useEffect(() => {
    if (!desktop) return;
    const unlisten = listen("tray-toggle", () => void trayToggle());
    return () => { void unlisten.then((stop) => stop()); };
  }, []);
  function windowAction(action: "minimize" | "close") {
    if (desktop)
      void systemButton(action).catch(() =>
        vpn.notify(t("window.controlError")),
      );
    else {
      setHidden(action);
      close();
    }
  }
  if (hidden)
    return (
      <button className="restore glass" onClick={() => setHidden(undefined)}>
        <img src="/restvpn.svg" width={32} alt="" />
        {hidden === "close" ? t("window.open") : t("window.restore")} RestVPN
      </button>
    );
  return (
    <main
      className={
        "window " +
        (desktop ? "desktop" : "preview") +
        (vpn.status === "on" ? " is-on" : "")
      }
    >
      <div className="ambient" aria-hidden="true">
        <span className="orb orb-steel" />
        <span className="orb orb-blue" />
        <span className="orb orb-teal" />
      </div>
      <header data-tauri-drag-region className="titlebar">
        <div className="wordmark flex items-center" aria-label="RestVPN">
          <img src="/restvpn.svg" width={28} alt="" />
          Rest<span>VPN</span>
        </div>
        {vpn.env?.demo && (
          <button
            className="demo"
            onClick={() => setDialog("demo")}
            title={t("window.demoTooltip")}
          >
            {t("common.demo")}
          </button>
        )}
        <div className="window-controls">
          <button
            className="win-btn"
            onClick={() => windowAction("minimize")}
            aria-label={t("window.minimize")}
          >
            <Minus size={15} strokeWidth={2.2} />
          </button>
          <button
            className="win-btn close"
            onClick={() => windowAction("close")}
            aria-label={t("window.close")}
            title={t("window.close")}
          >
            <X size={15} strokeWidth={2.2} />
          </button>
        </div>
      </header>
      {!vpn.env ? (
        <div className="m-auto p-6 text-center">
          {vpn.loadError || <LoaderCircle className="animate-spin" />}
        </div>
      ) : (
        <div className="content" key={tab}>
          {tab === 0 && (
            <Dashboard
              vpn={vpn}
              choose={() =>
                vpn.servers.length ? setDialog("select") : setTab(1)
              }
              route={() => setDialog("route")}
              toggle={toggle}
            />
          )}
          {tab === 1 && (
            <Servers
              vpn={vpn}
              add={() => setDialog("add")}
              remove={setRemoval}
            />
          )}
          {tab === 2 && (
            <Settings
              vpn={vpn}
              configure={configure}
              showLogs={() => setDialog("logs")}
            />
          )}
        </div>
      )}
      <nav>
        {tabs.map(({ label, icon: Icon }, i) => (
          <button
            key={label}
            aria-current={i === tab ? "page" : undefined}
            onClick={() => setTab(i)}
          >
            <Icon size={21} strokeWidth={1.85} />
            {t(label)}
          </button>
        ))}
      </nav>
      {vpn.toast && (
        <button role="status" className="toast" onClick={() => vpn.notify("")}>
          {vpn.toast}
        </button>
      )}
      {dialog === "demo" && (
        <Sheet title={t("demo.title")} close={close}>
          <p className="description">{t("demo.p1")}</p>
          <p className="description mt-3">
            {desktop ? t("demo.p2desktop") : t("demo.p2browser")}
          </p>
        </Sheet>
      )}
      {dialog === "add" && (
        <Sheet title={t("import.title")} close={close}>
          <ImportForm vpn={vpn} close={close} />
        </Sheet>
      )}
      {dialog === "select" && (
        <Sheet title={t("select.title")} close={close}>
          {!!vpn.servers.length && <SortControl vpn={vpn} />}
          <div>
            <ServerRows
              vpn={vpn}
              pick={(s) => {
                close();
                void vpn.select(s);
              }}
            />
          </div>
          <button
            className="text-btn mt-4 w-full"
            onClick={() => {
              close();
              setTab(1);
            }}
          >
            {t("select.manage")}
            <ChevronRight size={16} />
          </button>
        </Sheet>
      )}
      {dialog === "route" && (
        <Sheet title={t("route.title")} close={close}>
          <div className="glass rows">
            {(Object.keys(routes) as RouteKey[]).map((routing) => {
              const { icon: Icon, name, hint } = routes[routing];
              return (
                <button
                  key={routing}
                  className="row"
                  aria-pressed={vpn.mode.routing === routing}
                  onClick={() =>
                    configure({
                      ...vpn.mode,
                      routing,
                      tun: routing === "proxy" ? false : vpn.mode.tun,
                    })
                  }
                >
                  <span className="symbol">
                    <Icon size={18} />
                  </span>
                  <span className="flex-1 text-left">
                    <b>{t(name)}</b>
                    <span className="sub block">{t(hint)}</span>
                  </span>
                  {vpn.mode.routing === routing && (
                    <Check size={17} className="accent" />
                  )}
                </button>
              );
            })}
          </div>
        </Sheet>
      )}
      {dialog === "logs" && (
        <Sheet title={t("logs.title")} close={close}>
          <Journal vpn={vpn} full />
          <button className="text-btn mt-4 w-full" onClick={vpn.clearLogs}>
            <FileText size={15} />
            {t("settings.clearLogs")}
          </button>
        </Sheet>
      )}
      {dialog === "admin" && (
        <Sheet title={t("admin.title")} close={close}>
          <p className="description">{t("admin.text")}</p>
          <button
            className="primary mt-5 w-full"
            onClick={() => {
              close();
              void vpn.elevate();
            }}
          >
            {t("admin.restart")}
          </button>
        </Sheet>
      )}
      {removal && (
        <Sheet
          title={
            removal.subscription
              ? t("remove.subTitle")
              : t("remove.serverTitle")
          }
          close={close}
        >
          <p className="description break-words">
            {localizePlace(removal.name) ?? removal.name}
            {removal.subscription
              ? t("remove.subText")
              : t("remove.serverText")}
          </p>
          <div className="mt-5 grid grid-cols-2 gap-3">
            <button className="glass action" onClick={close}>
              {t("remove.cancel")}
            </button>
            <button
              className="action danger"
              onClick={() => {
                close();
                void vpn.remove(removal.id, removal.subscription);
              }}
            >
              {t("remove.confirm")}
            </button>
          </div>
        </Sheet>
      )}
    </main>
  );
}
