# Ядро sing-box для Windows x64

Остановите RestVPN. Запустите из корня проекта в PowerShell 5.1 или 7.

```powershell
& .\src-tauri\binaries\download-sing-box.ps1
& .\src-tauri\binaries\sing-box.exe version
```

Скрипт получает [последний стабильный релиз SagerNet](https://github.com/SagerNet/sing-box/releases/latest),
сверяет SHA-256 архива с данными GitHub Releases и помещает сюда четыре файла.

- `sing-box.exe` — официальная сборка с поддержкой QUIC, uTLS и Clash API.
- `sing-box.LICENSE` — лицензия из дистрибутива.
- [`geoip-ru.srs`](https://github.com/SagerNet/sing-geoip/tree/rule-set) — диапазоны IP России.
- [`geosite-category-ru.srs`](https://github.com/SagerNet/sing-geosite/tree/rule-set) — домены российских сервисов.

Скрипт проверяет обе базы через `sing-box rule-set decompile`. Клиент хранит обновляемый кэш отдельно в профиле Windows и использует файлы из комплекта как резервные.

Для автономной установки скопируйте эти четыре файла с другого компьютера.
Для пакета NSIS загрузите их **до** сборки Tauri. Если целевая папка отличается,
используйте параметр `-Destination`. Обновление заменит файлы с теми же именами.

Модуль рассчитан на sing-box 1.14, проверен на 1.14.11. Поддержка синтаксиса
конфигурации в новых версиях может меняться. Для проверки выполните из корня проекта

```powershell
$env:SING_BOX_EXE = (Resolve-Path .\src-tauri\binaries\sing-box.exe).Path
cargo test --manifest-path .\src-tauri\Cargo.toml -- --include-ignored
```

Тесты вызывают `sing-box check` для конфигураций с разными протоколами и режимами,
а также запускают процесс на временных портах обратной петли. TUN и системный
прокси при проверке не включаются.

Во время работы приложение передаёт содержимое `config.json` через стандартный
ввод процесса. Пароли и ключи не сохраняются здесь. HTTP/SOCKS5 слушает
`127.0.0.1:2080`, а для статистики используется локальный Clash API со случайным
портом и новым токеном на каждое подключение.
