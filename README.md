# RestVPN

[Русский](#быстрый-запуск) · [Android](#android) · [English](#english) · [Releases](https://github.com/r3stless222/RestVPN/releases)

RestVPN — клиент на базе sing-box для **Windows x64** и **Android 10+**. Для подключения нужна своя подписка или ссылка на сервер.

## Android

1. Откройте на телефоне файл `RestVPN-Android-0.3.0.apk` из [Releases](https://github.com/r3stless222/RestVPN/releases) или собственной сборки. Если Android запросит разрешение на установку из этого источника, предоставьте его только на время установки.
2. Скопируйте HTTPS-ссылку на подписку или ссылку на сервер. В RestVPN нажмите **+ → Вставить из буфера**.
3. Выберите сервер, нажмите **Подключить** и подтвердите системный запрос VPN. Чтобы проверить выходной адрес, нажмите **Узнать IP**.

[Раздельное туннелирование, HWID и сборка APK](android/README.md)

<details>
<summary>Android 0.3.0 во время локальной проверки VLESS</summary>

<img src="android/RestVPN-Android.png" width="320" alt="Главный экран RestVPN на Android с графиками скорости">

</details>

## Быстрый запуск

Версия для Windows x64 использует Tauri 2, Rust, React, TypeScript и Tailwind CSS 4. Окно 420 × 680 с собственным заголовком и Acrylic. Если Windows не поддерживает эффект, приложение пробует Mica и сохраняет тёмный фон.

1. Скачайте `RestVPN-Windows-x64.zip` из раздела **Releases** или из артефактов сборки **Actions**. Если скачали артефакт Actions, распакуйте также вложенный ZIP.
2. Распакуйте папку целиком. Оставьте `binaries` рядом с `RestVPN.exe`. В архив входят sing-box и правила для умного обхода. Для интерфейса нужен Microsoft Edge WebView2 Runtime.
3. Откройте **Серверы → Из буфера** или **Добавить URL**. Вставьте свои данные от провайдера. Windows хранит подписки отдельно от приложения.
4. На главной выберите сервер или автовыбор и нажмите кнопку питания. В режиме автовыбора клиент пробует до пяти узлов по возрастанию задержки и проверяет HTTPS через ядро.

При запуске приложение не включает системный прокси автоматически. Если в папке нет ядра, релизная версия сообщает об ошибке. Восстановить ядро можно командой `& .\binaries\download-sing-box.ps1` из папки приложения.

## Трей и автозапуск

Крестик и Alt+F4 скрывают окно в трее. Соединение, журнал и фоновые обновления продолжают работать. Щелчок по значку открывает окно. В меню правой кнопки доступны **Открыть RestVPN**, **Подключить** или **Отключить** и **Выход**. Для полного завершения работы выберите **Выход**.

В настройках включите **Запускать вместе с Windows**. Дополнительный переключатель **Запускать в трее** добавляет `--minimized` к команде в `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. При перемещении папки с EXE включите автозапуск из нового расположения.

<details>
<summary>Интерфейс с демонстрационными данными</summary>

![Главное окно RestVPN](RestVPN-preview.png)

</details>

## Разработка

Нужны Node.js 24 с npm, стабильный Rust для MSVC, Visual Studio с компонентами C++ x64, Windows SDK и WebView2. Запускайте команды в корне проекта.

```powershell
npm ci
& .\src-tauri\binaries\download-sing-box.ps1
npm run tauri -- dev
```

- `npm run dev` запускает браузерную версию на `http://localhost:1420` с имитацией подключения. В отладочной версии Tauri без ядра также доступен демонстрационный режим.
- [Инструкция для sing-box](src-tauri/binaries/README.md). Обновляйте ядро и обе резервные базы повторным запуском скрипта перед сборкой.

## Сборка для Windows x64

Перед пересборкой выберите **Выход** в трее. После изменения дизайна используйте `npm run build:desktop`. Эта команда создаёт значки из `public/restvpn.svg`, собирает фронтенд и EXE, затем проверяет встроенные JS, CSS и все размеры значка Windows. Команда `npm run build` обновляет только каталог `dist`. Для разработки с автоматическим обновлением интерфейса используйте `npm run tauri -- dev`.

Для сборки EXE и готового ZIP одной командой выполните

```powershell
npm run release
```

Результат находится в корне проекта в файлах `RestVPN-Windows-x64.zip` и `RestVPN-Windows-x64.zip.sha256`. Для запуска без архива откройте `target/release/RestVPN.exe`.

GitHub Actions проверяет сборку и сохраняет ZIP с контрольной суммой в артефактах. Создание публичного релиза остаётся за владельцем репозитория. При создании релиза приложите ZIP и файл SHA-256. Перед публикацией проверьте лицензии используемых компонентов. В ZIP добавлены текст GPLv3, уведомление из дистрибутива sing-box и ссылка на [исходники ядра](https://github.com/SagerNet/sing-box) соответствующей версии.

Не добавляйте в репозиторий подписки, профили, содержимое журнала или снимки экрана с личными данными. Для сообщения об ошибке укажите версию Windows, режим работы и протокол без адресов и ключей.

## Режимы

| Выбор | Поведение |
| --- | --- |
| Весь трафик | Перехваченный трафик идёт через VPN. Исключения для локальной сети и адреса VPN-сервера предотвращают зацикливание. |
| Умный обход | Домены .ru, .su, .рф, .рус, .москва, .moscow, записи GeoSite РФ и российские IP из GeoIP идут напрямую. Остальное проходит через VPN. |
| Только прокси | Локальный HTTP/SOCKS5 на 127.0.0.1:2080. Для приложений требуется ручная настройка. TUN и системный прокси отключены. |
| Системный прокси | Применяется к программам, которые используют настройки Windows. Существующие исключения и PAC сохраняются. |
| TUN | Виртуальный интерфейс и автоматические маршруты. При нехватке прав клиент предложит перезапуск через UAC. |

В настройках TUN откройте «Раздельное туннелирование». В режиме «В обход VPN» выбранные приложения подключаются напрямую. В режиме «Только в VPN» выбранный маршрут действует только для них, остальные подключаются напрямую. «Умный обход» продолжает действовать внутри этого маршрута. Выберите запущенный процесс или введите точное имя файла, например `firefox.exe`. Правило распространяется на все процессы с этим именем. DNS остаётся общим для TUN. Сохранение правил при активном TUN переподключает VPN.

При первом запуске клиент загружает [GeoIP РФ](https://github.com/SagerNet/sing-geoip/tree/rule-set) и [GeoSite РФ](https://github.com/SagerNet/sing-geosite/tree/rule-set). Копии в `%LOCALAPPDATA%\app.restvpn.desktop\run\rules` обновляются раз в сутки. Перед заменой каждую базу проверяет sing-box. Если GitHub недоступен, клиент использует предыдущую исправную копию или файлы из `binaries`. Новые правила применяются при следующем подключении.

В «Умном обходе» DNS для российских доменов идёт напрямую через локальный резолвер, а в режиме TUN через [базовый DoH Яндекса](https://dns.yandex.com/). Домен самого сервера разрешается напрямую. Имена локальной сети обрабатывает системный резолвер. Остальные имена sing-box запрашивает у 1.1.1.1 через DoH внутри VPN. Если страна сайта известна только по IP, она определяется после защищённого запроса. TUN использует строгую маршрутизацию и перехватывает обычные DNS-запросы. В режимах прокси клиент управляет DNS только для запросов, переданных ядру. Приложения с собственным резолвером могут разрешать имена самостоятельно.

## Восстановление соединения

При падении ядра RestVPN восстанавливает прежний прокси Windows и пытается подключиться к выбранному серверу до пяти раз с увеличением задержки. После успешной проверки HTTPS клиент снова устанавливает системный прокси. **Отключить** отменяет восстановление. При обрыве или смене сервера трафик может идти напрямую. Блокировки трафика при обрыве нет.

Windows Job Object ограничивает очистку дочерними процессами RestVPN. Пока изменён системный прокси, в диспетчере задач виден второй фоновый процесс RestVPN. Если основной процесс аварийно завершается, помощник восстанавливает снимок настроек. При следующем запуске клиент повторно проверяет снимок. Изменения адреса прокси, сделанные пользователем или другой программой, сохраняются.

## Подписки и диагностика

В списке серверов и в меню выбора на главном экране есть поиск по названию, городу и протоколу. Можно вводить несколько слов. Счётчик показывает число совпадений и общий размер списка. Сортировка и поиск не меняют выбранный сервер.

Если у двух ссылок одинаковые параметры подключения, но разные названия, RestVPN сохраняет оба названия. Точные дубликаты объединяются. Записи XHTTP отображаются с пометкой о несовместимости. В sing-box 1.14.11 они недоступны для подключения и исключены из автовыбора.

При добавлении и обновлении HTTPS-подписки RestVPN автоматически передаёт `x-hwid` по [спецификации Remnawave](https://docs.rw/features/hwid-device-limit/), название ОС, версию Windows и тип устройства PC. Идентификатор вычисляется из Windows MachineGuid и домена провайдера с помощью SHA-256. Исходный MachineGuid не передаётся. У разных доменов разные HWID. Для незашифрованных HTTP-ссылок передача отключена, кроме локальных проверок на loopback. У провайдера RestVPN может занять отдельное место в лимите устройств.

Если старая версия сохранила сообщение про HWID вместо серверов, клиент скроет служебный узел и повторит загрузку при запуске. Для ручной проверки откройте **Серверы → Обновить**.

Если несколько записей HTTPS-подписки используют одинаковые параметры Shadowsocks на порту 1234 и среди них есть «Автовыбор», RestVPN запрашивает по той же ссылке JSON с заголовком совместимости Happ/RestVPN. Клиент сопоставляет профили по названию и берёт узлы VLESS Reality (TCP или gRPC) из первой группы балансировки. При подключении он проверяет до трёх узлов одновременно и выбирает первый, через который проходит HTTPS. Сложные правила Xray и распределение трафика по нескольким узлам не поддерживаются.

- Поддержаны `vless://` с XTLS-RPRX-Vision и Reality, `vmess://`, `trojan://`, `hy2://`, `hysteria2://`, `ss://` и `tuic://`. Для Hysteria 2 используется QUIC. XHTTP и Hysteria 2 с pinSHA256 пока не поддерживаются.
- Можно вставить несколько URI по одному на строку, Base64, массив ссылок в JSON или объект с `outbounds`, `servers`, `links`, `urls`, `proxies`, `data`. При смешанном списке импортируются поддерживаемые записи. Ограничение на один источник составляет 2 МиБ и 1000 серверов.
- Используйте доверенные подписки HTTPS. HTTP также поддержан. При явно указанных `insecure=1` и `allowInsecure=1` проверка TLS для соответствующего сервера отключается. Такие профили помечены в интерфейсе.
- При запуске все URL-подписки обновляются в фоне. Затем каждые 15 минут проверяется, какие подписки не обновлялись 6 часов. Кнопка **Обновить** запускает загрузку сразу. Ошибка загрузки или пустой ответ сохраняет прежний список. Перестановка записей сохраняет выбор. Если провайдер действительно удалил активный сервер, клиент отключается. Удалённый вручную сервер подписки может вернуться при следующем обновлении.
- Автовыбор перед подключением ищет наименьшее время ответа TCP или HTTP(S) HEAD. Это задержка до сервера, а не тест пропускной способности. Если сервер отвечает только по UDP, он может не пройти проверку. Тогда выберите его вручную.
- В обычном режиме для показа IP используется `api64.ipify.org`. До изменения системного прокси клиент проверяет HTTPS через ядро на том же адресе и параллельно запрашивает `www.gstatic.com/generate_204`. Если недоступны оба адреса, подключение отменяется. Для удалённого DNS используется DoH 1.1.1.1. В режиме TUN начальное разрешение адреса сервера выполняется через прямой DoH.
- Значения скорости поступают из локального Clash API sing-box. Журнал в настройках хранит до 250 строк в памяти. В нём могут встречаться адреса посещённых сайтов.

## Устройство

| Файл в src-tauri/src | Назначение |
| --- | --- |
| parser.rs | Разбор профилей, фильтрация полей и HTTP-загрузка |
| library.rs, vault.rs | Обновление каталога и хранение профилей с Windows DPAPI в `%LOCALAPPDATA%\app.restvpn.desktop\servers.dat` |
| core_manager.rs, rules.rs | Конфигурация sing-box, обновление правил, чтение stdout/stderr и статистики. Содержимое config.json передаётся через stdin |
| system_proxy.rs, instance.rs, lifecycle.rs | Восстановление прокси, защита процессов, автозагрузка, UAC и один экземпляр клиента |
| watchdog.rs, tray.rs | Восстановление соединения и меню в трее |
| ping.rs | Асинхронные проверки, до 16 параллельных соединений |
| main.rs | Команды Tauri, состояние сеанса, контроль процесса и завершение |

Фронтенд находится в `src`. Адаптер `client.ts` переключает нативные команды и моки, `useVpn.ts` ведёт состояние, `Dashboard.tsx` отображает соединение, `App.tsx` отвечает за навигацию и управление.

## Проверки

```powershell
cargo check
npm run build
cargo test
```

При наличии sing-box можно включить интеграционные тесты. Они проверяют конфигурации для домена, IPv4 и IPv6 во всех допустимых режимах, обновление правил и завершение ядра на локальных портах. Тесты не меняют системный прокси и не поднимают TUN.

```powershell
$env:SING_BOX_EXE = (Resolve-Path .\src-tauri\binaries\sing-box.exe).Path
cargo test -- --include-ignored
```

---

## English

RestVPN is a sing-box client for **Windows x64** and **Android 10+**. On Windows, the app is portable. Import your provider’s subscription, choose a server or let RestVPN select one by latency, and manage the connection from the system tray.

**You need your own server or subscription.** RestVPN does not provide VPN access.

### Android installation

Open `RestVPN-Android-0.3.0.apk` from [Releases](https://github.com/r3stless222/RestVPN/releases) or your own build. If prompted, allow installs from that source only for this installation. The Android interface is in Russian. Copy your HTTPS subscription or server link, tap **+ → Вставить из буфера** (Paste), choose a server, and tap **Подключить** (Connect). Approve the Android VPN prompt. Use **Узнать IP** to check your exit IP through the tunnel.

[Android screenshot](android/RestVPN-Android.png) · [Android build guide (Russian)](android/README.md)

### Getting started on Windows

1. Download **RestVPN-Windows-x64.zip** from [Releases](https://github.com/r3stless222/RestVPN/releases). The two source code archives are for developers.
2. Extract the entire folder and keep the `binaries` directory next to `RestVPN.exe`. The app requires Microsoft Edge WebView2 Runtime.
3. Run `RestVPN.exe`. You can switch to English under **Настройки → Язык → English**.
4. Open **Servers** and paste a share link from the clipboard or add a subscription URL. Choose a server on the home screen and click **Connect**.

![RestVPN with sample data](RestVPN-preview.png)

### Routing and connection modes

| Mode | How it works |
| --- | --- |
| Global | Routes captured traffic through the VPN, with exceptions for local networks and the VPN endpoint. |
| Smart bypass | Sends Russian domains and IP ranges directly using GeoSite and GeoIP. Other destinations use the VPN. |
| Proxy only | Provides HTTP and SOCKS5 at `127.0.0.1:2080`. Configure each application manually. |
| System proxy | Applies Windows proxy settings to applications that honor them. |
| TUN | Routes traffic through a virtual network adapter. RestVPN prompts for administrator privileges when needed. |

Open **Settings → Split tunneling** in TUN mode. **Bypass VPN** sends selected apps directly to the internet. **VPN only** applies the selected route to those apps and sends everything else directly. Smart bypass still applies to apps using that route. Pick a running process or enter its exact filename, such as `firefox.exe`. Rules apply to all processes with that name. DNS follows the shared TUN configuration. Saving changes reconnects an active TUN session.

Smart bypass uses local DNS for Russian domains or Yandex DNS over HTTPS in TUN mode. Other public names are resolved through DNS over HTTPS inside the VPN. The VPN endpoint itself is resolved directly. Applications that resolve names independently can bypass proxy DNS handling.

RestVPN downloads Russian rule sets on first launch, checks for daily updates and keeps validated copies locally. Bundled rules are available offline.

### Everyday use

- Closing the window keeps the connection running in the system tray. Right-click the tray icon to connect, disconnect or exit. Windows startup and silent startup are optional.
- Subscriptions refresh at launch and every six hours. Manual refresh is available in **Servers**. Reordering the list preserves the selected server.
- For repeated Shadowsocks placeholders on port 1234 labelled «Автовыбор», RestVPN requests JSON from the same HTTPS subscription URL using a Happ/RestVPN compatibility header. It matches profiles by name and checks up to three VLESS Reality nodes (TCP or gRPC) concurrently from the first balancing group. The first node to pass HTTPS checks is used for the session. Custom Xray routing and multi-node load balancing are unsupported.
- Supported profiles include VLESS with Reality and Vision, VMess, Trojan, Hysteria 2, Shadowsocks and TUIC. XHTTP profiles are listed but cannot connect with the bundled core.
- Auto-select ranks servers by latency and checks HTTPS connectivity through up to five candidates. Select UDP-only servers manually if they do not respond to TCP probes.
- If the core crashes, RestVPN restores the previous proxy settings and tries to reconnect up to five times. Disconnecting cancels recovery. **There is no kill switch.** Traffic may go directly over your network during an interruption.

### Privacy

Windows DPAPI protects saved profiles and subscription URLs. HTTPS subscription requests include a provider-specific hardware identifier derived from the Windows MachineGuid and provider domain. The original MachineGuid is not sent. Your provider may count RestVPN as another device.

The app uses api64.ipify.org for public IP checks and www.gstatic.com for connectivity checks. Logs can contain destination addresses. Remove sensitive information before sharing diagnostic output.

### Building on Windows

Install Node.js 24, stable Rust for MSVC, Visual Studio C++ x64 build tools, Windows SDK and WebView2. From the repository root, run the following in PowerShell.

```powershell
npm ci
& .\src-tauri\binaries\download-sing-box.ps1
npm run tauri -- dev
```

Exit RestVPN from the tray before packaging. Run `npm run release` to build the Windows executable, portable ZIP and SHA-256 checksum. The browser preview uses simulated connections.

```powershell
cargo check --locked
npm run build
$env:SING_BOX_EXE = (Resolve-Path .\src-tauri\binaries\sing-box.exe).Path
cargo test --locked -- --include-ignored
```
