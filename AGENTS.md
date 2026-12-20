# AGENTS.md — внутренний план проекта Runa

> Документ для агента. Люди его не читают. Держать в актуальном состоянии при
> изменении структуры, модулей или команд.

## 1. Суть проекта

Runa — независимый **оффлайн-лаунчер Minecraft** без Microsoft-аккаунтов.
Пользователь вводит имя → получает оффлайн-UUID → лаунчер качает версию с
серверов Mojang и запускает игру.

- Стек: **Rust** (workspace: `runa-core` + `runa-cli`). **GUI — отдельный
  опциональный продукт**: крейт `gui/` (cxx-qt + QML/Qt 6), линкует
  `runa-core` как библиотеку и ставится отдельно; в core/CLI Qt не попадает.
  Tauri/webkit **не используем** — слишком тяжёлые зависимости.
- Стратегия: **сначала CLI-ядро**, GUI надевается сверху после отладки запуска.
- Загрузчики: **NeoForge** (M1), Fabric/Forge — позже. Ваниль — база.
- Платформа разработки: Arch Linux, x86_64, Rust 1.100, **Java не установлена**.

### Не делать

- Не писать онлайн-аутентификацию Microsoft (OAuth/XBL/XSTS) — только оффлайн.
- Не коммитить и не распространять файлы игры (jar, ассеты, libraries).
- Не бандлить Java в репозиторий.

## 2. Жёсткие правила

- Оффлайн-аккаунт: `UUID v3` из `"OfflinePlayer:<name>"`, токен — любая
  непустая заглушка (`"0"`). Клиент токен не валидирует.
- Все загрузки — с официальных хостов Mojang / NeoForge, с проверкой SHA1.
- Java качается автоматически (на машине её нет) — из Mojang java-runtime.
- `dist/` и `target/` — артефакты, в git не попадают.
- Работать только внутри `/home/hexas1x/lichnoe/projects/runa`.
- Лицензия: **GPL-3.0-or-later** (copyleft: закрытые форки запрещены). При любой
  смене лицензии обновить `Cargo.toml`, `README.md`, `LICENSE` и этот раздел.
- GUI — отдельный продукт: `runa-core`/`runa-cli` не зависят от Tauri и
  GUI-крейтов. GUI линкует `runa-core`; CLI по возможности отдаёт `--json`.

## 3. Структура

```
runa/
├── Cargo.toml              # workspace, общие версии зависимостей, release-профиль
├── rust-toolchain.toml     # stable + rustfmt + clippy
├── build.sh                # сборка → dist/runa + dist/runa-net-helper (+ --gui/--bundle)
├── test.sh                 # fmt + clippy + tests
├── install.sh              # установка runa/runa-gui → prefix, helper → /usr/local (sudo сам; --no-helper)
├── scripts/
│   ├── install.sh          # standalone: CLI всегда, GUI/helper по вопросам или флагам
│   └── gui-deps.sh         # проверка зависимостей runa-gui (Qt 6.12+, libs, QML, пакеты)
├── README.md               # публичный README (RU + EN, якоря #ru/#en)
├── AGENTS.md               # этот файл
├── LICENSE                 # полный текст GNU GPL v3
├── .gitignore
├── assets/                 # иконки, логотипы, скриншоты
├── docs/                   # заметки, исследования, дизайн
├── dist/                   # готовые бинарники (gitignored)
├── target/                 # вывод cargo (gitignored, создаётся сборкой)
├── crates/
│   ├── core/               # runa-core: вся логика лаунчера
│   │   ├── Cargo.toml
│   │   ├── examples/embed.rs  # пример встраивания ядра в GUI/скрипт
│   │   └── src/
│   │       └── lib.rs      # модули ядра, реэкспорт VERSION
│   ├── cli/                # runa-cli → бинарь `runa`
│   │   ├── Cargo.toml
│   │   └── src/main.rs     # clap-каркас, подкоманда info
│   └── net-helper/         # [x] привилегированный helper (pkexec)
│       ├── Cargo.toml
│       └── src/main.rs     # status/join/prepare/update-port/unprepare/reset/grant-access
│                           # + nftables/firewalld/ufw/iptables rules for zt* interface
├── gui/                    # опциональный GUI (не член workspace, свой Cargo.lock)
│   ├── Cargo.toml          # cxx-qt 0.10 + Qt 6, path-dep на runa-core
│   ├── build.rs            # QmlModule "Runa": список всех qml-файлов + backend.rs,
│   │                       # theme.rs, boot.rs, runa_boot.cpp, fonts.qrc
│   ├── fonts.qrc           # встроенный Manrope (qml/fonts/Manrope.ttf)
│   ├── qml/                # ПЛОСКО (без подпапок, кроме fonts/)
│   │   ├── Main.qml        # безрамочное окно, титлбар, сайдбар, страницы,
│   │   │                   # диалоги создания/удаления, журнал, toast
│   │   ├── HomePage.qml    # лобби: герой-карточка сборки, статистика, недавние
│   │   ├── LibraryPage.qml # сетка сборок, поиск, тулбар выбранной сборки
│   │   ├── ModsPage.qml    # «Контент»: единый браузер Modrinth — моды/ресурспаки/шейдеры (см. §15)
│   │   ├── FriendsPage.qml # ZeroTier-вкладка (2048 строк логики + новый UI)
│   │   ├── ServersPage.qml # локальные серверы: список, консоль, моды, ресурспаки, сеть, диалоги
│   │   ├── SettingsPage.qml# профиль, память, потоки, окно, загрузки, акцент,
│   │   │                   # переключатель анимации запуска
│   │   ├── RButton/RIconButton/RTextField/RSwitch/RSlider/RCard/RBadge,
│   │   ├── RProgressBar/RSpinner/RSelect/RSegmented/RDialog/RToast,
│   │   ├── RSplash.qml     # анимация запуска «Ignition» (~2.5 с, нативно QML)
│   │   ├── RIcon.qml       # векторные иконки (Shape + PathSvg, 24×24)
│   │   ├── RNavItem.qml, RBuildCard.qml, RAmbient.qml
│   │   └── fonts/Manrope.ttf + OFL.txt
│   └── src/                # main.rs, backend.rs (QObject-фасад), theme.rs
│                           # (QML-singleton Theme), boot.rs/runa_boot.* (шрифт),
│                           # worker.rs (tokio: установка/запуск/Modrinth/helper)
└── (GUI ставится отдельно: ./build.sh --gui → dist/runa-gui)
```

### Модули `runa-core`

```
src/
├── lib.rs          [x]
├── paths.rs        [x] раскладка директорий (root, versions, libraries, assets…)
├── http.rs         [x] клиент + ретраи; SHA1/параллельность — TODO
├── auth/offline.rs [x] username → UUID v3, заглушка токена
├── meta/
│   ├── mod.rs      [x]
│   ├── manifest.rs [x] version_manifest_v2.json
│   ├── version.rs  [x] version.json: libraries, arguments, assetIndex, javaVersion
│   ├── rules.rs    [x] evaluation rules (os/arch/features)
│   └── library.rs  [x] maven-координаты, natives, classifiers
├── config.rs       [x] общий конфиг CLI+GUI в $XDG_CONFIG_HOME/runa/config.json
├── instance.rs     [x] сборки: CRUD, папка сборки, план ваниль/NeoForge
├── server.rs       [x] локальные серверы: CRUD/импорт, prepare, foreground/--detach/managed-сеанс, stop/status, порт, сеть, resource-pack в server.properties
├── content.rs      [x] Modrinth: моды/ресурспаки/шейдеры (поиск, установка по slug, список/удаление, локальные файлы)
├── packhost.rs     [x] мини-HTTP-раздатчик одного ресурспака (ZeroTier/LAN URL)
├── mods.rs         [x] обёртка над content.rs для модов (совместимость GUI/CLI)
├── net.rs          [x] ZeroTier: статус, сети, IP, PRIVATE/PUBLIC, маршруты,
│                           helper-отчёт (nft+firewalls), servers.json, Open to LAN порт (M6)
├── download.rs     [x] DownloadTask + SHA1/докачка/параллельность
├── assets.rs       [x] asset index + objects
├── java.rs         [x] Mojang java-runtime: выбор, скачивание, распаковка
├── install.rs      [x] оркестратор: план загрузки + запись метаданных
├── command.rs      [x] построение командной строки, подстановка плейсхолдеров
├── launch.rs       [x] распаковка нативов, spawn, логи, код выхода
├── launcher.rs     [x] публичный фасад `Launcher` для GUI/скриптов
└── loader/
    └── neoforge.rs [x] резолв версии, установка, мерж inheritsFrom
```

CLI: `runa help [КОМАНДА...]` (краткий список или справка по пути,
напр. `runa help instance mods`, `runa help -S`), также короткий
pacman-style синтаксис: `-I` help (алиас `info`), `-V[solj]` versions, `-X[j]` inspect,
`-S[dn]` install, `-L[dn]` launch, `-N[dn]` neoforge, `-C[j]` config
(`-Cs` set, `-Cp` path), `-B` сборки (`-Bl[j]` list, `-Bn`, `-Bi[j]`,
`-Br[y]`, `-Bp[dn]`, `-Bm...` mods), `-Z` ZeroTier (`-Zs[j]` status,
`-Zj <network>` join, `-Zp [-n <id>] [-p <port>]` prepare,
`-Zu -p <port>` update-port, `-Zr` reset, `-Za` access). Короткие флаги значений: `-r` root,
`-p` jobs, `-u` user, `-v` версия сборки, `-l` loader/limit. Полный
канонический синтаксис сохранён: `runa info` (алиас `runa help`), `runa versions [--snapshots] [--old] [--latest] [--json]`,
`runa inspect <version> [--json]`, `runa install <version> [--root DIR]
[--no-assets] [--jobs N] [--dry-run]`, `runa launch <version> [--user NAME]
[--root DIR] [--jobs N] [--no-assets] [--dry-run]`, `runa neoforge <mc>
[--loader V] [--user NAME] [--root DIR] [--jobs N] [--no-assets] [--dry-run]`.
Паипы (`| head`) не роняют процесс — `BrokenPipe` проглатывается.

**Конфиг (общий для CLI и GUI):** `$XDG_CONFIG_HOME/runa/config.json`
(`~/.config/runa/config.json`), ключи `root, user, memoryMb, width, height,
jobs, withAssets, snapshots, accent, language (auto|en|ru), splash (bool, анимация
запуска GUI), windowFrame (auto|qt|gtk, рамка окна GUI), zerotierNetwork, zerotierPort,
zerotierAutoPrepare`. CLI: `runa config [--json]`,
`runa config set <key> <value>`, `runa config path`. `--root`/`--user` у
команд — разовые переопределения конфига.

**Данные:** `$XDG_DATA_HOME/runa` (`~/.local/share/runa`), переопределяется
`root` в конфиге или `--root`. Внутри: `versions/`, `libraries/`, `assets/`,
`runtime/`, `logs/`, `instances/<имя сборки>/`, `servers/<имя сервера>/`,
`installers/`, `servers.json` (сохранённые сервера «Друзей» — историческое
имя для ZeroTier-подключений), `server-registry.json` (реестр локальных
серверов Runa: имя → путь).

**Сборки (Prism-style):** `runa instance list|new|info|remove|launch|mods|resourcepacks|shaders`,
`runa instance new <name> --version <mc> [--loader vanilla|neoforge]
[--loader-version V]`, `runa instance mods <name> list|search <q>|add <slug>|
add-file <path>|add-folder <dir>|remove <file>|dir`,
`runa instance resourcepacks <name> ...` (алиасы `rp`, `resource-packs`),
`runa instance shaders <name> ...` (алиас `shaderpacks`),
`runa instance launch <name> [--user] [--no-assets] [--dry-run]`.
Папка сборки `instances/<name>/` — это и есть game dir: `mods/`, `saves/`,
`config/`, `resourcepacks/`, `shaderpacks/` и т.д. Метаданные —
`runa-instance.json` (name, version, loader, loaderVersion). Миры/контент
удаляются вместе со сборкой. Моды (`.jar`), ресурспаки и шейдеры (`.zip`)
качаются с Modrinth API v2 (`api.modrinth.com`) с проверкой SHA1; моды требуют
лоадер (neoforge + `categories:neoforge`), шейдеры требуют лоадер и идут с
`iris`, ресурспаки не зависят от лоадера. CLI и GUI работают через
`runa_core::content` (старые `mods::*` оставлены обёртками): GUI-страница
«Контент» (`ModsPage.qml`, общие свойства `contentKind`/`contentJson`/
`contentResultsJson`/`contentSearching`) переключает вкладки «Моды»,
«Ресурспаки», «Шейдеры» и поддерживает поиск/мультивыбор/установку,
локальные `.jar`/`.zip`, удаление и открытие папки. `add-file` копирует один
файл, `add-folder` — все файлы нужного типа из указанной папки в
`mods/`/`resourcepacks/`/`shaderpacks/` сборки: дубли определяются по SHA1
(совпадение с любым уже лежащим файлом → пропуск), при занятом имени с другим
содержимым файл получает `имя (2).jar` вместо перезаписи, неподходящие
расширения игнорируются. Реализация — `content::install_folder` →
`FolderImport { copied, duplicates, renamed, ignored }`; CLI печатает
сводку (`added N mods from ...`, `skipped ... duplicates`, `renamed ...`).

**Локальные серверы (ядро + CLI + GUI):** `runa server list|new|import|info|remove|wipe|start|stop|status|mods|resourcepacks`.
- Автосоздание: `runa server new <name> --version <mc> [--loader vanilla|neoforge]
  [--loader-version V] [--port 25565] [--memory 2048] [--no-install]`
  → `<data root>/servers/<name>/` с `server.properties`, `eula.txt` (только после
  ответа `y` на консольный вопрос про Minecraft EULA), `mods/`, `runa-server.json`.
- Импорт существующей папки: `runa server import <name> <path> [--version …]
  [--loader …] [--loader-version …] [--port …] [--memory …]` — определяет порт
  из `server.properties`, NeoForge по `libraries/net/neoforged/neoforge/<v>/unix_args.txt`,
  пишет `runa-server.json` в папку и регистрирует путь в `<data root>/server-registry.json`;
  файлы существующего сервера не перезаписываются (кроме метаданных).
- Вайп миров: `runa server wipe <name> --yes [--json]` → `Server::wipe_worlds()` удаляет
  папки миров (`level-name` из `server.properties`, `<level>_nether`, `<level>_the_end`
  и любые верхнеуровневые папки с `level.dat`), сохраняя моды/конфиги/файлы сервера;
  запущенный сервер не трогает. `Server::worlds()` отдаёт список в `ServerSnapshot.worlds`.
- Запуск: `runa server start <name> [--memory N] [--detach] [--net]`
  (foreground: stdin/stdout/stderr в терминал + `<server>/logs/runa-server.log`;
  `--detach`: PID в `<server>/.runa-server.pid`, лог в файл; `--net` обновляет
  nft-правило Runa под фактический порт сервера). `runa server stop <name>`,
  `runa server status <name> [--json]`, `runa server info <name> [--json]`.
- Установка: vanilla `downloads.server` из version JSON → `server.jar` с SHA1;
  NeoForge — installer `--installServer`, запуск через
  `@libraries/net/neoforged/neoforge/<v>/unix_args.txt nogui`, Java из runtime
  по `javaVersion`.
- Моды сервера: `runa server mods <name> list|search <q>|add <slug>|add-file <path>|add-folder <dir>|remove <file>|dir`
  (Modrinth; vanilla → понятная ошибка, нужен лоадер).
- Ресурспаки сервера (своя система): `runa server resourcepacks <name> list|search <q>|
  add <slug>|add-file <path>|add-folder <dir>|remove <file>|dir` — локальная библиотека в
  `<server>/resourcepacks/` (Modrinth `.zip` или ручной файл, без требования
  лоадера); `use <file> --url <http(s)> [--require]` считает SHA1 и пишет
  `resource-pack`, `resource-pack-sha1`, `require-resource-pack` в
  `server.properties`; `off` снимает; `status [--json]` показывает текущий пак;
  `serve <file> [--port N] [--host IP] [--require]` поднимает встроенный
  HTTP-раздатчик (`runa_core::packhost`) на ZeroTier/LAN-адресе, пишет URL в
  `server.properties`, а по Ctrl+C снимает пак и останавливает сервер.
  Ядро: `Server::resourcepacks_dir/resource_pack_status/set_resource_pack/clear_resource_pack`.
- GUI серверов: вкладка «Сервера» (`ServersPage.qml`) + backend-свойства
  `serverResourcePacksJson`, `serverResourcePackResultsJson`,
  `serverResourcePacksBusy`, `serverResourcePackUrl/Sha1/Required`;
  диалог «Ресурспаки сервера» и диалог предложения пака с публичным URL.
  Подробности — §16.

## 4. Установка и запуск (ваниль)

1. **Аккаунт**: `name` → `uuid = UUID::new_v3(NAMESPACE_OID, "OfflinePlayer:<name>")`.
2. **Манифест**: `https://piston-meta.mojang.com/mc/game/version_manifest_v2.json`
   → найти `versions[].id == version`, взять `url`.
3. **Версия**: скачать version JSON → `downloads.client`, `libraries`,
   `assetIndex`, `logging.client.file`, `javaVersion`, `arguments`.
4. **Библиотеки**: фильтр по `rules`, взять `downloads.artifact`; для нативов —
   `downloads.classifiers[<os>-<arch>]`, распаковка в `natives/` с учётом
   `extract.exclude`.
5. **Ассеты**: скачать `assetIndex.url` → для каждого объекта
   `https://resources.download.minecraft.net/<hash[0..2]>/<hash>`.
6. **Java**: по `javaVersion.component` скачать из
   `https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json`.
7. **Команда**: JVM-аргументы из `arguments.jvm` (fallback:
   `minecraftArguments`), подставить плейсхолдеры, classpath, `-Djava.library.path`,
   main class, игровые аргументы.
8. **Запуск**: `tokio::process::Command`, стримить stdout/stderr в лог-файл,
   вернуть код выхода.

### Ключевые URL

- Манифест версий: `https://piston-meta.mojang.com/mc/game/version_manifest_v2.json`
- Библиотеки: `https://libraries.minecraft.net/`
- Ассеты: `https://resources.download.minecraft.net/`
- Java runtime: `https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json`
- NeoForge maven: `https://maven.neoforged.net/releases/net/neoforged/neoforge/`
- NeoForge versions API: `https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge`

### Плейсхолдеры (vanilla)

`${auth_player_name}` `${auth_uuid}` `${auth_access_token}` `${user_type}`
`${version_name}` `${version_type}` `${game_directory}` `${assets_root}`
`${assets_index_name}` `${natives_directory}` `${classpath}`
`${classpath_separator}` `${library_directory}` `${launcher_name}`
`${launcher_version}` `${resolution_width}` `${resolution_height}`

NeoForge добавляет `${library_directory}` и `-DlegacyClassPath`; современные
версии используются через module path (`-p` / `--module-path`), а не `-cp`.

## 5. Оффлайн-аккаунт

- UUID: MD5 от `"OfflinePlayer:" + name`, формат v3 (RFC 4122).
- Токен: `"0"` (клиент не проверяет; сервер — только в online-mode).
- Скины: с фиктивным токеном sessionserver отвечает 401 → дефолтный скин.
  Кастомные скины оффлайн — только через `authlib-injector` + свой Yggdrasil
  (не в MVP).
- Скорость/поведение не зависят от сети после скачивания файлов.

## 6. Java

На машине Java отсутствует, поэтому автоскачивание обязательно.

- Брать `version.json.javaVersion.component` напрямую (`jre-legacy`,
  `java-runtime-alpha/beta/gamma/delta`).
- Fallback по `majorVersion`: 8 → `jre-legacy`, 16 → `java-runtime-alpha`,
  17 → `java-runtime-gamma`, 21 → `java-runtime-delta`.
- Платформенный ключ в `all.json`: `linux`, `linux-i386`, `windows-x64`,
  `windows-x86`, `mac-os`, `mac-os-arm64`.
- Скачивать только `type == "file"`, `chmod +x` для `executable`.
- Кэш: `<root>/runtime/<component>/<platform>/`.

## 7. NeoForge

1. **Резолв**: список версий из maven API, фильтр по префиксу MC
   (`1.21.4` → `21.4.x`). Пользователь может задать версию явно.
2. **Скачать**: ваниль + installer
   `.../neoforge/<v>/neoforge-<v>-installer.jar`.
3. **Установка (MVP)**: headless
   `java -jar <installer> --installClient <root>`.
4. **Парсинг**: результат в `versions/<id>/<id>.json`; `inheritsFrom` указывает
   на ваниль.
5. **Мерж**: сначала родитель, затем оверлей дочернего — библиотеки
   конкатенируются, `mainClass` переопределяется, `arguments` складываются.
6. **Запуск**: builder пробрасывает аргументы из JSON как есть (не хардкодить
   `-cp`), поддерживает `${library_directory}`, `${classpath_separator}`.
7. **Позже**: нативные processors вместо shell-out (полный контроль, оффлайн).

Реализовано в `loader/neoforge.rs`: `list_versions`, `resolve_loader`,
`merge`, `install_stack`, `plan`, `install_server` (headless `--installServer`
в папку сервера). Готчи:
- Установщику нужен `launcher_profiles.json` в корне — создаём минимальный.
- Версия после установки: `neoforge-<loader>`, `inheritsFrom` → ваниль.
- Установщик запускается из `installers/` (лог не пачкает cwd).
- `maven.neoforged.net` иногда рвёт TLS-хендшейк — повтор помогает.

## 8. Конвенции

- Ошибки: `thiserror` в `runa-core`, `anyhow` в CLI. Никаких `unwrap()` в
  продакшн-пути (только в тестах и там, где инвариант доказан).
- Асинхронность: `tokio`. Загрузки — параллельно с лимитом через `Semaphore`,
  ретраи с backoff, проверка SHA1 после записи (пишем в `.tmp`, потом rename).
- Логи: `tracing` + `tracing_subscriber` (env-filter, `RUST_LOG`).
- Пути: только через `paths.rs`, без хардкодов; поддержка пробелов/кириллицы.
- Форматирование: `rustfmt`, линт: `clippy -D warnings` — гонять через `./test.sh`.
- Тесты: unit на `rules`, `inheritsFrom`-мерж, UUID, разбор version JSON;
  сетевые тесты — `#[ignore]`.
- Коммиты: мелкие, осмысленные (`core: add manifest parser` и т.п.).

## 9. Команды

```bash
./build.sh                    # release → dist/runa + dist/runa-net-helper
./build.sh --debug            # debug
./build.sh --clean            # cargo clean + build
./build.sh --target <triple>  # кросс-сборка
./test.sh                     # fmt + clippy + tests
./test.sh --fix               # автоисправления
./build.sh --gui              # + GUI → dist/runa-gui (Qt 6, cxx-qt)
./build.sh --bundle           # GUI + все asset'ы релиза → dist/release-v<version>
./install.sh                  # runa/runa-gui → ~/.local, helper → /usr/local (sudo сам)
./install.sh --no-helper      # только runa/runa-gui, без helper и sudo
./install.sh --prefix /usr/local  # системная установка (sudo запросится сам)
./install.sh --uninstall      # удалить установленные файлы (включая helper)
./scripts/install.sh          # CLI всегда; GUI/helper спрашивает (--gui/--no-gui/--helper/--no-helper)
curl -fsSL https://raw.githubusercontent.com/hexas1x/runamc/main/scripts/install.sh | bash
bash scripts/gui-deps.sh ~/.local/bin/runa-gui  # проверка Qt/QML-зависимостей GUI вручную
cargo run -p runa-cli -- info # запуск из исходников
(cd gui && cargo build --release)  # только GUI
./dist/runa-gui              # GUI; RUNA_ROOT=... — каталог данных
./dist/runa-gui 1.21.4 --user Steve --no-assets  # авто-старт версии (отладка)
# серверы (ядро + CLI):
runa server new modded --version 1.21.1 --loader neoforge
runa server net modded
runa server start modded --detach --net
runa server status modded
runa server net modded --remove
runa net unprepare
runa server stop modded
runa server import old ~/mc-server-1.20.1 --version 1.20.1
runa server mods modded add jei
runa server wipe modded --yes
# порт из лога сервера обновляет config.zerotierPort и nft-правило сам;
# в detached-режиме watcher пишет server/logs/runa-port-watch.log
# отладочный скриншот страницы (offscreen, сам сохраняет PNG и выходит):
QT_QPA_PLATFORM=offscreen RUNA_PAGE=settings RUNA_SCROLL=560 \
  RUNA_SCREENSHOT=/tmp/runa-settings.png ./dist/runa-gui
```

`RUNA_PAGE`: `home|library|content|mods|mods-installed|resourcepacks|resourcepacks-installed|shaders|shaders-installed|friends|servers|server-create|server-import|server-remove|server-wipe|server-mods|server-net|server-start|server-resourcepacks|server-resourcepack-offer|settings|create|log|remove|toast|splash`; `RUNA_SCROLL` —
стартовый `contentY` (страницы на Flickable), `RUNA_SCREENSHOT` — путь PNG,
`RUNA_SCREENSHOT_AT` — задержка снимка в мс (по умолчанию 1400).
`RUNA_PAGE=create` открывает диалог создания сборки, `server-*` — вкладку
«Сервера» с соответствующим диалогом; `mods*`/`resourcepacks*`/`shaders*`
открывают страницу «Контент» на нужной вкладке и вкладке Search/Installed. При ошибках QML запускать с
`QT_FORCE_STDERR_LOGGING=1` (без него предупреждения движка могут не попасть в
stderr).

**Анимация запуска (`RSplash.qml`):** ~2.5 с, только нативные Qt Quick элементы
(Shape-градиенты, Rectangle, Text, анимации transform/opacity; без видео и
растровых кадров). Холст прозрачный — под ним уже `RAmbient`, поэтому выход это
кросс-диссолв, а не склейка. Таймлайн: 0.1–1.3 с кольца/плитка/блик, 0.7–1.5 с
буквы RUNA + линия, 1.95 с `reveal()` (shell въезжает: титлбар/сайдбар/контент
со стаггером), 2.5 с `done()` → Loader уничтожает сплэш. Клик/клавиша после
0.42 с ускоряет выход. Отключается ключом `splash` (галочка в
«Настройки → Внешний вид»). Dev-переменные: `RUNA_PAGE=splash` форсирует показ
(для скриншотов), `RUNA_NO_SPLASH=1` отключает; `RUNA_PAGE`/`RUNA_SCREENSHOT`
без `splash` сами пропускают анимацию, чтобы страницы открывались сразу.
`bootSplash` в `Main.qml` — снимок настройки на старте (переключение в
настройках не перезапускает анимацию).

**Рамка окна (`windowFrame`, «Настройки → Внешний вид»):** `auto|qt|gtk`
(старые `none`/`system` грузятся как алиасы).
`qt` — без рамки (`FramelessWindowHint`), кастомный титлбар Runa + скруглённые
врезные панели сайдбара и контента (отступы 12 px от краёв окна, радиус
`Theme.radiusLg`, общий фон-панель);
`gtk` — нативная рамка/заголовок ОС (титлбар Runa скрыт, `height: 0`, панели
без скруглений и отступов, вплотную к краям);
`auto` (по умолчанию) — определяется в `config::WindowFrame::frameless()`
только по DE: `XDG_CURRENT_DESKTOP`/`XDG_SESSION_DESKTOP`/`DESKTOP_SESSION`
(KDE/Plasma/LXQt/Deepin/UKUI… → Qt; GNOME/XFCE/Cinnamon/MATE/Pantheon… → GTK).
Qt или неизвестное окружение (Hyprland, sway) → без рамки; подтверждённый GTK →
системная рамка. `QT_QPA_PLATFORMTHEME` НЕ учитывается: на Hyprland/uwsm он
часто `gtk3`/`qt6ct` просто для темы виджетов (иначе Auto включал рамку на
Hyprland). Переключение применяется на лету
(`Window.flags` в `Main.qml` + `reassertVisibility()`), сохраняется в конфиг.
Dev-переменная `RUNA_FRAME=qt|gtk` форсирует режим для скриншотов.
Рамку/обводку композитора Runa не трогает (никаких `hyprctl`-правил).

## 10. Roadmap

- [x] **M0 — каркас**: workspace, CLI-заглушка, build/test-скрипты, docs.
- [x] **M1 — ваниль (CLI)**:
  - [x] `runa versions` — список версий (живой манифест, фильтры)
  - [x] резолвер version JSON + rules (os/arch/features)
  - [x] загрузчик (client, libraries, assets) с кэшем/хешами
  - [x] Java runtime (автоскачивание)
  - [x] сборка команды + запуск
  - [x] критерий: `runa launch 1.12.2 --no-assets --user Steve` → главное меню
        (проверено: LWJGL 2.9.4, OpenAL, textures-atlas). Полный прогон с
        ассетами и modern 1.21.4 — проверить на десктопе.
- [x] **M2 — NeoForge**: резолв, headless-install, мерж `inheritsFrom` с дедупом
      по `group:artifact[:classifier]` (loader важнее), запуск `neoforgeclient`.
      Проверено на 1.21.4 / NeoForge 21.4.161 (дошло до `Setting user`).
- [x] **M2.1 — публичный API ядра**: `runa_core::launcher::Launcher`
      (`list_versions`, `is_installed`, `plan`, `install_version`, `java`,
      `command`, `launch`), `VersionInfo` с `Serialize`, `--json` у
      `versions`/`inspect`, пример `examples/embed.rs`. GUI линкует это
      напрямую, без CLI-запросов.
- [x] **M3 — GUI (M3, MVP)**: отдельный крейт `gui/` (cxx-qt + QML/Qt 6):
      список версий с меткой установки, выбор, имя игрока, каталог данных,
      установка с прогрессом, запуск, живой лог, переключатели снапшотов и
      ассетов. Проверено на 1.21.4 и 1.12.2 (скриншот:
      `assets/screenshot-gui.png`). Не входит в `runa`, ставится отдельно.
- [x] **M3.1 — GUI polish (MVP-обёртка)**: память (`-Xmx`), разрешение
      (1280x720 через `has_custom_resolution`), путь инстанса, общий с CLI
      конфиг `$XDG_CONFIG_HOME/runa/config.json` (файл `gui.json` удалён).
      Проверено: NeoForge 21.4.161 из GUI с `-Xmx8192M` дошёл до
      `Setting user`, LWJGL 3.3.3.
- [ ] **M4 — Fabric/Forge**, импорт `.minecraft`, portable-режим.
  - [x] XDG-пути + общий конфиг CLI/GUI (`~/.config/runa/config.json`)
  - [x] сборки (`instance.rs`): папка на сборку, лоадер, запуск
  - [x] моды с Modrinth (`mods.rs` + `runa instance mods ...`), ручное
        добавление `.jar` (`add-file`, `dir`), ограничение vanilla-сборок
  - [x] GUI: создание/выбор/удаление сборок, диалог модов как в Prism
        (поиск, список выбранных, подтверждение, пакетная установка,
        удаление, открыть папку `mods/`), общие настройки, живой лог
  - [x] GUI «Контент»: единый браузер Modrinth для модов, ресурспаков и
        шейдеров сборки (вкладки, поиск, мультивыбор, установка, локальные
        `.jar`/`.zip`, удаление, папка, ограничения vanilla/лоадера)
  - [ ] Fabric/Forge, импорт `.minecraft`, portable-режим
- [x] **M5 / M6 — «Друзья» / ZeroTier (MVP Linux)**:
  - [x] `runa-core::net`: проверка ZeroTier, сетей, PRIVATE/PUBLIC, IP, маршрутов
  - [x] `crates/net-helper`: привилегированный helper + `pkexec`/polkit
  - [x] Linux/nftables: правила только для Minecraft на `zt*`-интерфейсе
  - [x] GUI-вкладка **«Друзья»**: статус, приглашение, сервера, локальные настройки
  - [x] автоподхват порта Open to LAN и обновление правила
  - [x] CLI `runa net status|join|prepare|update-port|reset`
  - [ ] позже: Central API, Windows/macOS, D-Bus polkit-action
- [x] **M7 — ремейк GUI**: безрамочное окно/титлбар/сайдбар, токены `Theme`,
      компонентный кит, страницы `HomePage`/`LibraryPage`/`ModsPage`
      («Контент»)/`FriendsPage`/`ServersPage`/`SettingsPage`, i18n,
      `RSplash.qml`; стандарты для любых будущих изменений GUI — §15.
- [x] **Локальные серверы (ядро + CLI + GUI)**: `runa-core::server` +
      `runa server list|new|import|info|remove|start|stop|status|mods`;
      автосоздание `<data>/servers/<name>/` и импорт существующей папки
      (`runa-server.json` + реестр), установка vanilla/NeoForge сервера,
      foreground-консоль, `--detach`/`stop`/`status`, порт из
      `server.properties` и обновление nft-правила (`--net`). GUI-вкладка
      «Сервера»: список, создание/импорт/удаление, запуск/остановка,
      установка, EULA, живой лог и интерактивная консоль, моды Modrinth и
      локальные `.jar`, ресурспаки сервера (Modrinth/локальный `.zip`,
      активный пак с URL/SHA1/require), диалог сети/фаервола.

## 11. Ловушки

- `rules`: `os.name` = `windows|osx|linux`, `os.arch`, `os.version` — **regex**,
  `features` (в MVP все false, кроме, возможно, custom resolution).
- Нативы: не все библиотеки с `natives`; распаковывать только нужный
  classifier, чистить старую папку перед распаковкой.
- Legacy assets (pre-1.7.2, `virtual`/`map_to_resources`) — вне MVP.
- Java: версия обязательна по `javaVersion`, иначе краш на старте.
  Runtime считается установленным только при наличии `bin/java` И маркера
  `.runa-runtime-ok` в каталоге runtime (пишется после chmod-прохода). Без
  маркера манифест перекачивается заново (валидные файлы пропускаются по
  SHA1), чтобы починить оборванную установку/права.
- Classpath: порядок важен; для NeoForge — module path.
- Пути с пробелами/кириллицей; Windows-разделители закладывать сразу.
- Докачка: проверять SHA1, не доверять размеру файла.
- Narrator (legacy, Linux): `text2speech` native `libfliteWrapper.so` линкуется
  к системному `flite` (`libflite.so.1` + голоса). Без него озвучки нет; лаунчер
  печатает предупреждение (`launch::warn_if_narrator_unavailable`).
  **Отложено:** вендорить 4 `.so` (~4.9 МБ) в `assets/flite/linux-x86_64/` +
  `LICENSE` и добавлять путь в `LD_LIBRARY_PATH`/`jna.library.path`.
- GUI: `LaunchSettings` (память) передаётся в
  `Launcher::command_with`/`launch_with`; `-Xmx` добавляется после аргументов
  версии, чтобы перебивать их. Разрешение окна GUI не задаёт
  (`resolution: None`) — его настраивает сам Minecraft; `has_custom_resolution`
  в ядре остаётся для CLI/API.
- GUI: конфиг берётся только из `runa_core::config::Config`
  (`~/.config/runa/config.json`); отдельного `gui.json` больше нет.
  Лог сборки — `<root>/logs/<имя сборки>.log` (`Launcher::log_path`),
  его же читает GUI для живого вывода.
- Сборки: папка сборки — `$XDG_DATA_HOME/runa/instances/<имя>/` (она же
  `game_directory`), внутри создаются `mods/, saves/, config/,
  resourcepacks/, shaderpacks/`. `runa launch <ver>` и `runa neoforge <mc>`
  автоматически создают/используют сборки `vanilla-<ver>` и `neoforge-<mc>`.
  Моды с Modrinth доступны только сборкам с лоадером (vanilla → понятная
  ошибка).
- GUI (cxx-qt): свойства `#[qproperty]` должны быть полями `BackendRust`;
  `toggleX` не должен называться `setX` — иначе конфликт C++ с сеттером
  свойства. В QML-делегате не писать `installed: installed` — это
  самопривязка, переименовывать (`isInstalled: installed`).
- GUI: `cxx-qt-build` добавляет `-fuse-ld=gold` (из Qt) → предупреждение
  компоновщика при сборке GUI. Не ошибка, игнорировать.
- QML-модуль `Runa`: каждый новый `.qml` обязан быть перечислен в `gui/build.rs`
  (`QmlModule::qml_file`), иначе в рантайме `Type X unavailable`. После
  добавления файла — пересборка.
- Каждый QML-файл (кроме Main.qml, где импорт уже есть) должен содержать
  `import Runa 1.0`, иначе QML-singleton `Theme` не виден (`Theme is not defined`).
- `ShapePath` в Qt 6.12: свойства `capStyle`/`joinStyle` (НЕ
  `strokeCapStyle`/`strokeJoinStyle` — таких свойств нет).
- `ShapePath` без `strokeColor`/`strokeWidth` рисует белую обводку 1px по
  контуру (у `PathRectangle` — рамка вокруг glow); для заливок задавать
  `strokeWidth: 0; strokeColor: "transparent"`.
- `RadialGradient` в `ShapePath.fillGradient`: обязательно задавать и
  `centerX/Y`, и `focalX/Y` — без focal центр градиента уезжает в (0,0) Shape
  (в `RAmbient` focal задан).
- `grabToImage` у `ApplicationWindow.contentItem` падает с «item has no QML
  engine»; для скриншотов снимать `stage` (Item с фоном+shell), что и делает
  `RUNA_SCREENSHOT`.
- GUI-бинарник `runa-gui` динамически линкуется с системным Qt 6 (13
  `libQt6*.so.6`) и берёт QML-модули из системного каталога; Qt в бинарь не
  бандлится. Сборка идёт на Arch с Qt 6.12 → в бинарнике символы с версией
  `Qt_6.12`; на системах с более старым Qt (Mint 21/22 = Qt 6.2/6.4) он падает
  (`libQt6QuickControls2.so.6: cannot open...` без пакетов, затем
  `version 'Qt_6.12' not found`) — лечится сборкой из исходников под Qt
  дистрибутива или отдельным Qt ≥ требуемой. Проверка зависимостей —
  `scripts/gui-deps.sh` (ldd + `readelf -V` по `Qt_6.x` + QML-модули
  QtQuick/Controls/... + подсказки пакетов apt/pacman/dnf/zypper); её
  обязательно запускают `install.sh` и `scripts/install.sh` при установке GUI,
  а `build.sh --bundle` кладёт `gui-deps.sh` в релиз и SHA256SUMS. В
  `scripts/install.sh` при отсутствии `gui-deps.sh` (старый релиз) остаётся
  fallback по `ldd`. При правке списка QML-импортов обновлять `QML_MODULES`.
- Шрифт Manrope регистрируется в C++ (`QFontDatabase`, `runa_boot.cpp`) и
  ставится дефолтным через `QGuiApplication::setFont`; в QML `font.family` не
  задавать.
- Tauri не используем: на Linux тянет webkit2gtk (сотни МБ). cxx-qt/QML
  линкует Qt6, который уже есть, и рендерит нативно.
- `runa-core::net` сообщения — только через `i18n::{tr,tf}` (английский ключ →
  русский в `i18n.rs`); в `net.rs`/helper нельзя хардкодить русский текст, иначе
  при смене языка в настройках тексты останутся на старом языке. После
  `apply_language` GUI заново запускает `refresh_net`, чтобы пересобрать
  `NetStatus`/`HelperReport` на новом языке.
- Host firewall: `runa-net-helper` detects firewalld/ufw/iptables/ip6tables; rules
  are always scoped to the `zt*` ZeroTier interface and queried before adding
  (`--query-*`, `ufw show added`, `iptables -C`) so `prepare`/`update-port` never
  duplicate. firewalld gets its own `runa` zone; the previous explicit zone is
  stored and restored on removal. `unprepare` removes rules without restoring
  ZeroTier flags; `reset` removes rules and restores flags. iptables is only used
  when firewalld/ufw are inactive. `runa server net <name>` is the folder-server
  scoped CLI entry; `server start --net` and the port watcher reuse `prepare`/
  `update-port`. New helper strings must go through `tr/tf` + `i18n.rs`.
- M6 helper: без `zerotier-cli`/`nft`/установленного helper статус должен
  показывать понятную ошибку, а не падать; реальные `pkexec`/nftables-проверки
  возможны только в VM с root и ZeroTier. `reset` удаляет только таблицу
  `inet runa_net` и восстанавливает только флаги, изменённые Runa.
- Серверы: фактический порт всегда из `server.properties` (`effective_port`),
  метаданные `runa-server.json`, реестр `server-registry.json` (не путать с
  `servers.json` — это сохранённые адреса «Друзей»). `server new` создаёт
  `online-mode=false` и спрашивает в консоли «You accept Minecraft EULA? [y/n]»:
  `y`/`да` пишет `eula.txt` с `eula=true`, иначе сервер всё равно создаётся без EULA; `server import`
  не перезаписывает `server.properties`, `eula.txt`, миры и моды, но пишет
  `runa-server.json` в папку. `server remove` без `--files` удаляет только
  метаданные Runa и регистрацию, с `--files` — всю папку. `server wipe` /
  `Server::wipe_worlds()` (GUI-кнопка «Сбросить мир» и диалог подтверждения в
  `ServersPage.qml`, worker `wipe_server`, `Backend::wipeServer`) удаляет только
  миры (папки `level-name`, `_nether`, `_the_end` и папки с `level.dat`),
  сохраняя `mods/`, `server.properties`, `eula.txt`, `runa-server.json`; при
  запущенном сервере операция отклоняется. `worlds` в `ServerSnapshot`/JSON
  показывает существующие миры; `RUNA_PAGE=server-wipe` открывает диалог.
- Серверы: `start` foreground наследует stdin (консоль Minecraft), `--detach`
  пишет `logs/runa-server.log` и `.runa-server.pid`; `stop` посылает SIGTERM,
  после `DEFAULT_STOP_TIMEOUT` — SIGKILL; stale PID чистится при следующем
  старте/status. `--net` вызывает helper `prepare` через `pkexec` и сохраняет
  `zerotierPort`; без `--net` CLI только предупреждает о расхождении порта.
- Серверы: ядро (`server::watch_runtime_port`, `apply_opened_port`) следит за
  `logs/runa-server.log` в foreground и через фоновый процесс `runa server
  watch` после `--detach`; строки вида `Starting Minecraft server on *:25565`
  и Open to LAN (`Started serving on …`, `Local game hosted on port …`) парсит
  `parse_opened_port`. Найденный порт сохраняется в `config.zerotierPort`, а
  если helper-state `applied` и порт в правиле отличается, ядро вызывает
  `update-port` через `pkexec` (без ручных `net prepare`/`config set`). Без
  подготовленной сети (или без `--net`) правило не создаётся само, но конфиг
  обновляется; ошибка обновления правила печатается предупреждением и не
  роняет сервер. Watcher detached-режима пишет свой лог в
  `logs/runa-port-watch.log` и завершается, когда PID сервера пропадает.
- Серверы: `runa-core::server::prepare` качает Java runtime по `javaVersion`
  (1.21.1 → `java-runtime-delta`), vanilla `server.jar` с SHA1 или запускает
  NeoForge `--installServer`; для NeoForge команда идёт через
  `@libraries/net/neoforged/neoforge/<v>/unix_args.txt`, `-Xmx` ставится после
  `@user_jvm_args.txt`, чтобы переопределять пользовательскую память.
  Сетевые тесты установки помечены `#[ignore]`.
- Серверы/ресурспаки: `packhost` живёт в памяти GUI, поэтому при аварии/
  перезапуске остаётся stale `resource-pack`; маркер `resourcePackHost` в
  `runa-server.json` + `reconcile_hosted_resource_pack()` (TCP-проба URL)
  автоотключает такой пак при старте GUI/сервера, не трогая внешние URL.
  `prepare` сбрасывает `pack_port` — `prepare_server_network` обязан заново
  открыть порт активного раздатчика или снять пак. Запущенный Minecraft
  читает `resource-pack` только при старте, GUI предупреждает о перезапуске.

## 12. Окружение

- OS: Arch Linux, x86_64.
- Rust: 1.100.1, cargo 1.100.1.
- Java: **не установлена** (нет `java`, нет `/usr/lib/jvm`, нет `JAVA_HOME`).
- sudo недоступен → зависимости только локально/в проекте.
- Qt: **6.12.1** есть в системе (`/usr/lib/cmake/Qt6`, `qmake6`), cxx-qt 0.10
  собирается. webkit2gtk **нет** → Tauri исключён.
- `dist/`, `target/`, `gui/target/` — не трогать вручную, только через
  скрипты/cargo.

## 13. Правила для агента

1. Перед крупными изменениями сверяться с этим файлом и обновлять его.
2. Не добавлять файлы «просто так»; каждая папка/модуль — по делу.
3. Любой новый модуль — регистрировать в file map (раздел 3) и roadmap.
4. Не менять лицензию, имя проекта (`Runa`) и GitHub-пути без запроса.
5. Сетевые интеграционные тесты держать `#[ignore]`.
6. После изменений — `./test.sh` и, если затронута сборка, `./build.sh`.
7. **Публичный текст — только о продукте и изменениях.** В README, GitHub
   releases/тегах, commit messages, PR/issues, публичных комментариях и
   пользовательских сообщениях никогда не упоминать внутренние milestone'ы
   (M0–M6), roadmap, AGENTS.md, внутренние правила/планы и их нумерацию.
   Описывать проект просто (offline Minecraft launcher) и конкретные
   изменения/возможности. Внутренние milestone'ы допустимы только в этом
   файле.
8. **English-first для публичных текстов.** README (новые разделы), release
   notes, commit messages, issues/PR, публичная документация и комментарии в
   коде пишутся на английском; русский — только как дополнительный перевод
   или для внутренних заметок. Не делать русский основным языком публичных
   изменений.
9. **GUI — всегда в первую очередь красиво.** Любые изменения и новый GUI-код
   (окна, вкладки, страницы, диалоги, контролы, состояния) делаются по §15:
   максимально анимированно, иммерсивно и визуально премиально, а не
   «рабочий минимум». Сначала красота и анимации, потом остальное.

## 14. «Друзья» / ZeroTier

Цель: дать играть с друзьями через приватную сеть ZeroTier без проброса
портов, без публичного IP и без общего аккаунта. ZeroTier — **внешняя
зависимость**: Runa проверяет, объясняет и настраивает, но не бандлит его.

### Название и UI

- Верхняя вкладка называется **«Друзья»**, не «Сеть».
- Внутри: статус ZeroTier, приглашение друга, сохранённые сервера и кнопка
  **«Локальная сеть и безопасность»** для продвинутых настроек.
- «Сервера» — подраздел/кнопка внутри «Друзей», а не главный раздел.
- Перед любым изменением системы — явное окно: Runa покажет, что именно
  меняет, зачем и какие порты открывает. Без подтверждения — ничего не делать.
- После настройки — зелёный статус, адрес для подключения и кнопка
  «Скопировать». Всегда доступна кнопка «Сбросить настройки Runa».

### Архитектура

- `runa-core::net` — только чтение статуса: поиск `zerotier-cli`, разбор
  `info -j` и `listnetworks -j`, сеть, IP, интерфейс, PRIVATE/PUBLIC,
  маршруты, `allowDefault`/`allowGlobal`.
- `crates/net-helper` — отдельный привилегированный бинарь
  `runa-net-helper`; фиксированные подкоманды, без произвольного shell.
- Установка helper: `/usr/local/libexec/runa/runa-net-helper`, режим 755, без
  setuid. Ставится только по желанию: `scripts/install.sh` спрашивает отдельно
  (или флаги `--helper`/`--no-helper`); скрипт сам вызывает `sudo` для системных
  путей. GUI тоже опционален: отдельный вопрос или `--gui`/`--no-gui`.
- MVP-авторизация: `pkexec runa-net-helper ...` (это уже polkit). Позже —
  D-Bus-сервис с собственным polkit-action `io.github.hexas1x.runamc.network`.
- `gui/src/backend.rs`/`worker.rs` — асинхронный статус, prepare/reset,
  QObject-свойства; `gui/qml/FriendsPage.qml` — вкладка «Друзья».
- CLI: `runa net status|join|prepare|update-port|reset|access` для отладки; GUI не
  зависит от CLI-вывода и вызывает helper напрямую через `pkexec`.
  `net status` при недоступном без root nftables повторяет helper `status`
  через `sudo`/`pkexec`, чтобы показать реальную таблицу; `--json` не
  элевирует и не запрашивает пароль.
- `scripts/install.sh` ставит helper только после отдельного вопроса (или
  `--helper`) в `/usr/local/libexec/runa`; `--no-helper` пропускает его.
  `./install.sh` (локальная сборка) ставит helper по умолчанию, `--no-helper`
  отключает. `find_net_helper` ищет `RUNA_NET_HELPER`, рядом с бинарём
  (`<prefix>/libexec`), в `~/.local/libexec`, затем в `/usr/local/libexec`.

### Что проверять

- ZeroTier установлен, сервис запущен, узел ONLINE.
- Есть выбранная сеть; network ID хранится в конфиге.
- Статус сети: `OK`, `ACCESS_DENIED`, `REQUESTING_CONFIGURATION`.
- Тип сети: `PRIVATE` или `PUBLIC` (поле `type` в `listnetworks -j`).
- Назначенный ZeroTier-IP и имя интерфейса `zt*`.
- `allowDefault`, `allowGlobal`, `allowManaged`.
- Managed routes: особенно маршруты в домашнюю LAN (`192.168.x.0/24`).
- Несколько сетей: трогать только выбранную, остальные показывать, но не менять.
- Состояние правил Runa в nftables и актуальность порта Minecraft.

### Подкоманды helper

- `status` — безопасное чтение состояния.
- `join --network <id>` — подключить выбранную сеть.
- `prepare --network <id> --port <port>` — проверить PRIVATE/OK/IP, выключить
  `allowDefault` и `allowGlobal`, применить правила фаервола.
- `update-port --port <port>` — обновить порт Minecraft без пересоздания сети.
- `pack-port --port <port>` — открыть/закрыть (`0`) дополнительный TCP-порт
  раздатчика ресурспаков в nftables (`HelperState.pack_port`) и host-фаерволе
  без изменения порта Minecraft, интерфейса и флагов ZeroTier.
- `reset` — удалить таблицу Runa, правила host-фаервола (firewalld/ufw/iptables)
  и вернуть настройки ZeroTier, которые меняла Runa.
- `unprepare` — удалить только правила фаервола (nftables + host-фаервол), не трогая
  флаги ZeroTier; состояние помечается `applied=false`.
- `grant-access` — выдать вызывающему пользователю (PKEXEC_UID/SUDO_UID)
  постоянное чтение `/var/lib/zerotier-one/authtoken.secret` через
  `setfacl -m u:<uid>:r` (и `x` на каталог, если нужно). Требует root
  (pkexec); uid 0 отклоняется; при отсутствии setfacl — понятная ошибка/manual.
- `status` также сообщает `authtoken: {path, readable}`; при нечитаемом
  authtoken `runa-core::net` ставит `needsRoot: true` и не считает это
  ошибкой: GUI показывает уведомление с кнопкой «Grant access» (диалог
  подтверждения + pkexec), CLI — подсказку `runa net access`.
- Проверки helper: network ID — 16 hex; порт — 1..65535; интерфейс брать
  только из `zerotier-cli`; не принимать произвольные пути/команды.
- Изменения атомарные; при ошибке — откат. Действия писать в journald/stdout
  helper, чтобы их можно было проверить.

### Фаервол (Linux, nftables + firewalld/ufw/iptables)

- Host firewall detection: `firewall-cmd` (active via `--state`), `ufw` (active via
  `status`), `iptables`/`ip6tables` (`-S INPUT` has rules or DROP/REJECT policy).
  `iptables`/`ip6tables` are only considered when firewalld and ufw are inactive,
  since those managers own the iptables ruleset.
- `prepare` applies rules to every active firewall strictly for the ZeroTier
  interface (`zt*`): firewalld gets a dedicated `runa` zone with the interface and
  `<port>/tcp` added permanently (previous explicit zone remembered in
  `HelperState.firewalld_previous_zone`); ufw gets
  `allow in on <zt*> to any port <port> proto tcp`; iptables/ip6tables get
  `-I INPUT 1 -i <zt*> -p tcp --dport <port> -j ACCEPT`.
- No duplicates: firewalld uses `--query-interface`/`--query-port`, ufw checks
  `show added`, iptables uses `-C`. Removing loops iptables `-D` until `-C` fails.
- `update-port` removes old host-firewall rules for the old port and re-applies for
  the new one; `unprepare`/`reset` remove all recorded + detected firewall rules
  and the nft table. Failures roll back nft, host-firewall changes and ZeroTier
  flags; `firewall_manual` prints manual commands on error.
- `runa server net <name> [--port] [--network] [--remove] [--json]` is the
  server-scoped CLI entry for folder servers; `runa net unprepare` (short `-Zo`)
  removes rules globally without restoring ZeroTier flags. `server start --net`
  and port watcher go through the same helper `prepare`/`update-port`.

- Отдельная таблица `inet runa_net`, не менять глобальную policy и чужие ruleset.
- Цепочка input: match `iifname "<zt-if>"`; разрешить `ct state
  established,related`; разрешить TCP-порт Minecraft; при необходимости ICMP;
  остальное входящее на `zt*` — drop.
- Не блокировать управляющий трафик ZeroTier: он идёт по физическому
  интерфейсу (UDP 9993), а не по `zt*`; проверить на реальной системе.
- Open to LAN: порт случайный, ловить в логе игры строку вида
  `Started serving on <port>` и обновлять правило. Для выделенного сервера —
  порт 25565 или значение из конфига.
- Если `nft` нет или правила не применились — показать ручную инструкцию,
  не делать вид, что защита включена.
- `reset` удаляет только таблицу Runa; настройки ZeroTier возвращать только
  те, которые меняла Runa.
- Windows/macOS — отдельные backend'ы позже; в MVP только Linux.

### Безопасность и ограничения

- `PUBLIC`-сеть: автоматическую настройку запретить, показать красное
  предупреждение и ссылку в Central. Сделать сеть приватной локально нельзя.
- `ACCESS_DENIED`: показать node ID друга и объяснить, что владелец сети
  авторизует его в Central.
- Managed route в домашнюю LAN: предупредить; автоматически не удалять без
  Central API.
- Фаервол Runa защищает только этот ПК; у друга Runa должна применить свои
  правила. Оффлайн-Minecraft всё равно не проверяет личность: ник можно
  подделать, ZeroTier даёт только сетевой доступ.
- Не открывать UPnP и не пробрасывать порт в интернет.
- Централизованные flow rules, приватность и авторизацию друзей можно
  автоматизировать только через Central API (токен, возможно платный план);
  это не MVP. Токен нельзя хранить в обычном конфиге — только keyring.
- Лицензии: ZeroTier One agent/core — MPL 2.0; controller — source-available
  nonfree; Central — проприетарный SaaS; libzt — BSL 1.1. Поэтому только
  внешняя интеграция через установленный `zerotier-one`/`zerotier-cli`,
  без бандлинга и без линковки `libzt`.

### Конфиг (планируемые ключи)

- `zerotierNetwork` — выбранный network ID.
- `zerotierPort` — порт Minecraft, по умолчанию 25565; Open to LAN обновляет
  его на время сессии.
- `zerotierAutoPrepare` — применять ли правила автоматически после
  подтверждения пользователя.
- Секреты и API-токены в обычный JSON не писать; только keyring.

### Этапы реализации

1. [x] `runa-core::net` + read-only диагностика в GUI: статус, сети, IP,
   PRIVATE/PUBLIC, маршруты. Без root и без изменений.
2. [x] `crates/net-helper` + установка по вопросу установщика (sudo
   запрашивается сам, `--no-helper` для отказа): `status`, `join`, `prepare`,
   `update-port`, `reset`; `pkexec`; nftables; откат.
   Состояние helper — `/var/lib/runa/net-state.json`.
3. [x] GUI-вкладка «Друзья»: статус, приглашение, кнопки подготовки/сброса,
   сохранённые сервера, переход в «Локальная сеть и безопасность».
4. [x] Автоподхват порта Open to LAN и адрес для подключения (по строке лога
   игры `Started serving on <port>` / `Local game hosted on port <port>`,
   подтверждение один раз за игровую сессию при `zerotierAutoPrepare`).
5. [ ] Позже: Central API (flow rules, приватность, авторизация), Windows/macOS,
   D-Bus polkit-action.

Реализация:
- ядро — `crates/core/src/net.rs` (`fetch_status`, `fetch_helper_report`,
  `parse_info`, `parse_networks`, `parse_lan_port`, `SavedServer`,
  `load_servers`/`save_servers`); системные тесты без ZeroTier/root не
  запускаются, парсеры покрыты unit-тестами;
- helper — `crates/net-helper/src/main.rs`, строгие подкоманды clap
  (`status`, `join`, `prepare`, `update-port`, `reset`, `grant-access`),
  глобальный `--lang auto|en|ru` (сообщения helper через `runa_core::i18n`,
  worker/CLI/core передают активный язык), валидация network ID/порта/интерфейса,
  nft-таблица `inet runa_net`, откат при ошибке, ACL-доступ к authtoken,
  unit-тесты с поддельными `zerotier-cli`/`nft`;
- CLI — блок `Command::Net` в `crates/cli/src/main.rs`;
- GUI — `gui/src/backend.rs` (свойство `netJson`, invokables, tail лога для
  Open to LAN), `gui/src/worker.rs` (`NetRequest`/`net_action`), вкладка
  `gui/qml/FriendsPage.qml` в `Main.qml` (верхние вкладки «Сборки»/«Друзья»).

### Критерии готовности

- `runa-core::net` корректно разбирает `info -j`/`listnetworks -j` и не падает
  без ZeroTier.
- Вкладка «Друзья» показывает статус без root.
- `prepare` через polkit включает только TCP-порт Minecraft на `zt*` и
  выключает default/global для выбранной сети.
- `PUBLIC`-сеть блокируется с понятным объяснением.
- `reset` убирает правила Runa и не ломает другие сети/фаервол.
- Есть тесты парсинга JSON и проверки аргументов helper; системные тесты —
  `#[ignore]` и только в VM.
- Обновлены README/AGENTS, `./test.sh` и сборка проходят.

### Не делать в M6

- Не бандлить ZeroTier/libzt и не линковать их в Runa.
- Не открывать порт в интернет через UPnP.
- Не выполнять произвольные `sudo`/shell-команды из GUI.
- Не менять публичную сеть/flow rules без явного Central API-решения.
- Не хранить API-токены в открытом конфиге.
- Не трогать чужие nftables-таблицы и глобальную policy.

## 15. GUI

**Главное правило:** любой GUI-код и любая его модификация (новые окна, вкладки,
страницы, диалоги, контролы, состояния, переходы) делаются в первую очередь
**максимально красиво, анимированно и иммерсивно** — как нативный премиальный
лаунчер, а не «рабочий минимум». Функциональность и технические ограничения —
после красоты. Не оставлять временный/простой UI: каждый экран — современное
игровое лобби с аккуратной типографикой, единым стилем, мягким блюром и
плавными GPU-анимациями. Лёгкость обязательна: < 60 МБ ОЗУ в простое,
стабильные 60/120+ FPS на Wayland/NVIDIA.

### Визуальный стиль

- Безрамочное окно с кастомным титлбаром, компактный левый сайдбар
  («Сборки», «Моды», «Друзья», «Настройки»), лобби с акцентом на выбранную
  сборку, крупной кнопкой запуска и фоном с мягким блюром.
- Тёмная палитра (`#121316` / `#1A1C22`), полупрозрачные карточки, скругления
  10–16, тонкие `1px` границы, единый акцент. Все цвета, отступы, радиусы,
  тайминги и пружины — только из синглтона `Theme` (`gui/src/theme.rs`,
  `Theme.accent` из `config.accent`); не хардкодить цвета и координаты.
- Никаких системных виджетов без стилизации: кастомные кнопки/поля/карточки
  на `Rectangle` + `HoverHandler` + `TapHandler` + `Text`; состояния
  hover/press/focus/checked всегда анимированы.
- Функциональная чистота: удобный поиск модов (Modrinth), быстрый доступ к
  папке сборки, читаемый живой лог. Никаких донатных вкладок, валют, лутбоксов,
  рекламы и телеметрии.

### Qt/QML

- Импорты без версий: `import QtQuick`, `import QtQuick.Controls`,
  `import QtQuick.Layouts`, `import QtQuick.Effects`. Каждый QML-файл (кроме
  `Main.qml`, где импорт уже есть) обязан содержать `import Runa 1.0`.
- Qt 6.12 LTS: `MultiEffect` из `QtQuick.Effects` для блюра/теней/свечения;
  адаптивность — `FlexboxLayout`/`RowLayout`/`ColumnLayout` с
  `Layout.fillWidth`/`fillHeight`; только `anchors` и Layouts.
- Каждый новый `.qml`/ассет регистрировать в `gui/build.rs`
  (`QmlModule::qml_file`); после добавления — пересборка. При правке списка
  QML-импортов обновлять `QML_MODULES` в `scripts/gui-deps.sh`.
- Шрифт Manrope уже в qrc и регистрируется в C++; в QML `font.family` не задавать.
- cxx-qt: `#[qproperty]` — поля `BackendRust`; методы не называть `setX`; в
  делегатах избегать самопривязок (`installed: installed` → `isInstalled: installed`).
- Тяжёлые второстепенные экраны — `Loader` с `asynchronous: true`.

### Анимации

- Любое взаимодействие (наведение, нажатие, переключение вкладок,
  появление/закрытие модалок, смена страниц, списки) сопровождать плавными
  GPU-анимациями: `Behavior on`, `NumberAnimation` 150–250 мс `Easing.OutCubic`,
  `SpringAnimation` для индикаторов/пружин.
- Пружины в QML: `spring`/`damping` безразмерные (spring ~10–26, damping
  ~0.5–1.0, `mass: Theme.springMass`); SI-значения вроде 900/27 ломают интегратор.
- Тайминги/пружины — только токены `Theme` (`durFast/Mid/Slow/Expressive`,
  `springFast*`, `spring*`, `springSoft*`, `springBounce*`).
- Списки: `add/remove/displaced` transitions; плавный скроллбар; переходы
  страниц fade-through+scale; кнопки — ripple/state layers. Сохранять и не
  упрощать существующие анимации, включая `RSplash.qml` «Ignition» (~2.5 с) и
  reveal-shell.

### Производительность и граница

- QML — только декларативный слой отображения. Сеть, файлы, Modrinth,
  ZeroTier/helper и запуск JVM — в `runa-core` и `gui/src/worker.rs` (tokio).
- Большие динамические списки (каталог модов, версии, поток лога) передавать
  через нативные `QAbstractListModel` в cxx-qt, а не гигантские JSON-строки,
  чтобы `ListView`/`GridView` рендерили только видимые элементы.

### Запреты

- Наследие Qt5: `QtGraphicalEffects`, `GaussianBlur`, `DropShadow`, импорты с
  номерами версий (`import QtQuick 2.15`).
- `MultiEffect` (блюр) внутри делегатов `ListView`/`GridView` — только на
  статичный фон окна/подложку модалок.
- Бизнес-логика, циклы, парсинг JSON/логов на JavaScript в QML.
- Хардкод координат (`x`, `y`) и цветов.
- Своя система сборки: только `cargo` + `gui/build.rs` (`cxx-qt-build`), без
  CMake/`.pro`.
- Tauri/webkit; `runa-core`/`runa-cli` не зависят от Qt/GUI-крейтов.

### Кит и проверка

- Кит (`gui/qml/`, плоско): `RButton`, `RIconButton`, `RTextField`, `RSwitch`,
  `RSlider`, `RCard`, `RBadge`, `RProgressBar`, `RSpinner`, `RSelect`,
  `RSegmented`, `RDialog`, `RToast`, `RNavItem`, `RBuildCard`, `RAmbient`,
  `RIcon` (векторные `Shape`+`PathSvg` 24×24, без SVG-файлов), `RSplash.qml`.
  Страницы: `Main`, `HomePage`, `LibraryPage`, `ModsPage` (единый «Контент»
  для модов/ресурспаков/шейдеров), `FriendsPage`, `ServersPage` (включая
  диалоги ресурспаков сервера), `SettingsPage`.
- `QtQuick.Dialogs` (`FileDialog`) используется в `ModsPage.qml` и
  `ServersPage.qml`; модуль `QtQuick/Dialogs` входит в `QML_MODULES`
  (`scripts/gui-deps.sh`).
- Строки UI — через `qsTr()` + `gui/i18n/runa_ru.ts` (`.qm` собирается
  `lrelease6` в `build.rs`); смена языка — `Backend.applyLanguage` +
  `QQmlEngine::retranslate()`.
- Любая правка GUI проверяется скриншотами: `QT_QPA_PLATFORM=offscreen`,
  `RUNA_PAGE` (`home|library|content|mods|mods-installed|resourcepacks|resourcepacks-installed|shaders|shaders-installed|friends|servers|server-create|server-import|server-remove|server-wipe|server-mods|server-net|server-start|server-resourcepacks|server-resourcepack-offer|settings|create|log|remove|toast|splash`),
  `RUNA_SCROLL`, `RUNA_SCREENSHOT`, `RUNA_SCREENSHOT_AT`, `RUNA_FRAME=qt|gtk`,
  `RUNA_NO_SPLASH`. Новые экраны/состояния добавлять в `RUNA_PAGE`, чтобы их
  можно было так проверить; при ошибках QML — `QT_FORCE_STDERR_LOGGING=1`.
- Готчи Qt: `ShapePath` — `capStyle`/`joinStyle` (не `strokeCapStyle`/
  `strokeJoinStyle`); без `strokeColor`/`strokeWidth` рисует белую обводку;
  `RadialGradient` в `ShapePath.fillGradient` требует и `centerX/Y`, и
  `focalX/Y`; `grabToImage` у `ApplicationWindow` падает — снимать `stage`.
- `VersionInfo` (`runa-core::launcher`) в JSON отдаётся с camelCase-полями
  `id`, `kind`, `releaseTime` (тип версии — именно `kind`: `release`,
  `snapshot`, `old_alpha`, `old_beta`; полей `type`/`release` нет). QML-фильтр
  списка версий должен проверять `kind === "release"`, иначе `versionChoices`
  пуст и селект навсегда показывает «Loading version list…». При позднем
  приходе `versionChoices` селектам нужно выставлять `currentIndex = 0`
  (`onVersionChoicesChanged`), иначе `RSelect` остаётся с `currentIndex: -1`
  и тоже рисует placeholder.
- `RSegmented` сам не меняет `currentIndex`: он только шлёт `activated(index)`.
  Каждый потребитель обязан подключить `onActivated: function (index) {
  currentIndex = index; }` (или обновить свою модель, если `currentIndex`
  привязан к бэкенду), иначе сегменты «не нажимаются» — клик есть, а подсветка
  и выбор стоят на месте.

## 16. Локальные серверы

Полный функционал есть в ядре (`crates/core/src/server.rs`), CLI
(`crates/cli/src/main.rs`, `ServerAction`/`server_mods`) и GUI-вкладке
«Сервера» (`gui/qml/ServersPage.qml`, `Backend`/`worker` поверх
`runa_core::server`). Метаданные сервера — `runa-server.json` в папке сервера; реестр
`<data root>/server-registry.json` (`имя → путь`), не путать с `servers.json`
(адреса «Друзей»). Фактический порт — `effective_port()` из
`server.properties`. Все строки — через `tr`/`tf` + `i18n.rs`.

- **Создание:** `runa server new <name> --version <mc> [--loader vanilla|neoforge]
  [--loader-version V] [-p порт] [-m память] [--no-install]`. Папка
  `<data>/servers/<name>/`: `server.properties` (`online-mode=false`),
  `mods/`, `runa-server.json`. Перед созданием спрашивает в консоли
  `You accept Minecraft EULA? [y/n]`: `y/yes/д/да` → пишет `eula.txt` с
  `eula=true`; иначе сервер всё равно создаётся без `eula.txt` (EOF/пайп = «нет»).
  Флага `--accept-eula` нет. `--no-install` — только метаданные; без него
  `Server::prepare` ставит файлы.
- **Импорт:** `runa server import <name> <path> [--version] [--loader]
  [--loader-version] [--port] [--memory]` — определяет порт из
  `server.properties`, NeoForge по `libraries/net/neoforged/neoforge/<v>/unix_args.txt`,
  пишет `runa-server.json` и регистрирует путь; файлы сервера, `eula.txt`,
  миры и моды не перезаписывает.
- **Установка (`Server::prepare`):** Java runtime по `javaVersion`; vanilla —
  `downloads.server` из version JSON → `server.jar` с SHA1; NeoForge —
  headless `--installServer` (создаёт `launcher_profiles.json`), запуск через
  `@libraries/net/neoforged/neoforge/<v>/unix_args.txt nogui`, `-Xmx` ставится
  после `@user_jvm_args.txt`. Сетевые тесты установки — `#[ignore]`.
- **Запуск/управление:** `start <name> [-m N] [--detach] [--net]`, `stop <name>`,
  `status <name> [--json]`, `info <name> [--json]`, `list [--json]`,
  `remove <name> [--yes] [--files]`. Foreground наследует stdin/stdout/stderr
  (консоль Minecraft) и пишет `logs/runa-server.log`; `--detach` — PID в
  `.runa-server.pid`, лог в файл. `stop`: SIGTERM, затем SIGKILL через
  `DEFAULT_STOP_TIMEOUT`; stale PID чистится при старте/status. `remove` без
  `--files` удаляет только метаданные и регистрацию, с `--files` — всю папку.
- **Моды:** `runa server mods <name> list|search <q> [-l N]|add <slug>|
  add-file <path>|add-folder <dir>|remove <file>|dir`. `add` — Modrinth API v2 под версию MC и
  лоадер сервера (`neoforge`) с проверкой SHA1; `add-file`/`add-folder` копируют локальный
  `.jar` в `mods/`; `remove` удаляет по имени файла. Vanilla → понятная ошибка
  (нужен лоадер); поддерживаются только vanilla и NeoForge (Fabric/Forge нет).
  После изменения модов запущенный сервер нужно перезапустить.
- **Сеть:** `runa server net <name> [-p port] [-n network] [--remove] [--json]` —
  helper `prepare`/`unprepare` для порта сервера. `start --net` сам вызывает
  `prepare` через `pkexec` и сохраняет `zerotierPort`; без `--net` CLI только
  предупреждает о расхождении порта. В foreground и через скрытый watcher
  `runa server watch` (для `--detach`) ядро следит за логом
  (`parse_opened_port`: `Starting Minecraft server on *:25565`, Open to LAN),
  обновляет `config.zerotierPort`; если helper-state `applied` и порт в правиле
  отличается — вызывает `update-port` через `pkexec`. Без подготовленной сети
  правило само не создаётся. Ошибка обновления правила — предупреждение, сервер
  не падает. Watcher пишет `logs/runa-port-watch.log` и завершается, когда PID
  сервера пропадает.
- **Фаервол/сеть:** правила helper описаны в §14 — nftables `inet runa_net` +
  firewalld/ufw/iptables, только интерфейс `zt*`, без дублей; `unprepare` не
  возвращает флаги ZeroTier, `reset` возвращает.
- **Раздача с ПК:** `runa-core::packhost::PackHost` — минимальный HTTP/1.1
  сервер только для одного файла по `/resourcepack.zip` (GET/HEAD,
  `Content-Length`, без листинга и произвольных путей). Хост URL выбирается
  так: ZeroTier-IPv4 выбранной/первой готовой сети → LAN-IPv4 через UDP-route
  → `127.0.0.1` (с предупреждением). Порт 0 = свободный. GUI: в диалоге
  «Предложить ресурспак» режим «Раздавать с этого ПК» (по умолчанию) запускает
  раздачу, показывает URL, копирование и остановку; `stop`/«Выключить»/смена
  пака снимают `resource-pack` и гасят сервер. Backend-свойства:
  `serverResourcePackHostUrl/File/Server/Busy`, invokables
  `startServerResourcePackHost(name, file, require)` и
  `stopServerResourcePackHost()`. Если helper-state `applied`, старт/стоп
  раздатчика через `pkexec` вызывает helper `pack-port` для фактического порта
  (и `0` при остановке), чтобы nftables-правило пропускало HTTP только пока
  пак раздаётся; `serve` в CLI делает то же. При закрытии окна `onClosing`
  вызывает `shutdownPackHost()`, который сразу снимает `resource-pack` с
  мёртвого URL; `prepare` сбрасывает `pack_port` (update-port сохраняет), а
  `prepare_server_network` после `prepare` заново открывает порт активного
  раздатчика; если не вышло — снимает пак и возвращает ошибку. При старте
  раздатчика `runa-server.json` получает маркер `resourcePackHost: {file, url}`
  (`set_hosted_resource_pack`). Старт GUI и запуск сервера (ядро/CLI)
  проверяют маркер: если URL совпадает с `server.properties`, а TCP-порт
  раздатчика не отвечает, пак автоматически отключается
  (`require-resource-pack=false`, маркер снимается) с уведомлением; внешние
  публичные URL не трогаются. При смене пака на запущенном сервере GUI
  показывает предупреждение о перезапуске.
- **GUI («Сервера»):** пункт сайдбара в группе «Сеть» рядом с «Друзьями»
  (`ServersPage.qml`). Покрывает список/выбор, `new` (EULA-тумблер, установка
  сразу или только метаданные), `import` (все overrides), `remove` с выбором
  `--files`, `start` (память, `--net`, автоустановка при необходимости),
  `stop`, `status` (PID/занятость), EULA-принятие, открытие папок, моды
  (Modrinth search/install, локальный `.jar`, удаление), ресурспаки сервера
  (диалог: активный пак из `server.properties` с URL/SHA1/Required, отключение,
  Modrinth поиск/установка, локальная библиотека `.zip`, добавление через
  `FileDialog`, удаление, предложение пака с публичным http(s) URL и
  переключателем require) и `server net`
  (prepare с опциональными сетью/портом, remove). Запуск из GUI идёт через
  `Server::spawn_managed`: stdin/stdout/stderr пайпатся, лог пишется в
  `logs/runa-server.log` построчно, команды уходят в stdin через
  `ManagedServer::send_command`, порт-вотчер работает как в CLI. Backend
  (`serversJson`, `serverLogText`, `serverConsole`, `serverModsJson`,
  `serverModResultsJson`, `serverResourcePacksJson`,
  `serverResourcePackResultsJson`, `serverResourcePackUrl/Sha1/Required`,
  `serverResourcePacksBusy`, `selectedServer`, `serverBusy*`) обновляет данные
  по событиям `worker`; лог дочитывается в `Backend::tail_server_log` (хвост
  ограничен 120k символов). Ядро также отдаёт `Server::snapshot()`,
  `eula_accepted()`/`accept_eula()`, `prepare_server_network()` /
  `unprepare_server_network()`; `ServerSnapshot` — общий JSON для CLI `--json`
  и GUI.
- **Тесты:** `server::tests` (создание/EULA/импорт/команда запуска/порт/PID,
  `mods` (ручное добавление и проверка лоадера). После изменений — `./test.sh`
  и `./build.sh`.

