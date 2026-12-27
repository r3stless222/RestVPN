import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import * as api from "./client";
import type {
  Catalog,
  Environment,
  Mode,
  Probe,
  Server,
  Speed,
} from "./client";
import { localizeError, localizePlace, t } from "./i18n";

type Status = "off" | "connecting" | "on" | "recovering" | "stopping";
export type SortOrder = "ping" | "source";
type Log = { at: number; text: string | (() => string) };
const mockSpeeds: Speed[] = Array.from({ length: 28 }, (_, i) => ({
  download: (25 + 12 * Math.sin(i * 0.66) + Math.random() * 19) * 125000,
  upload: (5 + 3 * Math.sin(i * 1.1) + Math.random() * 4) * 125000,
}));

export function useVpn() {
  const [env, setEnv] = useState<Environment>();
  const [data, setData] = useState<Catalog>(api.empty);
  const [picked, setPicked] = useState("");
  const [active, setActive] = useState<Server>();
  const [status, setStatus] = useState<Status>("off");
  const [since, setSince] = useState(0);
  const [auto, setAuto] = useState(true);
  const [mode, setMode] = useState<Mode>({ routing: "global", tun: false });
  const [sortOrder, setSortOrderState] = useState<SortOrder>(() =>
    api.read<SortOrder>("sort-order", "ping") === "source" ? "source" : "ping",
  );
  const [http, setHttp] = useState(false);
  const [ping, setPing] = useState<Record<string, number | null>>({});
  const [ip, setIp] = useState("—");
  const [speeds, setSpeeds] = useState<Speed[]>([]);
  const [logs, setLogs] = useState<Log[]>([]);
  const [busy, setBusy] = useState("");
  const [toast, setToast] = useState("");
  const [loadError, setLoadError] = useState("");
  const timeout = useRef<number>(0);
  const operation = useRef(false);
  const retired = useRef<string>("");

  const log = useCallback((text: Log["text"]) => {
    const line = { at: Date.now(), text };
    setLogs((prev) => [...prev.slice(-249), line]);
  }, []);
  const notify = useCallback((text: string) => {
    window.clearTimeout(timeout.current);
    setToast(text);
    timeout.current = window.setTimeout(() => setToast(""), 3400);
  }, []);
  const sample = useCallback(
    (s: Speed) => setSpeeds((h) => [...h.slice(-27), s]),
    [],
  );
  const setSortOrder = useCallback((order: SortOrder) => {
    const next: SortOrder = order === "source" ? "source" : "ping";
    setSortOrderState(next);
    api.save("sort-order", next);
  }, []);
  const reset = useCallback(() => {
    setStatus("off");
    setActive(undefined);
    setSince(0);
    setSpeeds([]);
  }, []);

  useEffect(() => {
    let live = true;
    const unlisten = api.desktop
      ? [
          listen<string>("core-log", (e) => log(() => localizeError(e.payload))),
          listen<Speed>("core-speed", (e) => sample(e.payload)),
          listen<Catalog>("catalog-changed", (e) => {
            setData(api.updateCatalog(e.payload));
            log(() => t("log.autoUpdated"));
          }),
          listen("core-recovering", () => {
            setStatus((s) => s === "on" ? "recovering" : s);
            setIp("—");
            setSpeeds([]);
            log(() => t("log.recovering"));
          }),
          listen("core-restored", () => {
            setStatus((s) => s === "recovering" ? "on" : s);
            setSince(Date.now());
            log(() => t("log.restored"));
          }),
          listen("core-exit", () => {
            reset();
            notify(t("log.coreExited"));
            log(() => t("log.connectionLost"));
          }),
        ]
      : [];
    api
      .initialize()
      .then(({ env, catalog }) => {
        if (!live) return;
        setEnv(env);
        setData(catalog);
        const demoSession = env.demo && api.read("demo-connected", true);
        const prefix = env.demo ? "demo-" : "";
        const id = env.active ?? api.read(prefix + "server", "");
        setPicked(id);
        setAuto(api.read(prefix + "auto", true));
        setMode(
          api.read<Mode>(prefix + "mode", { routing: "global", tun: false }),
        );
        setHttp(api.read(prefix + "http", false));
        const current =
          catalog.servers.find((s) => s.id === id && !s.unsupported) ??
          (env.active
            ? { id, name: t("log.serverRemovedName"), protocol: "" }
            : catalog.servers.find(s=>!s.unsupported));
        if ((demoSession || env.active) && current) {
          setActive(current);
          setSince(Date.now() - (env.demo ? 867000 : 0));
          setStatus(env.recovering ? "recovering" : "on");
          if (env.demo) setSpeeds(mockSpeeds);
        }
        log(() => (env.demo ? t("log.demoMode") : t("log.coreFound")));
        if (demoSession && current)
          log(() =>
            t("log.demoConnected", {
              name: localizePlace(current.name) ?? current.name,
            }),
          );
      })
      .catch((e) => {
        if (live) setLoadError(String(e));
      });
    return () => {
      live = false;
      unlisten.forEach((p) => void p.then((stop) => stop()));
    };
  }, [log, notify, reset, sample]);

  const recovering = status === "recovering";
  // During recovery the power button must still cancel the active session.
  const on = status === "on" || recovering;
  const transition = status === "connecting" || status === "stopping" || recovering;
  useEffect(() => {
    if (api.desktop && env) {
      void api.syncTray(on, !!busy || (transition && !recovering));
    }
  }, [env, on, busy, transition, recovering]);
  const latency = (s: Server) => (s.id in ping ? ping[s.id] : s.latency);
  const byLatency = [...data.servers].sort(
    (a, b) => (latency(a) ?? Infinity) - (latency(b) ?? Infinity),
  );
  const servers =
    sortOrder === "source" ? [...data.servers] : byLatency;
  const server = active
    ? data.servers.find((s) => s.id === active.id) ?? active
    : byLatency.find((s) => s.id === picked && !s.unsupported) ?? byLatency.find(s=>!s.unsupported);
  const prefix = env?.demo ? "demo-" : "";
  useEffect(() => {
    if (!on || !active) {
      retired.current = "";
      return;
    }
    if (
      busy ||
      retired.current === active.id ||
      data.servers.some((s) => s.id === active.id)
    )
      return;
    // A provider can rotate a profile while its previous configuration is active.
    // Never attribute that session to the first item of the new list.
    retired.current = active.id;
    void run("retired", async () => {
      await disconnect();
      notify(t("log.activeRemoved"));
    });
  }, [active, data, on, busy]);

  useEffect(() => {
    if (
      !env ||
      env.demo ||
      !server ||
      auto ||
      server.id in ping ||
      transition ||
      busy
    )
      return;
    let live = true;
    api
      .pingOne(server.id, http)
      .then(({ id, ms }) => {
        if (live) setPing((prev) => ({ ...prev, [id]: ms }));
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [env, server?.id, auto, ping, transition, busy, http]);

  useEffect(() => {
    if (!env?.demo || !on) return;
    const timer = setInterval(
      () =>
        log(() =>
          t("log.demoActive", {
            name: localizePlace(active?.name) ?? active?.name ?? "—",
          }),
        ),
      15000,
    );
    return () => clearInterval(timer);
  }, [env?.demo, on, active, log]);

  useEffect(() => {
    if (!env || transition) return;
    if (env.demo) {
      const n = [...(active?.id || "")].reduce(
        (n, c) => n + c.charCodeAt(0),
        0,
      );
      setIp(on ? "203.0.113." + ((n % 250) + 1) : "192.0.2.18");
      if (!on) return;
      const timer = window.setInterval(() => {
        sample({
          download: (18 + Math.random() * 34) * 125000,
          upload: (3 + Math.random() * 9) * 125000,
        });
      }, 1100);
      return () => window.clearInterval(timer);
    }
    let live = true;
    setIp("…");
    api
      .publicIp()
      .then((value) => {
        if (live) setIp(value);
      })
      .catch(() => {
        if (live) setIp("—");
      });
    return () => {
      live = false;
    };
  }, [env?.demo, transition, on, active, sample]);

  async function run(key: string, task: () => Promise<void>) {
    if (operation.current) return false;
    operation.current = true;
    setBusy(key);
    try {
      await task();
      return true;
    } catch (e) {
      const raw = e instanceof Error ? e.message : String(e);
      notify(localizeError(raw));
      log(() => t("log.error", { message: localizeError(raw) }));
      return false;
    } finally {
      operation.current = false;
      setBusy("");
    }
  }

  function choose(s: Server) {
    setPicked(s.id);
    api.save(prefix + "server", s.id);
  }

  async function measure() {
    const probes: Probe[] = await api.pingAll(http);
    setPing(Object.fromEntries(probes.map((p) => [p.id, p.ms])));
    const best = probes.find((p) => p.ms !== null);
    const winner = servers.find((s) => s.id === best?.id);
    const proto = http ? "HTTP" : "TCP";
    const name = winner?.name ?? "—";
    const ms = best?.ms;
    log(() =>
      best
        ? t("log.pingOk", {
            proto,
            name: localizePlace(name) ?? name,
            ms: ms ?? "—",
          })
        : t("log.pingNoReply"),
    );
    if (!best) notify(t("notify.pingNoReply"));
    return probes.filter((p) => p.ms !== null).map((p) => p.id);
  }

  async function disconnect() {
    setStatus("stopping");
    try {
      await api.stop();
    } catch (e) {
      const state = await api.connectionState();
      if (state?.active) setStatus(state.recovering ? "recovering" : "on");
      else reset();
      throw e;
    }
    reset();
    if (env?.demo) api.save("demo-connected", false);
    log(() => t("log.connectionClosed"));
  }
  async function connect(s: Server, options: Mode, fastest: boolean) {
    setStatus("connecting");
    try {
      const ranked = fastest ? await measure() : [];
      const selected = await api.start(ranked[0] ?? s.id, options, ranked.slice(1, 5));
      const next = servers.find((item) => item.id === selected) ?? s;
      choose(next);
      setActive(next);
      setSince(Date.now());
      setStatus("on");
      if (env?.demo) {
        api.save("demo-connected", true);
        setSpeeds(mockSpeeds);
      }
      log(
        () =>
          (env?.demo ? t("log.demoPrefix") : "") +
          (localizePlace(next.name) ?? next.name) +
          " · " +
          (options.routing === "proxy"
            ? t("log.modeProxy")
            : options.tun
              ? "TUN"
              : t("log.modeSystemProxy")),
      );
    } catch (e) {
      reset();
      throw e;
    }
  }
  function toggle() {
    return run("power", async () => {
      if (on) await disconnect();
      else if (server) await connect(server, mode, auto);
    });
  }
  function configure(options: Mode) {
    return run("mode", async () => {
      const reconnect = on && (options.tun || mode.tun || options.routing !== mode.routing);
      if (reconnect) await disconnect();
      setMode(options);
      api.save(prefix + "mode", options);
      if (reconnect && server) await connect(server, options, false);
    });
  }
  function select(s?: Server) {
    return run("select", async () => {
      if (!s && server && on) {
        setAuto(true);
        api.save(prefix + "auto", true);
        await disconnect();
        await connect(server, mode, true);
        return;
      }
      const best = s ? s.id : (await measure())[0];
      const next = servers.find((item) => item.id === best) ?? server;
      setAuto(!s);
      api.save(prefix + "auto", !s);
      if (!next) return;
      if (on && next.id !== active?.id) {
        await disconnect();
        await connect(next, mode, false);
      } else choose(next);
    });
  }
  function test() {
    return run("ping", async () => {
      const [id] = await measure();
      const best = servers.find((item) => item.id === id);
      if (best) {
        if (!on && auto) choose(best);
        notify(
          t("notify.fastest", {
            name: localizePlace(best.name) ?? best.name,
          }),
        );
      }
    });
  }
  async function replace(data: Catalog) {
    setData(data);
    if (active && !data.servers.some((s) => s.id === active.id)) {
      await disconnect();
      notify(t("log.activeRemoved"));
    }
  }
  function add(text?: string) {
    return run("import", async () => {
      const next = await api.importServers(text);
      await replace(next);
      const msg =
        env?.demo &&
        !api.desktop &&
        next.subscriptions.length > data.subscriptions.length
          ? t("notify.demoSubAdded")
          : t("notify.importDone");
      log(msg);
      notify(msg);
    });
  }
  function remove(id: string, subscription: boolean) {
    return run("remove", async () => {
      await replace(await api.removeItem(id, subscription));
      log(() => t(subscription ? "log.subDeleted" : "log.serverDeleted"));
    });
  }
  function refresh(id: string) {
    return run(id, async () => {
      await replace(await api.refresh(id));
      log(() => t("log.subUpdated"));
      notify(t("log.subUpdated"));
    });
  }
  function changeHttp(value: boolean) {
    setHttp(value);
    setPing({});
    api.save(prefix + "http", value);
  }
  function autostart(enabled: boolean, minimized: boolean) {
    return run("startup", async () => {
      if (!env) return;
      await api.setAutostart(enabled, minimized);
      setEnv({ ...env, autostart: enabled, minimized });
      if (env.demo) notify(t("notify.demoAutostart"));
    });
  }
  function elevate() {
    return run("admin", async () => {
      if (on) await disconnect();
      api.save("mode", {
        ...mode,
        routing: mode.routing === "proxy" ? "global" : mode.routing,
        tun: true,
      });
      try {
        await api.elevate();
      } catch (e) {
        api.save("mode", mode);
        throw e;
      }
    });
  }
  return {
    env,
    on,
    status,
    transition,
    server,
    servers,
    sortOrder,
    setSortOrder,
    latency,
    subscriptions: data.subscriptions,
    ip,
    auto,
    http,
    since,
    speeds,
    mode,
    logs,
    busy,
    toast,
    loadError,
    notify,
    select,
    toggle,
    configure,
    test,
    add,
    remove,
    refresh,
    changeHttp,
    autostart,
    elevate,
    clearLogs: () => setLogs([]),
  };
}

export type Vpn = ReturnType<typeof useVpn>;
