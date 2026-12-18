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

## 3. Структура (file map)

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
│       └── src/main.rs     # status/join/prepare/update-port/reset/grant-access + nftables/откат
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
│   │   ├── ModsPage.qml    # Modrinth: поиск/установка/удаление (см. §15)
│   │   ├── FriendsPage.qml # ZeroTier-вкладка (2048 строк логики + новый UI)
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

### Модули `runa-core` (по мере M1)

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
├── mods.rs         [x] Modrinth: поиск, установка по slug, список/удаление
├── net.rs          [x] ZeroTier: статус, сети, IP, PRIVATE/PUBLIC, маршруты,
│                           helper-отчёт, servers.json, Open to LAN порт (M6)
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
`runtime/`, `logs/`, `instances/<имя сборки>/`, `servers.json` (сохранённые
сервера «Друзей»).

**Сборки (Prism-style):** `runa instance list|new|info|remove|launch|mods`,
`runa instance new <name> --version <mc> [--loader vanilla|neoforge]
[--loader-version V]`, `runa instance mods <name> list|search <q>|add <slug>|
add-file <path>|remove <file>|dir`,
`runa instance launch <name> [--user] [--no-assets] [--dry-run]`.
Папка сборки `instances/<name>/` — это и есть game dir: `mods/`, `saves/`,
`config/`, `shaderpacks/` и т.д. Метаданные — `runa-instance.json` (name,
version, loader, loaderVersion). Миры/моды удаляются вместе со сборкой.
Моды качаются с Modrinth API v2 (`api.modrinth.com`) с проверкой SHA1.
GUI интегрируется через `runa_core::launcher::Launcher` / `instance` /
`mods` (линковка библиотеки, не CLI-запросы).

## 4. Пайплайн установки и запуска (ваниль)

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
`merge`, `install_stack`, `plan`. Готчи:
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
# отладочный скриншот страницы (offscreen, сам сохраняет PNG и выходит):
QT_QPA_PLATFORM=offscreen RUNA_PAGE=settings RUNA_SCROLL=560 \
  RUNA_SCREENSHOT=/tmp/runa-settings.png ./dist/runa-gui
```

`RUNA_PAGE`: `home|library|mods|mods-installed|friends|settings|create|log|remove|toast|splash`; `RUNA_SCROLL` —
стартовый `contentY` (страницы на Flickable), `RUNA_SCREENSHOT` — путь PNG,
`RUNA_SCREENSHOT_AT` — задержка снимка в мс (по умолчанию 1400).
`RUNA_PAGE=create` открывает диалог создания сборки. При ошибках QML запускать с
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
      **Текущий GUI — прототип**, не финал: иконки и i18n отложены до
      финального ремейка (M7).
- [ ] **M4 — Fabric/Forge**, импорт `.minecraft`, portable-режим.
  - [x] XDG-пути + общий конфиг CLI/GUI (`~/.config/runa/config.json`)
  - [x] сборки (`instance.rs`): папка на сборку, лоадер, запуск
  - [x] моды с Modrinth (`mods.rs` + `runa instance mods ...`), ручное
        добавление `.jar` (`add-file`, `dir`), ограничение vanilla-сборок
  - [x] GUI: создание/выбор/удаление сборок, диалог модов как в Prism
        (поиск, список выбранных, подтверждение, пакетная установка,
        удаление, открыть папку `mods/`), общие настройки, живой лог
  - [ ] Fabric/Forge, импорт `.minecraft`, portable-режим
- [x] **M5 / M6 — «Друзья» / ZeroTier (MVP Linux)**:
  - [x] `runa-core::net`: проверка ZeroTier, сетей, PRIVATE/PUBLIC, IP, маршрутов
  - [x] `crates/net-helper`: привилегированный helper + `pkexec`/polkit
  - [x] Linux/nftables: правила только для Minecraft на `zt*`-интерфейсе
  - [x] GUI-вкладка **«Друзья»**: статус, приглашение, сервера, локальные настройки
  - [x] автоподхват порта Open to LAN и обновление правила
  - [x] CLI `runa net status|join|prepare|update-port|reset`
  - [ ] позже: Central API, Windows/macOS, D-Bus polkit-action
- [ ] **M7 — финальный ремейк GUI**: новая архитектура интерфейса поверх
      `runa-core` по стандартам из **раздела 15** (инстансы, профили, моды,
      «Друзья», i18n, иконки, `Theme.qml`, GPU-анимации). Текущий `gui/`
      считается черновиком: его QML и часть backend-слоя будут переписаны,
      API ядра (`Launcher`, `LaunchSettings`, `net`) сохраняется.

## 11. Ловушки (чеклист)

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
- M6 helper: без `zerotier-cli`/`nft`/установленного helper статус должен
  показывать понятную ошибку, а не падать; реальные `pkexec`/nftables-проверки
  возможны только в VM с root и ZeroTier. `reset` удаляет только таблицу
  `inet runa_net` и восстанавливает только флаги, изменённые Runa.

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

## 14. M6 — «Друзья» / ZeroTier (MVP Linux реализован)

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
- `reset` — удалить таблицу Runa и вернуть настройки, которые меняла Runa.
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

### Фаервол (Linux, nftables)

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

## 15. M7 — Дизайн-система и стандарты финального GUI (Qt 6.12 + cxx-qt)

Цель ремейка M7: превратить текущий прототип `gui/` (включая сборки, моды и вкладку «Друзья») в **нативный, быстрый и визуально премиальный интерфейс** в духе современных лаунчеров (чистое игровое лобби, размытие, плавные анимации на GPU) при сохранении лёгкости (< 60 МБ ОЗУ в простое, стабильные 60/120+ FPS на Wayland/NVIDIA) и строгой привязки к `runa-core`.

### Визуальный ориентир и UX

- **Композиция лобби (в духе Millida):** безрамочное окно с кастомным заголовком, компактный левый сайдбар («Сборки», «Моды», «Друзья», «Настройки»), главный экран с акцентом на выбранную сборку, фон с мягким блюром и крупную кнопку запуска.
- **Функциональная чистота (в духе XMCL, без перегруза):** удобный поиск и управление модами (Modrinth), быстрый доступ к папке сборки и читаемый живой лог. Никаких донатных вкладок, валют, лутбоксов, рекламы и телеметрии.
- **Палитра и поверхности:** тёмная тема (deep charcoal `#121316` / `#1A1C22`), полупрозрачные карточки со скруглением (`radius: 10–16`), тонкие границы (`1px` полупрозрачный контур) и единый акцентный цвет. Все цвета, отступы и тайминги выносить в общий синглтон `Theme.qml`.

### Делать (стандарты Qt 6.12 и cxx-qt)

1. **Строгий синтаксис Qt 6.12 LTS:**
   - Использовать импорты без версий: `import QtQuick`, `import QtQuick.Controls`, `import QtQuick.Layouts`, `import QtQuick.Effects`.
   - Для размытия фона (glassmorphism), теней и свечения использовать `MultiEffect` из `QtQuick.Effects`.
   - Для адаптивной вёрстки использовать `FlexboxLayout`, `RowLayout` и `ColumnLayout` с `Layout.fillWidth` / `Layout.fillHeight`.
   - Все новые QML-файлы и ассеты обязательно регистрировать в `gui/build.rs` внутри `QmlModule`.

2. **Анимации и кастомные контролы:**
   - Не оставлять стандартные системные виджеты Qt без стилизации. Собирать кастомные кнопки, поля и карточки на базе `Rectangle` + `HoverHandler` + `TapHandler` + `Text`.
   - Любое взаимодействие (наведение, нажатие, переключение вкладок, появление модалок) сопровождать плавными GPU-анимациями: `Behavior on`, `NumberAnimation` (`150–250 мс`, `Easing.OutCubic`) или `SpringAnimation` для индикатора активной вкладки.
   - Для второстепенных тяжелых экранов использовать `Loader` с `asynchronous: true`, чтобы окно лаунчера открывалось мгновенно.

3. **Производительность и граница Rust ↔ QML:**
   - QML — исключительно декларативный слой отображения. Вся работа с сетью, файлами, Modrinth API, ZeroTier (`net-helper`) и запуском JVM остаётся в `runa-core` и `gui/src/worker.rs` (`tokio`).
   - Большие динамические списки (каталог модов, список версий, поток строк лога игры) передавать через нативные модели (`QAbstractListModel` в `cxx-qt`) вместо гигантских JSON-строк и пересоздания массивов в JS, чтобы `ListView`/`GridView` рендерили только видимые элементы.

### Не делать в GUI

- **Не использовать наследие Qt5:** запрещены `QtGraphicalEffects`, `GaussianBlur`, `DropShadow` и импорты с номерами версий (`import QtQuick 2.15`).
- **Не вешать `MultiEffect` (блюр) внутрь делегатов `ListView`/`GridView`:** размытие внутри скроллящихся списков убивает производительность GPU. Блюр применять только к статичному фону окна или подложке модальных окон.
- **Не писать бизнес-логику и циклы на JavaScript внутри QML:** никакой обработки JSON, парсинга логов или вычислений в QML-скриптах.
- **Не хардкодить координаты (`x`, `y`) и цвета:** использовать только `anchors`, `Layouts` и дизайн-токены из `Theme.qml`.
- **Не нарушать правила `cxx-qt` из раздела 11:** не называть методы `setX` (конфликт с сеттерами `#[qproperty]`) и избегать самопривязок в делегатах (`installed: installed`).
- **Не менять систему сборки:** GUI собирается строго через `cargo` + `gui/build.rs` (`cxx-qt-build`), без CMake и `.pro`-файлов.

### Статус ремейка (GUI 0.1.10, зима 2026)

Сделано (проверено скриншотами `RUNA_SCREENSHOT` на offscreen и живым
запуском под Hyprland/Wayland):

- **Каркас окна** (`Main.qml`): безрамочное окно, кастомный титлбар с
  перетаскиванием (`startSystemMove`), кнопки свернуть/развернуть/закрыть,
  левый сайдбар с анимированной полосой активной вкладки, кроссфейд страниц,
  нижний выдвижной журнал, toast, горячие клавиши `Ctrl+1..5`, `Ctrl+L`,
  `Ctrl+N`, `Esc`.
- **Токены**: Rust-singleton `Theme` (`gui/src/theme.rs`) — цвета, радиусы,
  длительности (`durFast/Mid/Slow/Expressive`) и пружины (`springFast*`,
  `spring*`, `springSoft*`, `springBounce*`, `springMass`); `Theme.accent`
  перезаписывается из настроек и сохраняется в `config.json` (ключ `accent`,
  `#rgb`/`#rrggbb`). Каждый QML обязан импортировать `Runa 1.0`.
- **Компонентный кит** (`gui/qml/`, плоско): `RButton`, `RIconButton`,
  `RTextField`, `RSwitch`, `RSlider`, `RCard`, `RBadge`, `RProgressBar`,
  `RSpinner`, `RSelect`, `RSegmented`, `RDialog`, `RToast`, `RNavItem`,
  `RBuildCard`, `RAmbient`, `RIcon` (векторные иконки, без SVG-файлов).
  Все состояния (hover/press/focus/checked) анимированы `Behavior` в духе
  **M3 Expressive**: fast spatial springs, state layers, ripple у кнопок,
  spring-индикаторы навигации/сегментов/переключателей, fade-through+scale
  переходы страниц, list `add/remove/displaced` transitions, плавный
  скроллбар. В QML пружины задаются
  `SpringAnimation { spring: Theme.spr...; damping: Theme.spr...; mass: Theme.springMass }`.
  Важно: в Qt `spring`/`damping` безразмерные (рабочий диапазон ~10–26 и
  0.5–1.0); SI-значения вроде 900/27 дают разнос интегратора — не использовать.
- **Страницы**: `HomePage` (лобби: герой активной сборки, статистика,
  недавние), `LibraryPage` (поиск + сетка + тулбар выбранной сборки),
  `SettingsPage` (профиль + оффлайн-UUID, память с пресетами,
  ассеты/снапшоты/каталог, акцентные цвета, «О программе»; разрешение окна
  и потоки загрузок в UI не настраиваются — размер окна задаёт сам Minecraft),
  `FriendsPage` (переписан визуально, вся ZeroTier-логика сохранена),
  `ModsPage` (поиск Modrinth, мультивыбор, установка выбранных, вкладка
  «Установленные» с удалением и подтверждением). Панель «Настройки запуска»
  из прототипа перенесена в `SettingsPage`.
- **Шрифт**: Manrope (`OFL`) встроен в qrc, регистрируется в C++
  (`runa_boot.cpp`) и становится дефолтным.
- **Локализация**: `runa-core::i18n` читает `language` из конфига или
  системную локаль (`LC_ALL`/`LC_MESSAGES`/`LANG`/`LANGUAGE`): `ru` → русский,
  иначе English. CLI и сообщения backend/worker используют `tr`/`tf`; QML
  использует `qsTr()` с `gui/i18n/runa_ru.ts` (`.qm` собирается `build.rs` через
  `lrelease6` и встраивается в qrc). `SettingsPage` содержит панель «Язык»
  (`Auto`/`English`/`Русский`, `Backend.applyLanguage` → `runa_set_language` +
  `QQmlEngine::retranslate()`).
- **Анимация запуска**: `RSplash.qml` — «Ignition», ~2.5 с нативных анимаций
  (bloom, кольца с орбитальной дугой, плитка-монограмма с бликом, побуквенное
  появление RUNA, линия, тег-line, сканирующая полоска, heartbeat), затем
  кросс-диссолв в shell со стаггером (титлбар/сайдбар/контент). Отключается в
  «Настройки → Внешний вид → Анимация запуска» (`splash` в конфиге). Клик/клавиша
  ускоряет выход; `RUNA_PAGE=splash` + `RUNA_SCREENSHOT_AT` — отладка кадров.
- **Отладка**: `RUNA_PAGE`, `RUNA_SCROLL`, `RUNA_SCREENSHOT`,
  `RUNA_SCREENSHOT_AT`, `RUNA_NO_SPLASH` (см. §9).

Осталось по M7:

- Нативные `QAbstractListModel` вместо JSON→ListModel для версий, модов и
  лога (сейчас списки небольшие, но для каталога Modrinth это следующий шаг).
- Размытие подложки модалок (`MultiEffect` по снимку фона) и тень окна.
- Иконки приложения/трей, portable-режим.
