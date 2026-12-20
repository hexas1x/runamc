# Runa

Offline Minecraft launcher. No Microsoft account required.

[Русский](#ru) · [English](#en)

<a id="ru"></a>
## Русский

Runa запускает ванильный Minecraft и NeoForge без онлайн-аккаунта. Вводишь ник — лаунчер сам скачивает версию, библиотеки, ассеты и Java с официальных серверов Mojang и NeoForge.

Сейчас работает CLI: ваниль, NeoForge, сборки, моды с Modrinth, локальные выделенные серверы и сеть «Друзья» через ZeroTier. GUI на Qt 6 / QML лежит в `gui/`, но пока сырой. Fabric и Forge ещё не поддерживаются.

Локальный сервер — это обычная папка с миром, модами и конфигами. Runa умеет создать её с нуля (`server new`, vanilla или NeoForge), импортировать уже существующую папку (`server import`) и запускать сервер в терминале или в фоне (`--detach`) с остановкой по PID. В GUI вкладка «Сервера» рядом с «Друзьями» покрывает те же возможности: создание и импорт, установку, запуск и остановку, EULA, живой лог с интерактивной консолью, моды Modrinth и локальные `.jar`, сброс миров выбранного сервера и подготовку правил сети. Порт берётся из `server.properties`, а Runa следит за логом запущенного сервера: когда Minecraft сообщает реально открытый TCP-порт (`Starting Minecraft server on …` или Open to LAN), `zerotierPort` в конфиге и правила Runa обновляются автоматически (если сеть уже подготовлена). `--net` при старте явно подготавливает сеть и правила, не требуя ручных `runa net prepare` / `runa config set zerotierPort`.

ZeroTier не входит в Runa: установите `zerotier-one` отдельно. `runa-net-helper` нужен только для игры по сети и ставится по желанию в `/usr/local/libexec/runa/runa-net-helper` (755, без setuid); скрипт сам запросит пароль `sudo`, когда нужна запись в системные папки. Изменения идут через `pkexec` после подтверждения: Runa создаёт отдельную таблицу nftables `inet runa_net`, а если в системе активен firewalld, ufw или iptables/ip6tables — добавляет правило и туда, строго для интерфейса сети ZeroTier (`zt*`) и без дублей. Убрать правила можно через `runa net unprepare` (флаги ZeroTier остаются) или `runa net reset` (с возвратом флагов). Адреса серверов — в `<каталог данных>/servers.json`.

CLI и GUI используют одно ядро и общий каталог данных (`$XDG_DATA_HOME/runa`) и конфиг (`$XDG_CONFIG_HOME/runa/config.json`), поэтому сборки, миры и настройки у них общие.

### Установка

Готовые CLI, GUI и helper из последнего релиза:

```bash
curl -fsSL https://raw.githubusercontent.com/hexas1x/runamc/main/scripts/install.sh | bash
```

Скрипт всегда ставит `runa` в `~/.local/bin`, затем отдельно спрашивает, устанавливать ли GUI (`runa-gui` с ярлыком в меню приложений) и helper для игры по сети. Для неинтерактивной установки есть флаги `--gui`/`--no-gui` и `--helper`/`--no-helper`. Если в выбранном релизе нет GUI или helper, установщик предупредит и поставит доступные компоненты. Версию и каталог можно задать: `--version v0.1.11`, `--prefix /usr/local`, удалить — `--uninstall`. Для helper нужны `nftables` и `polkit`; ZeroTier ставится отдельно. Перед установкой GUI установщик проверяет его зависимости от Qt 6/QML (см. ниже).

### Зависимости GUI (Qt 6 / QML)

`runa-gui` не несёт Qt внутри: релизный бинарник линкуется с системным Qt 6 и берёт QML-модули из системного каталога Qt. Установщик запускает проверку (`scripts/gui-deps.sh`; вручную — `bash scripts/gui-deps.sh ~/.local/bin/runa-gui`) и пишет, чего не хватает и что установить. Сама проверка всегда идёт при установке GUI; CLI `runa` от Qt не зависит.

Linux Mint / Ubuntu / Debian:

```bash
sudo apt install libqt6quickcontrols2-6 libqt6quick6 libqt6quicktemplates2-6 libqt6qml6 \
  qml6-module-qtquick qml6-module-qtquick-controls qml6-module-qtquick-layouts \
  qml6-module-qtquick-templates qml6-module-qtquick-window qml6-module-qtquick-shapes \
  qml6-module-qtqml qml6-module-qtqml-workerscript
```

Arch Linux: `sudo pacman -S qt6-base qt6-declarative`. Fedora: `sudo dnf install qt6-qtbase qt6-qtdeclarative`.

Важно: релизный `runa-gui` собран против Qt 6.12, а в дистрибутивах с более старым Qt (например, Linux Mint 21/22 — Qt 6.2/6.4) он не запустится даже после установки библиотек: при загрузке будет ошибка `version 'Qt_6.12' not found`. Тогда есть два пути:

- собрать GUI из исходников против Qt вашего дистрибутива (см. «Сборка»; нужны `rust`, `qt6-base-dev`, `qt6-declarative-dev`, `qt6-tools-dev` и `qt6-l10n-tools` в Mint/Ubuntu);
- либо поставить Qt не ниже требуемой версии (Qt online installer или `aqtinstall`) и запускать с `LD_LIBRARY_PATH=<qt>/lib QML_IMPORT_PATH=<qt>/qml runa-gui`.

Проверка зависимостей подсказывает эти варианты прямо при установке, а также определяет пакеты для apt/pacman/dnf/zypper.

### Сборка

Нужен Rust stable.

```bash
./build.sh          # release -> dist/runa + dist/runa-net-helper
./build.sh --gui    # + GUI -> dist/runa-gui, нужен Qt 6
./build.sh --bundle # собрать GUI и подготовить все asset'ы релиза в dist/release-v<version>
./install.sh        # поставить runa, runa-gui в ~/.local + helper в /usr/local
./install.sh --no-helper           # без runa-net-helper (без sudo)
./install.sh --prefix /usr/local   # системная установка (sudo запросится сам)
./install.sh --uninstall
./test.sh           # fmt, clippy, тесты
```

### CLI

```bash
runa help
runa launch 1.21.4 --user Steve
runa neoforge 1.21.4 --user Steve

runa instance new "Моя сборка" --version 1.21.4 --loader neoforge
runa instance list
runa instance mods "Моя сборка" search jei
runa instance mods "Моя сборка" add jei
runa instance mods "Моя сборка" add-folder ~/Downloads/mods
runa instance launch "Моя сборка"

runa server new modded --version 1.21.1 --loader neoforge
runa server start modded --detach --net
runa server status modded
runa server stop modded
runa server import old-server ~/mc-server-1.20.1 --version 1.20.1
runa server mods modded search jei
runa server mods modded add jei

runa net status
runa net join --network 8056c2e21c000001
runa net prepare --network 8056c2e21c000001 --port 25565
runa net unprepare
runa server net modded
runa server net modded --remove
runa net reset
```

`runa net status` может запросить пароль root через `sudo`/`pkexec`, чтобы показать реальное состояние таблицы nftables и правил активных фаерволов. С `--json` пароль не запрашивается.

Поддерживается короткий синтаксис в духе pacman: `runa -Bn pack -v 1.21.4 -l neoforge`, `runa -Bm pack a jei`, `runa -Bp pack`, `runa -Sdn 1.21.4`, `runa -Vso`.

Конфиг — `~/.config/runa/config.json`, данные — `~/.local/share/runa`. Сборка хранится в `instances/<имя>/` и содержит `mods/`, `saves/`, `config/` и остальные файлы игры.

Серверы, созданные через `server new`, лежат в `servers/<имя>/`; импортированные остаются в своей папке (путь запоминается в `server-registry.json`). Внутри папки сервера Runa хранит только `runa-server.json`; миры, моды, `server.properties` и `eula.txt` — обычные файлы Minecraft. `server start` без `--detach` оставляет консоль сервера в терминале (работают `op`, `gamerule`, `stop`), с `--detach` пишет лог в `logs/runa-server.log` и PID в папку сервера. `--net` требует выбранную сеть ZeroTier и запускает helper через `pkexec`. `runa server net <имя>` готовит правила для порта конкретного сервера из папки, `--remove` убирает их; `runa net unprepare` делает то же глобально, не возвращая флаги ZeroTier. `runa server wipe <имя> --yes` (и кнопка «Сбросить мир» в GUI) удаляет миры сервера, сохраняя моды, конфиги и файлы — при следующем запуске создастся новая карта.

### Лицензия

GPL-3.0-or-later. Проект не связан с Mojang или Microsoft; файлы игры не распространяются.

<a id="en"></a>
## English

Runa runs vanilla Minecraft and NeoForge offline. Enter a username and it downloads the version, libraries, assets and Java from official Mojang and NeoForge servers.

The CLI currently supports vanilla, NeoForge, per-build folders, Modrinth mods, local dedicated servers and ZeroTier "Friends" networking. The Qt 6 / QML GUI in `gui/` is an early work in progress. Fabric and Forge are not supported yet.

A local server is just a folder with a world, mods and configs. Runa can create one from scratch (`server new`, vanilla or NeoForge), import an existing folder (`server import`) and run it in the terminal or in the background (`--detach`) with PID-based stop. In the GUI, the **Servers** tab next to **Friends** covers the same workflow: create and import, install, start and stop, EULA acceptance, live log with an interactive console, Modrinth and local `.jar` mods, per-server world wipe, and network rule preparation. The port is read from `server.properties`, and Runa watches the running server log: when Minecraft reports the TCP port it actually opened (`Starting Minecraft server on …` or Open to LAN), the `zerotierPort` setting and Runa's firewall rules are updated automatically (when the network is already prepared). `--net` explicitly prepares the network and rules on start, so there is no need to run `runa net prepare` / `runa config set zerotierPort` by hand.

ZeroTier is not bundled: install `zerotier-one` separately. `runa-net-helper` is only needed for network play and is optional; it is installed at `/usr/local/libexec/runa/runa-net-helper` (mode 755, no setuid) and the script asks for the sudo password automatically when writing to system paths. Changes run through `pkexec` after confirmation: Runa creates a dedicated `inet runa_net` nftables table and, when firewalld, ufw or iptables/ip6tables is active, adds a rule there too — strictly scoped to the ZeroTier network interface (`zt*`) and without duplicates. Remove the rules with `runa net unprepare` (ZeroTier flags stay as they are) or `runa net reset` (flags are restored). Saved server addresses live in `<data root>/servers.json`.

The CLI and GUI share one core, one data directory (`$XDG_DATA_HOME/runa`) and one config file (`$XDG_CONFIG_HOME/runa/config.json`), so builds, worlds and settings are common to both.

### Install

Prebuilt CLI, GUI and helper from the latest release:

```bash
curl -fsSL https://raw.githubusercontent.com/hexas1x/runamc/main/scripts/install.sh | bash
```

The script always installs `runa` into `~/.local/bin`, then asks separately whether to install the GUI (`runa-gui` with a desktop entry) and the optional network helper. For non-interactive installs use `--gui`/`--no-gui` and `--helper`/`--no-helper`. If the selected release lacks the GUI or helper, the installer warns and installs the available components. Options: `--version v0.1.11`, `--prefix /usr/local`, `--uninstall`. The helper needs `nftables` and `polkit`; ZeroTier is installed separately. Before installing the GUI the installer checks its Qt 6/QML runtime dependencies (see below).

### GUI dependencies (Qt 6 / QML)

`runa-gui` does not bundle Qt: the release binary links against the system Qt 6 and loads QML modules from the system Qt directory. The installer runs a dependency check (`scripts/gui-deps.sh`; manually: `bash scripts/gui-deps.sh ~/.local/bin/runa-gui`) and reports what is missing and how to install it. The check always runs when the GUI is installed; the `runa` CLI does not use Qt.

Linux Mint / Ubuntu / Debian:

```bash
sudo apt install libqt6quickcontrols2-6 libqt6quick6 libqt6quicktemplates2-6 libqt6qml6 \
  qml6-module-qtquick qml6-module-qtquick-controls qml6-module-qtquick-layouts \
  qml6-module-qtquick-templates qml6-module-qtquick-window qml6-module-qtquick-shapes \
  qml6-module-qtqml qml6-module-qtqml-workerscript
```

Arch Linux: `sudo pacman -S qt6-base qt6-declarative`. Fedora: `sudo dnf install qt6-qtbase qt6-qtdeclarative`.

Important: the released `runa-gui` is built against Qt 6.12. On distributions whose Qt is older (for example Linux Mint 21/22 ship Qt 6.2/6.4) it will not start even with the libraries installed and fails with `version 'Qt_6.12' not found`. Two options in that case:

- build the GUI from source against your distribution's Qt (see Build; on Mint/Ubuntu install `rust`, `qt6-base-dev`, `qt6-declarative-dev`, `qt6-tools-dev`, `qt6-l10n-tools` first);
- or install a Qt at least as new as required (Qt online installer or `aqtinstall`) and run it with `LD_LIBRARY_PATH=<qt>/lib QML_IMPORT_PATH=<qt>/qml runa-gui`.

The dependency check prints these options during installation and detects packages for apt/pacman/dnf/zypper.

### Build

Requires Rust stable.

```bash
./build.sh          # release -> dist/runa + dist/runa-net-helper
./build.sh --gui    # + GUI -> dist/runa-gui, requires Qt 6
./build.sh --bundle # build the GUI and stage all release assets in dist/release-v<version>
./install.sh        # install runa + runa-gui into ~/.local and helper into /usr/local
./install.sh --no-helper           # skip runa-net-helper (no sudo)
./install.sh --prefix /usr/local   # system-wide install (asks for sudo automatically)
./install.sh --uninstall
./test.sh           # fmt, clippy, tests
```

### CLI

```bash
runa help
runa launch 1.21.4 --user Steve
runa neoforge 1.21.4 --user Steve

runa instance new "My Pack" --version 1.21.4 --loader neoforge
runa instance list
runa instance mods "My Pack" search jei
runa instance mods "My Pack" add jei
runa instance mods "My Pack" add-folder ~/Downloads/mods
runa instance launch "My Pack"

runa server new modded --version 1.21.1 --loader neoforge
runa server start modded --detach --net
runa server status modded
runa server stop modded
runa server import old-server ~/mc-server-1.20.1 --version 1.20.1
runa server mods modded search jei
runa server mods modded add jei

runa net status
runa net join --network 8056c2e21c000001
runa net prepare --network 8056c2e21c000001 --port 25565
runa net unprepare
runa server net modded
runa server net modded --remove
runa net reset
```

`runa net status` may ask for the root password through `sudo`/`pkexec` to show the real nftables table and active host firewall rule state. `--json` never prompts.

Pacman-style short syntax is supported as well: `runa -Bn pack -v 1.21.4 -l neoforge`, `runa -Bm pack a jei`, `runa -Bp pack`, `runa -Sdn 1.21.4`, `runa -Vso`.

Config lives in `~/.config/runa/config.json`, data in `~/.local/share/runa`. Each build has its own `instances/<name>/` folder with `mods/`, `saves/`, `config/` and the rest of the game files.

Servers created with `server new` live in `servers/<name>/`; imported servers stay in their original folder (the path is remembered in `server-registry.json`). Runa stores only `runa-server.json` inside a server folder; worlds, mods, `server.properties` and `eula.txt` remain regular Minecraft files. `server start` without `--detach` keeps the server console in the terminal (`op`, `gamerule`, `stop` work); `--detach` writes to `logs/runa-server.log` and stores a PID file. `--net` requires a selected ZeroTier network and runs the helper through `pkexec`. `runa server net <name>` prepares the rules for a folder server's port and `--remove` removes them; `runa net unprepare` does the same globally without restoring ZeroTier flags. `runa server wipe <name> --yes` (and the **Wipe world** button in the GUI) deletes the server's worlds while keeping mods, configs and server files, so the next start generates a fresh map.

### License

GPL-3.0-or-later. Not affiliated with Mojang or Microsoft; game files are not redistributed.
