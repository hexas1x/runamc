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
├── build.sh                # сборка → dist/runa
├── test.sh                 # fmt + clippy + tests
├── install.sh              # установка dist/runa + dist/runa-gui → ~/.local
├── scripts/
│   └── install.sh          # standalone-установка CLI из GitHub release (curl | sh)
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
│   └── cli/                # runa-cli → бинарь `runa`
│       ├── Cargo.toml
│       └── src/main.rs     # clap-каркас, подкоманда info
├── gui/                    # опциональный GUI (не член workspace, свой Cargo.lock)
│   ├── Cargo.toml          # cxx-qt 0.10 + Qt 6, path-dep на runa-core
│   ├── build.rs            # QmlModule "Runa" (qml + backend.rs)
│   ├── qml/                # Main.qml (сборки/моды/настройки/лог), RButton.qml,
│   │                       # RVersionRow.qml
│   └── src/                # main.rs, backend.rs (QObject: сборки, Config,
│                           # моды), worker.rs (tokio: установка/запуск/Modrinth)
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
pacman-style синтаксис: `-I` info, `-V[solj]` versions, `-X[j]` inspect,
`-S[dn]` install, `-L[dn]` launch, `-N[dn]` neoforge, `-C[j]` config
(`-Cs` set, `-Cp` path), `-B` сборки (`-Bl[j]` list, `-Bn`, `-Bi[j]`,
`-Br[y]`, `-Bp[dn]`, `-Bm...` mods). Короткие флаги значений: `-r` root,
`-p` jobs, `-u` user, `-v` версия сборки, `-l` loader/limit. Полный
канонический синтаксис сохранён: `runa info`, `runa versions [--snapshots] [--old] [--latest] [--json]`,
`runa inspect <version> [--json]`, `runa install <version> [--root DIR]
[--no-assets] [--jobs N] [--dry-run]`, `runa launch <version> [--user NAME]
[--root DIR] [--jobs N] [--no-assets] [--dry-run]`, `runa neoforge <mc>
[--loader V] [--user NAME] [--root DIR] [--jobs N] [--no-assets] [--dry-run]`.
Паипы (`| head`) не роняют процесс — `BrokenPipe` проглатывается.

**Конфиг (общий для CLI и GUI):** `$XDG_CONFIG_HOME/runa/config.json`
(`~/.config/runa/config.json`), ключи `root, user, memoryMb, width, height,
jobs, withAssets, snapshots`. CLI: `runa config [--json]`,
`runa config set <key> <value>`, `runa config path`. `--root`/`--user` у
команд — разовые переопределения конфига.

**Данные:** `$XDG_DATA_HOME/runa` (`~/.local/share/runa`), переопределяется
`root` в конфиге или `--root`. Внутри: `versions/`, `libraries/`, `assets/`,
`runtime/`, `logs/`, `instances/<имя сборки>/`.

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
./build.sh                    # release → dist/runa
./build.sh --debug            # debug
./build.sh --clean            # cargo clean + build
./build.sh --target <triple>  # кросс-сборка
./test.sh                     # fmt + clippy + tests
./test.sh --fix               # автоисправления
./build.sh --gui              # + GUI → dist/runa-gui (Qt 6, cxx-qt)
./install.sh                  # установить dist/runa + dist/runa-gui в ~/.local
./install.sh --uninstall      # удалить установленные файлы
./scripts/install.sh          # скачать CLI из GitHub release и поставить в ~/.local
curl -fsSL https://raw.githubusercontent.com/hexas1x/runamc/main/scripts/install.sh | sh
cargo run -p runa-cli -- info # запуск из исходников
(cd gui && cargo build --release)  # только GUI
./dist/runa-gui              # GUI; RUNA_ROOT=... — каталог данных
./dist/runa-gui 1.21.4 --user Steve --no-assets  # авто-старт версии (отладка)
```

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
      ремейка (M5).
- [ ] **M4 — Fabric/Forge**, импорт `.minecraft`, portable-режим.
  - [x] XDG-пути + общий конфиг CLI/GUI (`~/.config/runa/config.json`)
  - [x] сборки (`instance.rs`): папка на сборку, лоадер, запуск
  - [x] моды с Modrinth (`mods.rs` + `runa instance mods ...`), ручное
        добавление `.jar` (`add-file`, `dir`), ограничение vanilla-сборок
  - [x] GUI: создание/выбор/удаление сборок, диалог модов как в Prism
        (поиск, список выбранных, подтверждение, пакетная установка,
        удаление, открыть папку `mods/`), общие настройки, живой лог
  - [ ] Fabric/Forge, импорт `.minecraft`, portable-режим
- [ ] **M5 — крупный ремейк GUI**: новая архитектура интерфейса поверх
      `runa-core` (инстансы, профили, моды, i18n, иконки, тема, анимации).
      Текущий `gui/` считается черновиком: его QML и часть backend-слоя
      будут переписаны, API ядра (`Launcher`, `LaunchSettings`) сохраняется.

## 11. Ловушки (чеклист)

- `rules`: `os.name` = `windows|osx|linux`, `os.arch`, `os.version` — **regex**,
  `features` (в MVP все false, кроме, возможно, custom resolution).
- Нативы: не все библиотеки с `natives`; распаковывать только нужный
  classifier, чистить старую папку перед распаковкой.
- Legacy assets (pre-1.7.2, `virtual`/`map_to_resources`) — вне MVP.
- Java: версия обязательна по `javaVersion`, иначе краш на старте.
- Classpath: порядок важен; для NeoForge — module path.
- Пути с пробелами/кириллицей; Windows-разделители закладывать сразу.
- Докачка: проверять SHA1, не доверять размеру файла.
- Narrator (legacy, Linux): `text2speech` native `libfliteWrapper.so` линкуется
  к системному `flite` (`libflite.so.1` + голоса). Без него озвучки нет; лаунчер
  печатает предупреждение (`launch::warn_if_narrator_unavailable`).
  **Отложено:** вендорить 4 `.so` (~4.9 МБ) в `assets/flite/linux-x86_64/` +
  `LICENSE` и добавлять путь в `LD_LIBRARY_PATH`/`jna.library.path`.
- GUI: `LaunchSettings` (память/разрешение) передаётся в
  `Launcher::command_with`/`launch_with`; `-Xmx` добавляется после аргументов
  версии, чтобы перебивать их. Разрешение включает фичу
  `has_custom_resolution`, иначе `--width/--height` отфильтруются `rules`.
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
- Tauri не используем: на Linux тянет webkit2gtk (сотни МБ). cxx-qt/QML
  линкует Qt6, который уже есть, и рендерит нативно.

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
