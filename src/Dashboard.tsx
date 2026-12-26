import { useEffect, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  ChevronDown,
  Copy,
  Globe2,
  LoaderCircle,
  Network,
  Power,
  Route,
  Signal,
  Split,
} from "lucide-react";
import type { Vpn } from "./useVpn";
import type { Server } from "./client";
import { localizePlace, t, type TKey } from "./i18n";

export const routes = {
  global: {
    name: "route.global.name",
    icon: Globe2,
    hint: "route.global.hint",
  },
  smart: {
    name: "route.smart.name",
    icon: Split,
    hint: "route.smart.hint",
  },
  proxy: {
    name: "route.proxy.name",
    icon: Network,
    hint: "route.proxy.hint",
  },
} satisfies Record<string, { name: TKey; hint: TKey; icon: unknown }>;
const protocolNames: Record<string, string> = {
  vless: "VLESS",
  vmess: "VMess",
  hysteria2: "Hysteria 2",
  tuic: "TUIC",
  trojan: "Trojan",
  shadowsocks: "Shadowsocks",
};
export function protocol(s: Server) {
  if (s.unsupported) return t("servers.unsupported");
  return (
    (protocolNames[s.protocol] ?? s.protocol) +
    (s.reality ? " Reality" : "") +
    (s.insecure ? " · " + t("protocol.noTls") : "")
  );
}

const FLAG_EMOJI = /[\u{1F1E6}-\u{1F1FF}]{2}/gu;
const SUBDIVISION_FLAG = /\u{1F3F4}[\u{E0060}-\u{E007F}]+/gu;
const DECOR_SYMBOLS = /[\u2605\u2606\u2B50\u26A1\u2726\u2727\u2728\u2705\u2714\u2716\u274C\u2794\u25B6\u25BA]/gu;

const flagFiles = import.meta.glob(
  "/node_modules/flag-icons/flags/4x3/??.svg",
  { eager: true, query: "?url", import: "default" },
) as Record<string, string>;
const FLAG_URLS: Record<string, string> = {};
for (const [file, url] of Object.entries(flagFiles)) {
  const code = file.split("/").pop()?.replace(".svg", "").toUpperCase();
  if (code) FLAG_URLS[code] = url;
}

function stripName(name?: string) {
  if (!name) return "";
  return name
    .replace(FLAG_EMOJI, " ")
    .replace(SUBDIVISION_FLAG, " ")
    .replace(/\p{Extended_Pictographic}/gu, " ")
    .replace(DECOR_SYMBOLS, " ")
    .replace(/[\uFE0E\uFE0F\u200D]/g, "")
    .replace(/\s+/g, " ")
    .replace(/^[\s·\-–—|]+|[\s·\-–—|]+$/g, "")
    .trim();
}

export function cleanServerName(name?: string) {
  return localizePlace(stripName(name)) || t("common.server");
}

function regionalCode(value?: string) {
  if (!value) return undefined;
  const match = value.match(/[\u{1F1E6}-\u{1F1FF}]{2}/u);
  if (!match) return undefined;
  return [...match[0]]
    .map((ch) => String.fromCharCode((ch.codePointAt(0) ?? 0x1f1e6) - 0x1f1e6 + 65))
    .join("");
}

const CITY_CODES: [string, string][] = [
  ["амстердам", "NL"],
  ["amsterdam", "NL"],
  ["франкфурт", "DE"],
  ["frankfurt", "DE"],
  ["хельсинки", "FI"],
  ["helsinki", "FI"],
  ["париж", "FR"],
  ["paris", "FR"],
  ["стокгольм", "SE"],
  ["stockholm", "SE"],
  ["лондон", "GB"],
  ["london", "GB"],
  ["нью-йорк", "US"],
  ["new york", "US"],
  ["варшава", "PL"],
  ["warsaw", "PL"],
  ["токио", "JP"],
  ["tokyo", "JP"],
  ["сингапур", "SG"],
  ["singapore", "SG"],
];

let regionNames: [string, string][] | undefined;
function regionLookup() {
  if (regionNames) return regionNames;
  const entries: [string, string][] = [];
  if (typeof Intl.DisplayNames === "function") {
    for (const locale of ["ru", "en"]) {
      const names = new Intl.DisplayNames([locale], {
        type: "region",
        fallback: "none",
      });
      for (let a = 65; a <= 90; a++) {
        for (let b = 65; b <= 90; b++) {
          const code = String.fromCharCode(a, b);
          try {
            const label = names.of(code);
            if (
              label &&
              label.toLowerCase() !== code.toLowerCase() &&
              label.length >= 3
            ) {
              entries.push([
                label.toLowerCase().replace(/ё/g, "е").trim(),
                code,
              ]);
            }
          } catch {
            /* unsupported region code */
          }
        }
      }
    }
  }
  regionNames = entries.sort((x, y) => y[0].length - x[0].length);
  return regionNames;
}

export function countryCode(server?: Server) {
  if (!server) return "VPN";
  const rawFlag = server.flag?.trim();
  if (rawFlag && /^[a-z]{2}$/i.test(rawFlag)) return rawFlag.toUpperCase();
  const flagEmoji = regionalCode(rawFlag);
  if (flagEmoji) return flagEmoji;
  const nameEmoji = regionalCode(server.name);
  if (nameEmoji) return nameEmoji;
  const haystack = stripName([server.name, server.city].filter(Boolean).join(" "))
    .toLowerCase()
    .replace(/ё/g, "е");
  for (const [city, code] of CITY_CODES) {
    if (haystack.includes(city)) return code;
  }
  for (const [label, code] of regionLookup()) {
    if (haystack.includes(label)) return code;
  }
  const words = haystack.match(/[a-zа-я0-9]+/g) ?? [];
  const letters = words.join("");
  if (letters.length >= 2) return letters.slice(0, 2).toUpperCase();
  return "VPN";
}

export function Flag({ server }: { server?: Server }) {
  if (!server) {
    return (
      <span className="flag-badge flag-empty" aria-hidden="true">
        <Globe2 size={16} strokeWidth={1.9} />
      </span>
    );
  }
  const code = countryCode(server);
  const flag = FLAG_URLS[code];
  return (
    <span className="flag-badge" aria-hidden="true" title={code}>
      {flag ? (
        <img className="flag-icon" src={flag} alt="" draggable={false} />
      ) : (
        <span className="flag-code">{code}</span>
      )}
    </span>
  );
}

function Elapsed({ since }: { since: number }) {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  const t = Math.max(0, Math.floor((now - since) / 1000));
  return (
    <span className="tabular-nums">
      {[Math.floor(t / 3600), Math.floor(t / 60) % 60, t % 60]
        .map((n) => String(n).padStart(2, "0"))
        .join(":")}
    </span>
  );
}

function smoothLine(points: [number, number][]) {
  return points
    .map(([x, y], i) => {
      if (i === 0) return `M${x.toFixed(2)},${y.toFixed(2)}`;
      const [px, py] = points[i - 1];
      const cx = ((px + x) / 2).toFixed(2);
      return ` C${cx},${py.toFixed(2)} ${cx},${y.toFixed(2)} ${x.toFixed(2)},${y.toFixed(2)}`;
    })
    .join("");
}

function Sparkline({ points, id }: { points: [number, number][]; id: string }) {
  const line = smoothLine(points);
  const last = points[points.length - 1] ?? [54, 24];
  const first = points[0] ?? [0, 24];
  const area = `${line} L${last[0].toFixed(2)},28 L${first[0].toFixed(2)},28 Z`;
  return (
    <svg
      viewBox="0 0 54 28"
      preserveAspectRatio="none"
      className="graph"
      aria-hidden
    >
      <defs>
        <linearGradient id={id} x2="0" y2="1">
          <stop stopColor="currentColor" stopOpacity=".3" />
          <stop offset="1" stopColor="currentColor" stopOpacity="0" />
        </linearGradient>
      </defs>
      <path fill={"url(#" + id + ")"} d={area} />
      <path
        stroke="currentColor"
        strokeWidth="1.35"
        d={line}
        fill="none"
        strokeLinecap="round"
        strokeLinejoin="round"
        vectorEffect="non-scaling-stroke"
      />
    </svg>
  );
}

function Stat({
  download,
  history,
}: {
  download?: boolean;
  history: number[];
}) {
  const values = history.length ? history : [0, 0];
  const mbits = (values.at(-1) ?? 0) / 125000;
  const max = Math.max(1, ...values);
  const step = 54 / Math.max(1, values.length - 1);
  const points: [number, number][] = values.map((v, i) => [
    i * step,
    24 - (v / max) * 22,
  ]);
  const id = download ? "down" : "up";
  return (
    <div className={"stat glass " + id}>
      <div className="stat-head">
        {download ? (
          <ArrowDown size={14} strokeWidth={2.4} />
        ) : (
          <ArrowUp size={14} strokeWidth={2.4} />
        )}
        <span>{download ? t("dash.download") : t("dash.upload")}</span>
      </div>
      <div className="stat-value">
        <strong className="tabular-nums">
          {mbits.toFixed(mbits >= 100 ? 0 : 1)}
        </strong>
        <span>{t("dash.mbps")}</span>
      </div>
      <Sparkline points={points} id={id} />
    </div>
  );
}

export function Dashboard({
  vpn,
  choose,
  route,
  toggle,
}: {
  vpn: Vpn;
  choose: () => void;
  route: () => void;
  toggle: () => void;
}) {
  const { status, on, server, mode, since, ip, speeds } = vpn;
  const ms = server && vpn.latency(server);
  const title = {
    on: t("dash.status.on"),
    off: t("dash.status.off"),
    connecting: t("dash.status.connecting"),
    recovering: t("dash.status.recovering"),
    stopping: t("dash.status.stopping"),
  }[status];
  const ModeIcon =
    mode.routing === "smart"
      ? Split
      : mode.routing === "proxy"
        ? Network
        : Route;
  const pendingPower = vpn.busy === "power";
  async function copyIp() {
    if (!ip.includes(".") && !ip.includes(":")) return;
    try {
      await navigator.clipboard.writeText(ip);
      vpn.notify(t("dash.ipCopied"));
    } catch {
      vpn.notify(ip);
    }
  }
  return (
    <section className={"home " + status}>
      <div className="hero glass">
        <div className="hero-top">
          <div className="hero-status">
            <h1 className="flex items-center gap-2.5" role="status">
              <i className="led" />
              {title}
            </h1>
            <div className="timer">
              {vpn.transition ? (
                t("dash.wait")
              ) : on ? (
                <Elapsed since={since} />
              ) : (
                t("dash.pressToConnect")
              )}
            </div>
          </div>
          <button
            className="hero-action"
            onClick={toggle}
            disabled={!!vpn.busy}
            aria-label={on ? t("dash.disconnectAria") : t("dash.connectAria")}
          >
            {pendingPower ? (
              <LoaderCircle className="animate-spin" size={15} />
            ) : (
              <Power aria-hidden size={15} strokeWidth={2.4} />
            )}
            {on ? t("dash.disconnect") : t("dash.connect")}
          </button>
        </div>
        <div className="hero-bottom">
          <button className="hero-meta" onClick={copyIp} title={ip}>
            <span className="meta-label">
              {mode.routing === "proxy" && on ? t("dash.ipProxy") : "IP"}
            </span>
            <span className="mono ip-value truncate select-text">{ip}</span>
            <Copy size={13} />
          </button>
          <i className="hero-sep" />
          <button
            className="hero-meta hero-ping"
            onClick={vpn.test}
            disabled={!server || !!vpn.busy}
            title={t("dash.checkPing")}
          >
            <Signal size={15} strokeWidth={2.4} />
            <span className="mono">
              {vpn.busy === "ping"
                ? "…"
                : ms
                  ? ms + " " + t("common.ms")
                  : "— " + t("common.ms")}
            </span>
          </button>
        </div>
      </div>
      <div className="stats">
        <Stat download history={speeds.map((s) => s.download)} />
        <Stat history={speeds.map((s) => s.upload)} />
      </div>
      <div className="select-list">
        <button
          className="glass select-row"
          onClick={choose}
          disabled={!!vpn.busy}
        >
          <Flag server={server} />
          <span className="min-w-0 flex-1 text-left">
            <span className="row-title block truncate">
              {server ? cleanServerName(server.name) : t("dash.addServer")}
            </span>
            <span className="sub block truncate">
              {server
                ? [localizePlace(server.city), protocol(server)]
                    .filter(Boolean)
                    .join(" · ")
                : t("dash.linkOrSub")}
            </span>
          </span>
          {vpn.auto && server && <span className="auto">{t("dash.autoBadge")}</span>}
          <ChevronDown size={17} className="muted chevron" />
        </button>
        <button
          className="glass select-row"
          onClick={route}
          disabled={!!vpn.busy}
        >
          <span className="route-icon">
            <ModeIcon size={19} strokeWidth={1.9} />
          </span>
          <span className="min-w-0 flex-1 text-left">
            <span className="row-title block truncate">
              {t(routes[mode.routing].name)}
            </span>
            <span className="sub block truncate">
              {mode.routing === "proxy"
                ? "127.0.0.1:" + vpn.env?.port
                : mode.tun
                  ? t("dash.routeTun")
                  : t("settings.modeProxy")}
            </span>
          </span>
          <ChevronDown size={17} className="muted chevron" />
        </button>
      </div>
    </section>
  );
}
