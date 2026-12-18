# Runa

Offline Minecraft launcher. No Microsoft account required.

[Русский](#ru) · [English](#en)

<a id="ru"></a>
## Русский

Runa запускает ванильный Minecraft и NeoForge без онлайн-аккаунта. Вводишь ник — лаунчер сам скачивает версию, библиотеки, ассеты и Java с официальных серверов Mojang и NeoForge.

Сейчас работает CLI: ваниль, NeoForge, сборки, моды с Modrinth и сеть «Друзья» через ZeroTier. GUI на Qt 6 / QML лежит в `gui/`, но пока сырой. Fabric и Forge ещё не поддерживаются.

ZeroTier не входит в Runa: установите `zerotier-one` отдельно. `runa-net-helper` нужен только для игры по сети и ставится по желанию в `/usr/local/libexec/runa/runa-net-helper` (755, без setuid); скрипт сам запросит пароль `sudo`, когда нужна запись в системные папки. Изменения идут через `pkexec` после подтверждения и живут только в таблице nftables `inet runa_net`. Адреса серверов — в `<каталог данных>/servers.json`.

CLI и GUI используют одно ядро и общий каталог данных (`$XDG_DATA_HOME/runa`) и конфиг (`$XDG_CONFIG_HOME/runa/config.json`), поэтому сборки, миры и настройки у них общие.

### Установка

Готовые CLI, GUI и helper из последнего релиза:

```bash
curl -fsSL https://raw.githubusercontent.com/hexas1x/runamc/main/scripts/install.sh | bash
```

Скрипт всегда ставит `runa` в `~/.local/bin`, затем отдельно спрашивает, устанавливать ли GUI (`runa-gui` с ярлыком в меню приложений) и helper для игры по сети. Для неинтерактивной установки есть флаги `--gui`/`--no-gui` и `--helper`/`--no-helper`. Если в выбранном релизе нет GUI или helper, установщик предупредит и поставит доступные компоненты. Версию и каталог можно задать: `--version v0.1.10`, `--prefix /usr/local`, удалить — `--uninstall`. Для helper нужны `nftables` и `polkit`; ZeroTier ставится отдельно. Перед установкой GUI установщик проверяет его зависимости от Qt 6/QML (см. ниже).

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
runa instance launch "Моя сборка"

runa net status
runa net join --network 8056c2e21c000001
runa net prepare --network 8056c2e21c000001 --port 25565
runa net reset
```

`runa net status` может запросить пароль root через `sudo`/`pkexec`, чтобы показать реальное состояние таблицы nftables. С `--json` пароль не запрашивается.

Поддерживается короткий синтаксис в духе pacman: `runa -Bn pack -v 1.21.4 -l neoforge`, `runa -Bm pack a jei`, `runa -Bp pack`, `runa -Sdn 1.21.4`, `runa -Vso`.

Конфиг — `~/.config/runa/config.json`, данные — `~/.local/share/runa`. Сборка хранится в `instances/<имя>/` и содержит `mods/`, `saves/`, `config/` и остальные файлы игры.

### Лицензия

GPL-3.0-or-later. Проект не связан с Mojang или Microsoft; файлы игры не распространяются.

<a id="en"></a>
## English

Runa runs vanilla Minecraft and NeoForge offline. Enter a username and it downloads the version, libraries, assets and Java from official Mojang and NeoForge servers.

The CLI currently supports vanilla, NeoForge, per-build folders, Modrinth mods and ZeroTier "Friends" networking. The Qt 6 / QML GUI in `gui/` is an early work in progress. Fabric and Forge are not supported yet.

ZeroTier is not bundled: install `zerotier-one` separately. `runa-net-helper` is only needed for network play and is optional; it is installed at `/usr/local/libexec/runa/runa-net-helper` (mode 755, no setuid) and the script asks for the sudo password automatically when writing to system paths. Changes run through `pkexec` after confirmation and stay in the dedicated `inet runa_net` nftables table. Saved server addresses live in `<data root>/servers.json`.

The CLI and GUI share one core, one data directory (`$XDG_DATA_HOME/runa`) and one config file (`$XDG_CONFIG_HOME/runa/config.json`), so builds, worlds and settings are common to both.

### Install

Prebuilt CLI, GUI and helper from the latest release:

```bash
curl -fsSL https://raw.githubusercontent.com/hexas1x/runamc/main/scripts/install.sh | bash
```

The script always installs `runa` into `~/.local/bin`, then asks separately whether to install the GUI (`runa-gui` with a desktop entry) and the optional network helper. For non-interactive installs use `--gui`/`--no-gui` and `--helper`/`--no-helper`. If the selected release lacks the GUI or helper, the installer warns and installs the available components. Options: `--version v0.1.10`, `--prefix /usr/local`, `--uninstall`. The helper needs `nftables` and `polkit`; ZeroTier is installed separately. Before installing the GUI the installer checks its Qt 6/QML runtime dependencies (see below).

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
runa instance launch "My Pack"

runa net status
runa net join --network 8056c2e21c000001
runa net prepare --network 8056c2e21c000001 --port 25565
runa net reset
```

`runa net status` may ask for the root password through `sudo`/`pkexec` to show the real nftables table state. `--json` never prompts.

Pacman-style short syntax is supported as well: `runa -Bn pack -v 1.21.4 -l neoforge`, `runa -Bm pack a jei`, `runa -Bp pack`, `runa -Sdn 1.21.4`, `runa -Vso`.

Config lives in `~/.config/runa/config.json`, data in `~/.local/share/runa`. Each build has its own `instances/<name>/` folder with `mods/`, `saves/`, `config/` and the rest of the game files.

### License

GPL-3.0-or-later. Not affiliated with Mojang or Microsoft; game files are not redistributed.
