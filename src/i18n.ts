import { useSyncExternalStore } from "react";

export type Lang = "ru" | "en";

const STORAGE_KEY = "restvpn.lang";

const ru = {
  "common.server": "Сервер",
  "common.ms": "мс",
  "common.demo": "Деморежим",
  "common.deleteNamed": "Удалить {name}",

  "tab.home": "Главная",
  "tab.servers": "Серверы",
  "tab.settings": "Настройки",

  "sort.label": "Сортировка",
  "sort.aria": "Сортировка серверов",
  "sort.ping": "По пингу",
  "sort.source": "Как в ссылке",

  "sheet.close": "Закрыть диалог",

  "servers.auto": "Автовыбор",
  "servers.autoHint": "Минимальная задержка",
  "servers.title": "Серверы",
  "provider.site": "Сайт",
  "provider.support": "Поддержка",
  "provider.until": "До",
  "provider.error": "Не удалось открыть ссылку",
  "servers.search": "Страна, город или протокол",
  "servers.unsupported": "Профиль не поддерживается ядром",
  "servers.noMatch": "Серверы не найдены",
  "servers.fromClipboard": "Из буфера",
  "servers.addUrl": "Добавить URL",
  "servers.subscriptions": "Подписки",
  "servers.hwidTitle":
    "При загрузке HTTPS-подписок RestVPN передаёт отдельный HWID для каждого домена",
  "servers.hwidPrefix": "HWID для HTTPS · ",
  "servers.autorefresh": "Автообновление 6 ч",
  "servers.subMeta": "Серверов {count} · {date}",
  "servers.refresh": "Обновить",
  "servers.addSubscription": "Добавить подписку",
  "servers.titleCount": "Серверы · {count}",
  "servers.pingBusy": "Проверка…",
  "servers.pingAll": "Пинг всех",
  "servers.empty": "Вставьте ссылку на сервер или подписку",

  "journal.empty": "Журнал пуст",

  "settings.title": "Настройки",
  "settings.mode": "Режим работы",
  "settings.modeProxy": "Системный прокси",
  "settings.modeTun": "TUN",
  "settings.hintProxy":
    "Выбран локальный прокси. Смена режима вернёт глобальную маршрутизацию.",
  "settings.hintTun": "Весь трафик ПК. Нужны права администратора.",
  "settings.hintSystem": "Трафик приложений, использующих прокси Windows.",
  "settings.language": "Язык",
  "settings.autostart": "Запускать вместе с Windows",
  "settings.minimized": "Запускать в трее",
  "settings.pingCheck": "Проверка пинга",
  "settings.coreLogs": "Логи ядра",
  "settings.clear": "Очистить",
  "settings.clearLogs": "Очистить журнал",

  "import.title": "Добавить серверы",
  "import.desktopHint":
    "Вставьте HTTP(S)-ссылку подписки, URI серверов, JSON или Base64.",
  "import.browserHint":
    "В браузере URL создаёт демоподписку. Для загрузки используйте приложение Windows.",
  "import.aria": "Ссылка на подписку или сервер",
  "import.placeholder": "https://… или vless://…",
  "import.busy": "Импорт…",
  "import.submit": "Добавить",

  "window.open": "Открыть",
  "window.restore": "Развернуть",
  "window.minimize": "Свернуть",
  "window.close": "Свернуть в трей",
  "window.controlError": "Не удалось управлять окном",
  "window.demoTooltip": "Деморежим. Трафик не перенаправляется.",

  "demo.title": "Деморежим",
  "demo.p1":
    "Соединение, IP, пинг и скорость имитируются. Трафик не перенаправляется, настройки Windows не меняются.",
  "demo.p2desktop":
    "Импорт ссылок и загрузка подписок работают. Для настоящего подключения установите sing-box.exe и перезапустите RestVPN.",
  "demo.p2browser":
    "Для реального подключения откройте приложение Windows с установленным sing-box.",

  "select.title": "Выбор сервера",
  "select.manage": "Управление серверами",

  "route.title": "Маршрутизация",
  "route.global.name": "Весь трафик",
  "route.global.hint": "Глобальный режим через VPN",
  "route.smart.name": "Умный обход",
  "route.smart.hint": "Домены и IP России напрямую, остальное через VPN",
  "route.proxy.name": "Только прокси",
  "route.proxy.hint":
    "HTTP и SOCKS5 на 127.0.0.1:2080 без изменений в Windows",

  "logs.title": "Логи ядра",

  "admin.title": "Права администратора",
  "admin.text":
    "Для TUN нужно перезапустить RestVPN с правами администратора. Текущее соединение будет закрыто.",
  "admin.restart": "Перезапустить",

  "remove.subTitle": "Удалить подписку?",
  "remove.serverTitle": "Удалить сервер?",
  "remove.subText": " и её серверы будут удалены.",
  "remove.serverText":
    " будет удалён из списка. Серверы подписки могут вернуться при обновлении.",
  "remove.cancel": "Отмена",
  "remove.confirm": "Удалить",

  "dash.status.on": "Подключено",
  "dash.status.off": "Отключено",
  "dash.status.connecting": "Подключение",
  "dash.status.recovering": "Восстановление",
  "dash.status.stopping": "Отключение",
  "dash.wait": "Подождите…",
  "dash.pressToConnect": "Нажмите для подключения",
  "dash.connect": "Подключить",
  "dash.disconnect": "Отключить",
  "dash.connectAria": "Подключиться",
  "dash.disconnectAria": "Отключиться",
  "dash.ipProxy": "IP прокси",
  "dash.checkPing": "Проверить задержку",
  "dash.addServer": "Добавить сервер",
  "dash.linkOrSub": "Ссылка или подписка",
  "dash.autoBadge": "Авто",
  "dash.routeTun": "TUN · весь трафик ПК",
  "dash.download": "Загрузка",
  "dash.upload": "Отдача",
  "dash.mbps": "Мбит/с",
  "dash.ipCopied": "IP-адрес скопирован",

  "protocol.noTls": "без проверки TLS",

  "log.autoUpdated": "Подписка обновлена автоматически",
  "log.recovering": "Ядро остановилось. Восстанавливаем соединение.",
  "log.restored": "VPN снова подключён",
  "log.coreExited": "Не удалось восстановить VPN. Проверьте журнал.",
  "log.connectionLost": "Соединение прервано",
  "log.serverRemovedName": "Сервер удалён",
  "log.demoMode": "Деморежим. Сетевые настройки Windows не меняются.",
  "log.coreFound": "Ядро sing-box найдено",
  "log.demoConnected": "Демо · {name} · соединение установлено",
  "log.activeRemoved": "Активный сервер удалён. Соединение закрыто.",
  "log.demoActive": "Демо · {name} · соединение активно",
  "log.error": "Ошибка · {message}",
  "log.pingOk": "{proto} · {name} · {ms} мс",
  "log.pingNoReply": "Серверы не ответили на проверку",
  "log.connectionClosed": "Соединение закрыто",
  "log.demoPrefix": "Демо · ",
  "log.modeProxy": "Локальный прокси",
  "log.modeSystemProxy": "Системный прокси",
  "log.subDeleted": "Подписка удалена",
  "log.serverDeleted": "Сервер удалён",
  "log.subUpdated": "Подписка обновлена",
  "notify.pingNoReply":
    "Нет ответа. Для UDP-сервера выберите подключение вручную.",
  "notify.fastest": "Самый быстрый сервер · {name}",
  "notify.demoSubAdded": "Добавлена демоподписка",
  "notify.importDone": "Импорт завершён",
  "notify.demoAutostart": "В деморежиме автозапуск Windows не меняется",
} as const;

export type TKey = keyof typeof ru;

const en: Record<TKey, string> = {
  "common.server": "Server",
  "common.ms": "ms",
  "common.demo": "Demo mode",
  "common.deleteNamed": "Delete {name}",

  "tab.home": "Home",
  "tab.servers": "Servers",
  "tab.settings": "Settings",

  "sort.label": "Sort",
  "sort.aria": "Sort servers",
  "sort.ping": "By ping",
  "sort.source": "Link order",

  "sheet.close": "Close dialog",

  "servers.auto": "Auto select",
  "servers.autoHint": "Lowest latency",
  "servers.title": "Servers",
  "provider.site": "Website",
  "provider.support": "Support",
  "provider.until": "Until",
  "provider.error": "Could not open link",
  "servers.search": "Country, city or protocol",
  "servers.unsupported": "Profile unsupported by core",
  "servers.noMatch": "No servers found",
  "servers.fromClipboard": "From clipboard",
  "servers.addUrl": "Add URL",
  "servers.subscriptions": "Subscriptions",
  "servers.hwidTitle":
    "When downloading HTTPS subscriptions, RestVPN sends a separate HWID for each domain",
  "servers.hwidPrefix": "HWID for HTTPS · ",
  "servers.autorefresh": "Auto-refresh every 6 h",
  "servers.subMeta": "Servers: {count} · {date}",
  "servers.refresh": "Refresh",
  "servers.addSubscription": "Add subscription",
  "servers.titleCount": "Servers · {count}",
  "servers.pingBusy": "Checking…",
  "servers.pingAll": "Ping all",
  "servers.empty": "Paste a server link or subscription",

  "journal.empty": "Journal is empty",

  "settings.title": "Settings",
  "settings.mode": "Operating mode",
  "settings.modeProxy": "System proxy",
  "settings.modeTun": "TUN",
  "settings.hintProxy":
    "Local proxy is selected. Changing the mode restores global routing.",
  "settings.hintTun": "All PC traffic. Administrator rights required.",
  "settings.hintSystem": "Traffic from apps that use the Windows proxy.",
  "settings.language": "Language",
  "settings.autostart": "Start with Windows",
  "settings.minimized": "Start in the system tray",
  "settings.pingCheck": "Ping check",
  "settings.coreLogs": "Core logs",
  "settings.clear": "Clear",
  "settings.clearLogs": "Clear journal",

  "import.title": "Add servers",
  "import.desktopHint":
    "Paste an HTTP(S) subscription link, server URIs, JSON, or Base64.",
  "import.browserHint":
    "In the browser a URL creates a demo subscription. Use the Windows app to download.",
  "import.aria": "Subscription or server link",
  "import.placeholder": "https://… or vless://…",
  "import.busy": "Importing…",
  "import.submit": "Add",

  "window.open": "Open",
  "window.restore": "Restore",
  "window.minimize": "Minimize",
  "window.close": "Minimize to tray",
  "window.controlError": "Could not control the window",
  "window.demoTooltip": "Demo mode. Traffic is not routed.",

  "demo.title": "Demo mode",
  "demo.p1":
    "Connection, IP, ping, and speed are simulated. Traffic is not routed and Windows settings are not changed.",
  "demo.p2desktop":
    "Link import and subscription downloads work. For a real connection, install sing-box.exe and restart RestVPN.",
  "demo.p2browser":
    "For a real connection, open the Windows app with sing-box installed.",

  "select.title": "Select server",
  "select.manage": "Manage servers",

  "route.title": "Routing",
  "route.global.name": "All traffic",
  "route.global.hint": "Global mode through VPN",
  "route.smart.name": "Smart bypass",
  "route.smart.hint":
    "Russian domains and IPs direct, everything else through VPN",
  "route.proxy.name": "Proxy only",
  "route.proxy.hint":
    "HTTP and SOCKS5 on 127.0.0.1:2080 without Windows changes",

  "logs.title": "Core logs",

  "admin.title": "Administrator rights",
  "admin.text":
    "TUN requires restarting RestVPN as administrator. The current connection will be closed.",
  "admin.restart": "Restart",

  "remove.subTitle": "Delete subscription?",
  "remove.serverTitle": "Delete server?",
  "remove.subText": " and its servers will be deleted.",
  "remove.serverText":
    " will be removed from the list. Subscription servers may come back on refresh.",
  "remove.cancel": "Cancel",
  "remove.confirm": "Delete",

  "dash.status.on": "Connected",
  "dash.status.off": "Disconnected",
  "dash.status.connecting": "Connecting",
  "dash.status.recovering": "Reconnecting",
  "dash.status.stopping": "Disconnecting",
  "dash.wait": "Please wait…",
  "dash.pressToConnect": "Click to connect",
  "dash.connect": "Connect",
  "dash.disconnect": "Disconnect",
  "dash.connectAria": "Connect",
  "dash.disconnectAria": "Disconnect",
  "dash.ipProxy": "Proxy IP",
  "dash.checkPing": "Check latency",
  "dash.addServer": "Add server",
  "dash.linkOrSub": "Link or subscription",
  "dash.autoBadge": "Auto",
  "dash.routeTun": "TUN · all PC traffic",
  "dash.download": "Download",
  "dash.upload": "Upload",
  "dash.mbps": "Mbps",
  "dash.ipCopied": "IP address copied",

  "protocol.noTls": "TLS verification off",

  "log.autoUpdated": "Subscription updated automatically",
  "log.recovering": "Core stopped. Restoring connection.",
  "log.restored": "VPN reconnected",
  "log.coreExited": "Could not restore VPN. Check the journal.",
  "log.connectionLost": "Connection interrupted",
  "log.serverRemovedName": "Server removed",
  "log.demoMode": "Demo mode. Windows network settings are not changed.",
  "log.coreFound": "sing-box core found",
  "log.demoConnected": "Demo · {name} · connection established",
  "log.activeRemoved": "Active server deleted. Connection closed.",
  "log.demoActive": "Demo · {name} · connection active",
  "log.error": "Error · {message}",
  "log.pingOk": "{proto} · {name} · {ms} ms",
  "log.pingNoReply": "Servers did not respond to the ping",
  "log.connectionClosed": "Connection closed",
  "log.demoPrefix": "Demo · ",
  "log.modeProxy": "Local proxy",
  "log.modeSystemProxy": "System proxy",
  "log.subDeleted": "Subscription deleted",
  "log.serverDeleted": "Server deleted",
  "log.subUpdated": "Subscription updated",
  "notify.pingNoReply": "No response. For a UDP server, connect manually.",
  "notify.fastest": "Fastest server · {name}",
  "notify.demoSubAdded": "Demo subscription added",
  "notify.importDone": "Import complete",
  "notify.demoAutostart": "Windows autostart is not changed in demo mode",
};

const dictionaries: Record<Lang, Record<TKey, string>> = { ru, en };

const listeners = new Set<() => void>();

function loadLang(): Lang {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    const saved = raw ? (JSON.parse(raw) as unknown) : null;
    return saved === "en" ? "en" : "ru";
  } catch {
    return "ru";
  }
}

let current: Lang = loadLang();

function applyDocumentLang(lang: Lang) {
  if (typeof document !== "undefined") document.documentElement.lang = lang;
}
applyDocumentLang(current);

export function getLang(): Lang {
  return current;
}

export function locale(lang: Lang = current) {
  return lang === "en" ? "en-US" : "ru-RU";
}

export function setLang(lang: Lang) {
  const next: Lang = lang === "en" ? "en" : "ru";
  if (next === current) return;
  current = next;
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  } catch {
    /* storage unavailable */
  }
  applyDocumentLang(next);
  listeners.forEach((listener) => listener());
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function useLang(): Lang {
  return useSyncExternalStore(subscribe, getLang, getLang);
}

export function t(key: TKey, params?: Record<string, string | number>): string {
  let text = dictionaries[current][key] ?? ru[key];
  if (params) {
    text = text.replace(/\{(\w+)\}/g, (match, name: string) => {
      const value = params[name];
      return value === undefined ? match : String(value);
    });
  }
  return text;
}

const PLACES: Record<string, string> = {
  нидерланды: "Netherlands",
  амстердам: "Amsterdam",
  германия: "Germany",
  франкфурт: "Frankfurt",
  финляндия: "Finland",
  хельсинки: "Helsinki",
  франция: "France",
  париж: "Paris",
  швеция: "Sweden",
  стокгольм: "Stockholm",
  великобритания: "United Kingdom",
  лондон: "London",
  польша: "Poland",
  варшава: "Warsaw",
  япония: "Japan",
  токио: "Tokyo",
  сингапур: "Singapore",
  "нью-йорк": "New York",
  россия: "Russia",
  москва: "Moscow",
  "санкт-петербург": "Saint Petersburg",
};

/** Translates the built-in demo place names when the UI language is English. */
export function localizePlace(value?: string): string | undefined {
  if (!value || current !== "en") return value;
  return PLACES[value.trim().toLowerCase()] ?? value;
}

const EXACT_ERRORS: Record<string, string> = {
  "Не удалось распознать ссылки серверов": "Could not parse server links",
  "Нет доступа к буферу. Вставьте ссылку вручную.":
    "Clipboard access denied. Paste the link manually.",
  "Несовместимые режимы маршрутизации и подключения":
    "Incompatible routing and connection modes",
  "Отсутствуют параметры подключения": "Connection parameters are missing",
  "Не удалось выделить порт управления sing-box":
    "Could not allocate the sing-box control port",
  "Не удалось создать клиент управления sing-box":
    "Could not create the sing-box control client",
  "Ошибка проверки sing-box": "sing-box check failed",
  "Ядро не запустилось. Проверьте параметры сервера и журнал":
    "The core failed to start. Check the server settings and journal.",
  "Ядро не ответило за 10 секунд. Проверьте поддержку Clash API":
    "The core did not respond within 10 seconds. Check Clash API support.",
  "Недоступен ввод sing-box": "sing-box input is unavailable",
  "Ядро не прочитало конфигурацию за 5 секунд":
    "The core did not read the configuration within 5 seconds",
  "Не удалось передать config.json в sing-box":
    "Could not pass config.json to sing-box",
  "Сначала отключите текущее соединение":
    "Disconnect the current connection first",
  "Сначала отключите соединение": "Disconnect first",
  "Для умного обхода нужны geoip-ru.srs и geosite-category-ru.srs":
    "Smart bypass requires geoip-ru.srs and geosite-category-ru.srs",
  "Ядро завершило работу при подключении": "Core exited while connecting",
  "Подключение отменено": "Connection cancelled",
  "RestVPN завершает работу": "RestVPN is shutting down",
  "sing-box отклонил обновление правил": "sing-box rejected the rule update",
  "Не удалось загрузить geoip-ru.srs": "Failed to download geoip-ru.srs",
  "Не удалось загрузить geosite-category-ru.srs": "Failed to download geosite-category-ru.srs",
  "Не удалось создать рабочую папку ядра":
    "Could not create the core working folder",
  "Не удалось остановить sing-box": "Could not stop sing-box",
  "Не удалось получить идентификатор Windows для HWID":
    "Could not get the Windows device ID for HWID",
  "Достигнут лимит устройств подписки. Освободите место в кабинете провайдера.":
    "Subscription device limit reached. Free a slot in your provider account.",
  "Провайдер не принял HWID. Проверьте HTTPS-ссылку подписки.":
    "The provider rejected the HWID. Check the HTTPS subscription link.",
  "RestVPN уже запущен": "RestVPN is already running",
  "Не удалось прочитать сохранённые серверы":
    "Could not read saved servers",
  "Хранилище недоступно": "Storage is unavailable",
  "Ошибка сохранения серверов": "Failed to save servers",
  "Сервер не найден": "Server not found",
  "Подписка не найдена": "Subscription not found",
  "Подписка удалена": "Subscription deleted",
  "Буфер обмена пуст или недоступен": "Clipboard is empty or unavailable",
  "Эти серверы уже добавлены": "These servers have already been added",
  "Не найден binaries/sing-box.exe. Распакуйте архив RestVPN целиком или запустите binaries/download-sing-box.ps1 и откройте приложение снова.":
    "binaries/sing-box.exe not found. Extract the full RestVPN archive or run binaries/download-sing-box.ps1 and reopen the app.",
  "Установите sing-box.exe и перезапустите приложение":
    "Install sing-box.exe and restart the app",
  "Для TUN нужны права администратора": "TUN requires administrator rights",
  "Нет доступных серверов": "No servers available",
  "Нет ответа HTTPS. Пробуем следующий сервер.":
    "No HTTPS response. Trying the next server.",
  "Недоступен HTTP-клиент": "HTTP client unavailable",
  "Нет ответа через VPN. Проверьте сервер, параметры и журнал.":
    "No response through VPN. Check the server, settings, and journal.",
  "Не удалось определить IP": "Could not determine IP",
  "Ошибка получения IP": "Failed to get IP",
  "Неизвестный IP": "Unknown IP",
  "Некорректная ссылка или параметры сервера":
    "Invalid server link or parameters",
  "Подписка превышает лимит в 2 МиБ": "Subscription exceeds the 2 MiB limit",
  "Введите одну ссылку подписки": "Enter a single subscription link",
  "Некорректный адрес подписки": "Invalid subscription URL",
  "Нужна HTTP(S)-ссылка без логина и пароля":
    "An HTTP(S) link without username or password is required",
  "Не удалось создать HTTP-клиент": "Could not create the HTTP client",
  "Подписка недоступна": "Subscription is unavailable",
  "Не удалось загрузить подписку": "Could not download the subscription",
  "Ожидается подписка в UTF-8": "Subscription must be UTF-8 encoded",
  "Провайдер вернул сообщение о HWID вместо серверов. Проверьте HTTPS-ссылку и лимит устройств.":
    "The provider returned a HWID message instead of servers. Check the HTTPS link and device limit.",
  "Некорректная кодировка Base64": "Invalid Base64 encoding",
  "Нет данных для импорта": "No data to import",
  "Не найдено поддерживаемых серверов": "No supported servers found",
  "В подписке более 1000 серверов":
    "The subscription contains more than 1000 servers",
  "Некорректный JSON подписки": "Invalid subscription JSON",
  "Неподдерживаемый протокол": "Unsupported protocol",
  "Некорректная ссылка VMess": "Invalid VMess link",
  "Неподдерживаемый тип шифрования VLESS":
    "Unsupported VLESS encryption type",
  "Hysteria 2 с pinSHA256 не поддерживается":
    "Hysteria 2 with pinSHA256 is not supported",
  "Неподдерживаемый режим TLS": "Unsupported TLS mode",
  "Не указан публичный ключ Reality": "Reality public key is missing",
  "Неподдерживаемый транспорт": "Unsupported transport",
  "Некорректный порт сервера": "Invalid server port",
  "Не указан UUID": "UUID is missing",
  "Некорректный UUID сервера": "Invalid server UUID",
  "Не указан пароль сервера": "Server password is missing",
  "Неподдерживаемый режим VLESS flow": "Unsupported VLESS flow mode",
  "Не указан метод Shadowsocks": "Shadowsocks method is missing",
  "Неподдерживаемый плагин Shadowsocks": "Unsupported Shadowsocks plugin",
  "Некорректный параметр obfs для Hysteria 2":
    "Invalid obfs parameter for Hysteria 2",
  "Нет публичного ключа Reality": "Reality public key is missing",
  "Неверный публичный ключ или short ID Reality":
    "Invalid Reality public key or short ID",
  "Сначала необходимо восстановить предыдущие настройки прокси":
    "Restore the previous proxy settings first",
  "Снимок прокси принадлежит другому порту":
    "Proxy snapshot belongs to a different port",
  "Не задан порт локального прокси": "Local proxy port is not set",
  "Приложение уже запущено с правами администратора":
    "The app is already running as administrator",
  "Слишком длинный путь для автозапуска Windows":
    "The Windows autostart path is too long",
  "Функция доступна только в Windows":
    "This feature is only available on Windows",
  "Хранилище слишком велико": "Storage is too large",
  "Для защищённого хранения профилей необходима Windows":
    "Windows is required for secure profile storage",
};

const PATTERN_ERRORS: [RegExp, string][] = [
  [/^Не удалось запустить sing-box\.exe \((.*)\)$/u, "Could not start sing-box.exe ($1)"],
  [/^Локальный порт (\d+) уже занят$/u, "Local port $1 is already in use"],
  [/^Ошибка подписки HTTP (\d+)$/u, "Subscription HTTP error $1"],
  [/^Ошибка автообновления: (.*)$/u, "Auto-update error: $1"],
  [/^Не удалось проверить запуск RestVPN: (.*)$/u, "Could not check the running RestVPN instance: $1"],
  [/^Не удалось восстановить прокси Windows: (.*)$/u, "Could not restore the Windows proxy: $1"],
  [/^Не удалось включить прокси Windows: (.*)$/u, "Could not enable the Windows proxy: $1"],
  [/^Не удалось изменить автозапуск Windows: (.*)$/u, "Could not change Windows autostart: $1"],
  [/^Не удалось включить защиту процесса sing-box: (.*)$/u, "Could not supervise sing-box: $1"],
  [/^Повторное подключение (.*)$/u, "Reconnection attempt $1"],
  [/^Перезапуск отменён или недоступен \(код (.*)\)$/u, "Restart cancelled or unavailable (code $1)"],
  [/^Ошибка шифрования DPAPI: (.*)$/u, "DPAPI encryption error: $1"],
  [/^Не удалось сохранить профили: (.*)$/u, "Could not save profiles: $1"],
  [/^Не удалось прочитать профили: (.*)$/u, "Could not read profiles: $1"],
  [/^Не удалось расшифровать профили в этой учётной записи Windows: (.*)$/u, "Could not decrypt profiles in this Windows user account: $1"],
];

/** Translates backend/parser errors for display in English mode. */
export function localizeError(message: string): string {
  if (current !== "en" || !message) return message;
  const exact = EXACT_ERRORS[message];
  if (exact) return exact;
  for (const [pattern, replacement] of PATTERN_ERRORS) {
    if (pattern.test(message)) return message.replace(pattern, replacement);
  }
  return message;
}
