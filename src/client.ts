import { invoke, isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

export const desktop = isTauri();
export type Route = "global" | "smart" | "proxy";
export type Server = {
  id: string;
  name: string;
  protocol: string;
  insecure?: boolean;
  unsupported?: boolean;
  reality?: boolean;
  flag?: string;
  city?: string;
  latency?: number;
};
export type Subscription = {
  metadata?: {
    description?: string | null;
    website?: string | null;
    support?: string | null;
    used?: number | null;
    total?: number | null;
    expire?: number | null;
  } | null;
  id: string;
  name: string;
  updated: number;
  count: number;
};
export const openProviderLink = (url: string) =>
  invoke("open_provider_link", { url });
export type Catalog = { servers: Server[]; subscriptions: Subscription[] };
export type Environment = {
  demo: boolean;
  admin: boolean;
  autostart: boolean;
  minimized: boolean;
  recovering: boolean;
  active: string | null;
  port: number;
};
export type Probe = { id: string; ms: number | null };
export type Speed = { download: number; upload: number };
export type Split = { kind: "off" | "include" | "exclude"; apps: string[] };
export type Mode = { routing: Route; tun: boolean; split?: Split };
export const runningApps = () => desktop
  ? invoke<string[]>("running_apps")
  : Promise.resolve(["chrome.exe", "Discord.exe", "firefox.exe", "Steam.exe", "Telegram.exe"]);

export const wait = (ms: number) =>
  new Promise((resolve) => setTimeout(resolve, ms));
export const empty: Catalog = { servers: [], subscriptions: [] };

export function read<T>(key: string, initial: T): T {
  try {
    return (
      JSON.parse(localStorage.getItem("restvpn." + key) ?? "null") ?? initial
    );
  } catch {
    return initial;
  }
}
export function save(key: string, value: unknown) {
  localStorage.setItem("restvpn." + key, JSON.stringify(value));
}

const demoFeed = "demo:restvpn";
const firstRun: Catalog = {
  servers: [
    {
      id: demoFeed + ":nl",
      name: "Нидерланды",
      city: "Амстердам",
      flag: "nl",
      protocol: "vless",
      reality: true,
      latency: 24,
    },
    {
      id: demoFeed + ":de",
      name: "Германия",
      city: "Франкфурт",
      flag: "de",
      protocol: "hysteria2",
      latency: 38,
    },
    {
      id: demoFeed + ":fi",
      name: "Финляндия",
      city: "Хельсинки",
      flag: "fi",
      protocol: "tuic",
      latency: 42,
    },
    {
      id: demoFeed + ":fr",
      name: "Франция",
      city: "Париж",
      flag: "fr",
      protocol: "trojan",
      latency: 56,
    },
    {
      id: demoFeed + ":se",
      name: "Швеция",
      city: "Стокгольм",
      flag: "se",
      protocol: "shadowsocks",
      latency: 61,
    },
  ],
  subscriptions: [
    {
      id: demoFeed,
      name: "RestVPN Demo",
      updated: Math.floor(Date.now() / 1000),
      count: 5,
    },
  ],
};

let settings: Environment = {
  demo: true,
  admin: false,
  autostart: false,
  minimized: false,
  recovering: false,
  active: null,
  port: 2080,
};
let mock: Catalog = empty;
let real: Catalog = empty;

function combined(): Catalog {
  return {
    servers: [...mock.servers, ...real.servers],
    subscriptions: [...real.subscriptions, ...mock.subscriptions],
  };
}

export async function initialize() {
  if (desktop) settings = await invoke<Environment>("environment");
  if (settings.demo) {
    mock = read("demo", firstRun);
    settings.autostart = read("demo-autostart", false);
    settings.minimized = read("demo-minimized", false);
  }
  if (desktop) real = await invoke<Catalog>("catalog");
  return { env: settings, catalog: combined() };
}

export function updateCatalog(data: Catalog) {
  real = data;
  return combined();
}

function saveMock(data: Catalog) {
  mock = data;
  save("demo", data);
  return combined();
}

function decode64(s: string) {
  const raw = atob(s.replaceAll("-", "+").replaceAll("_", "/"));
  return new TextDecoder().decode(Uint8Array.from(raw, (c) => c.charCodeAt(0)));
}

// Browser previews never send an entered URL or credentials to a remote service.
// Native imports, including the no-core preview, go through the full Rust parser.
function previewImport(raw: string): Catalog {
  const text = raw.trim();
  if (/^https?:\/\//i.test(text)) {
    const name = new URL(text).hostname;
    const id = "demo:" + crypto.randomUUID();
    const feed = { id, name, count: 2, updated: Math.floor(Date.now() / 1000) };
    const servers = firstRun.servers
      .slice(0, 2)
      .map((s, i) => ({
        ...s,
        name: name + " · " + (i + 1),
        id: id + ":" + i,
      }));
    return saveMock({
      servers: [...servers, ...mock.servers],
      subscriptions: [...mock.subscriptions, feed],
    });
  }
  const parse = (value: unknown): Partial<Server>[] => {
    if (Array.isArray(value)) return value.flatMap(parse);
    if (value && typeof value === "object") {
      const row = value as Record<string, unknown>;
      const nested =
        row.outbounds ?? row.servers ?? row.links ?? row.urls ?? row.uri;
      if (nested) return parse(nested);
      return [
        {
          name: String(
            row.tag || row.ps || row.name || row.server || row.add || "",
          ),
          protocol: String(row.type || (row.add && "vmess")),
        },
      ];
    }
    const s = String(value).trim();
    if (!s || s.startsWith("#")) return [];
    if (/^[[{"]/.test(s)) return parse(JSON.parse(s));
    if (s.includes("\n")) return s.split(/\r?\n/).flatMap(parse);
    if (!s.includes("://")) return [];
    const [scheme, rest] = s.split("://");
    if (scheme === "vmess" && !rest.includes("@"))
      return parse(JSON.parse(decode64(rest.split("#")[0])));
    const url = new URL(
      scheme === "ss" && !rest.includes("@")
        ? "ss://" + decode64(rest.split("#")[0])
        : s,
    );
    return [
      {
        name: decodeURIComponent(s.split("#")[1] || url.hostname),
        protocol:
          scheme === "hy2"
            ? "hysteria2"
            : scheme === "ss"
              ? "shadowsocks"
              : scheme,
        reality: url.searchParams.get("security") === "reality",
      },
    ];
  };
  try {
    const items = parse(
      !text.includes("://") && !/^[[{"]/.test(text) ? decode64(text) : text,
    );
    const servers = items
      .filter(
        (s) =>
          s.protocol &&
          s.name &&
          [
            "vless",
            "vmess",
            "hysteria2",
            "tuic",
            "trojan",
            "shadowsocks",
          ].includes(s.protocol),
      )
      .map((s) => ({
        id: "demo:" + crypto.randomUUID(),
        name: s.name!,
        protocol: s.protocol!,
        reality: s.reality,
      }));
    if (servers.length)
      return saveMock({ ...mock, servers: [...servers, ...mock.servers] });
  } catch {
    /* Replace browser errors that could include credentials. */
  }
  throw new Error("Не удалось распознать ссылки серверов");
}

export async function importServers(text?: string) {
  if (desktop)
    return updateCatalog(
      await invoke("import_servers", { text: text ?? null }),
    );
  if (text === undefined) {
    try {
      text = await navigator.clipboard.readText();
    } catch {
      throw new Error("Нет доступа к буферу. Вставьте ссылку вручную.");
    }
  }
  return previewImport(text);
}

export async function removeItem(id: string, subscription: boolean) {
  if (!id.startsWith("demo:"))
    return updateCatalog(await invoke("remove_item", { id, subscription }));
  const servers = mock.servers.filter((s) =>
    subscription ? !s.id.startsWith(id + ":") : s.id !== id,
  );
  const subscriptions = mock.subscriptions
    .filter((f) => f.id !== id)
    .map((f) => ({
      ...f,
      count: servers.filter((s) => s.id.startsWith(f.id + ":")).length,
    }));
  return saveMock({ servers, subscriptions });
}

export async function refresh(id: string) {
  if (!id.startsWith("demo:"))
    return updateCatalog(await invoke("refresh_subscription", { id }));
  await wait(550);
  const servers =
    id === demoFeed
      ? [
          ...firstRun.servers,
          ...mock.servers.filter((s) => !s.id.startsWith(id + ":")),
        ]
      : mock.servers;
  return saveMock({
    servers,
    subscriptions: mock.subscriptions.map((f) =>
      f.id === id
        ? {
            ...f,
            count: servers.filter((s) => s.id.startsWith(id + ":")).length,
            updated: Math.floor(Date.now() / 1000),
          }
        : f,
    ),
  });
}

export async function pingAll(http: boolean): Promise<Probe[]> {
  if (!settings.demo) return invoke("probe", { http, id: null });
  await wait(650);
  return combined()
    .servers.map((s) => ({
      id: s.id,
      ms: s.unsupported ? null :
        (s.latency ?? 20 + Math.floor(Math.random() * 60)) +
        Math.floor(Math.random() * 13) -
        6 +
        (http ? 29 : 0),
    }))
    .sort((a, b) => (a.ms ?? Infinity) - (b.ms ?? Infinity));
}
export async function pingOne(id: string, http: boolean) {
  const [probe] = await invoke<Probe[]>("probe", { id, http });
  return probe;
}

export async function start(id: string, mode: Mode, alternatives: string[]) {
  if (settings.demo) {
    await wait(800);
    return id;
  }
  return invoke<string>("connect", { id, alternatives, mode });
}
export async function stop() {
  if (settings.demo) return wait(320);
  await invoke("disconnect");
}
export async function setAutostart(enabled: boolean, minimized: boolean) {
  if (settings.demo) {
    save("demo-autostart", enabled);
    save("demo-minimized", minimized);
  } else await invoke("set_autostart", { enabled, minimized });
}
export const syncTray = (active: boolean, busy: boolean) =>
  invoke("sync_tray", { active, busy });
export const showMain = () => invoke("show_main");
export function systemButton(action: "minimize" | "close") {
  return getCurrentWindow()[action]();
}
export const publicIp = () => invoke<string>("current_ip");
export const connectionState = () => invoke<Environment>("environment");
export const elevate = () => invoke("elevate");
