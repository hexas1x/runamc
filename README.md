# Runa

**Offline Minecraft launcher — no Microsoft account required.**

[🇷🇺 Русский](#ru) · [🇬🇧 English](#en)

---

<a id="ru"></a>

## 🇷🇺 Русский

**Runa** — независимый оффлайн-лаунчер Minecraft. Запускает ванильную игру и NeoForge без Microsoft-аккаунта: достаточно ввести имя.

### Возможности (план)

- Ванильные версии Minecraft: скачивание и запуск
- NeoForge (позже — Fabric и Forge)
- Полностью оффлайн-работа после первой загрузки версии
- Автоматическая загрузка Java (JRE) нужной версии
- Чистый консольный лаунчер; GUI — отдельная опциональная обёртка

### Статус

CLI запускает ваниль и NeoForge — скачивание версии, автоскачивание Java, установка загрузчика и запуск игры. Есть опциональный GUI (Qt/QML), он ставится отдельно и не входит в `runa`. Fabric/Forge — впереди.

![Runa GUI](assets/screenshot-gui.png)

### Сборка

Требуется Rust (stable). Сборка и упаковка — одним скриптом:

```bash
./build.sh          # release-бинарник → dist/runa
./build.sh --debug  # debug-бинарник
./build.sh --clean  # очистить target перед сборкой
./build.sh --gui    # ещё и GUI → dist/runa-gui (нужен Qt 6)
./install.sh        # установить runa и runa-gui в ~/.local (bin + .desktop)
```

`install.sh` ставит готовые бинарники из `dist/` в `~/.local/bin` и создаёт
ярлык приложения в `~/.local/share/applications/runa.desktop`. Удалить:
`./install.sh --uninstall`.

GUI — отдельный крейт `gui/` на Qt 6 + QML (cxx-qt). Он линкует `runa-core`
как библиотеку, поэтому не зависит от CLI-вывода. Сборка только GUI:
`cd gui && cargo build --release`.

В интерфейсе можно создавать сборки (имя, версия, vanilla/NeoForge), открыть
менеджер модов кнопкой «Моды» (поиск на Modrinth, выбор в список, подтверждение
и пакетная установка, удаление, открыть папку `mods/`), запускать игру и
смотреть живой лог. Настройки запуска (имя игрока, память `-Xmx`, разрешение,
ассеты, снапшоты, каталог данных) общие с CLI и сохраняются в
`~/.config/runa/config.json`.

### Сборки и настройки

Конфиг общий для CLI и GUI: `~/.config/runa/config.json`
(`$XDG_CONFIG_HOME/runa/config.json`; `runa config set user Steve`,
`runa config set memory 8192`). Данные — в `~/.local/share/runa`
(`$XDG_DATA_HOME/runa`, переопределяется `root` в конфиге или `RUNA_DATA`).

Сборка — как в Prism/MultiMC: своё имя, версия, лоадер (`vanilla` или
`neoforge`) и собственная папка `instances/<имя>/` со всеми мирами, модами,
конфигами, шейдерами и остальными файлами игры. Моды можно скачивать с
Modrinth по slug или класть `.jar` вручную в `mods/`.

```bash
runa instance new "Моя сборка" --version 1.21.4 --loader neoforge
runa instance list
runa instance mods "Моя сборка" search jei
runa instance mods "Моя сборка" add jei
runa instance mods "Моя сборка" dir
runa instance mods "Моя сборка" add-file ~/Downloads/some-mod.jar
runa instance launch "Моя сборка"
```

Можно писать и коротко, в стиле pacman: заглавная буква задаёт действие,
строчные — флаги/подии, например `runa -Bn pack -v 1.21.4 -l neoforge`,
`runa -Bm pack a jei`, `runa -Bp pack`, `runa -Vso`, `runa -Sdn 1.21.4`.
Оба синтаксиса равноправны.

### Запуск

```bash
./dist/runa help                         # все команды и флаги
./dist/runa help instance mods           # справка по конкретной команде
./dist/runa help -S                      # справка по короткой команде
./dist/runa info                         # информация о лаунчере
./dist/runa -I                           # то же коротко
./dist/runa versions                     # список релизов
./dist/runa -Vl                          # только последние release/snapshot
./dist/runa launch 1.21.4 --user Steve   # скачать и запустить
./dist/runa -L 1.21.4 -u Steve           # то же коротко
./dist/runa neoforge 1.21.4 --user Steve # NeoForge
cargo run -p runa-cli -- launch 1.21.4   # из исходников
./dist/runa-gui                          # графическая обёртка
```

### Проверки

```bash
./test.sh        # fmt + clippy + tests
./test.sh --fix  # применить автоисправления
```

### Лицензия

GNU GPL v3.0 (или новее). Runa — свободное ПО: форки и изменения разрешены только
на тех же условиях, закрытые производные запрещены. Не связана с Mojang или
Microsoft; файлы игры не распространяются.

---

<a id="en"></a>

## 🇬🇧 English

**Runa** is an independent offline Minecraft launcher. It runs vanilla Minecraft and NeoForge without a Microsoft account — just enter a username.

### Features (planned)

- Vanilla Minecraft versions: download & launch
- NeoForge (Fabric and Forge later)
- Fully offline after the first version download
- Automatic Java (JRE) download for the required version
- Pure console launcher; the GUI is a separate optional Qt/QML wrapper

### Status

The CLI launches vanilla and NeoForge — version download, automatic Java setup, loader install and launching the game. An optional Qt/QML GUI ships separately and is not part of `runa`. Fabric/Forge are next.

### Build

Requires Rust (stable). Build and package with a single script:

```bash
./build.sh          # release binary → dist/runa
./build.sh --debug  # debug binary
./build.sh --clean  # clean target before building
./build.sh --gui    # also the GUI → dist/runa-gui (needs Qt 6)
./install.sh        # install runa and runa-gui into ~/.local (bin + .desktop)
```

`install.sh` installs the ready binaries from `dist/` into `~/.local/bin` and
creates an application entry at `~/.local/share/applications/runa.desktop`.
Remove them with `./install.sh --uninstall`.

The GUI lives in `gui/` and uses Qt 6 + QML through cxx-qt. It links
`runa-core` as a library, so it never parses CLI output. Build it alone with
`cd gui && cargo build --release`.

The window lets you create builds (name, Minecraft version, vanilla/NeoForge),
open the mods manager via the "Моды" button (Modrinth search, pick into a list,
confirm and batch-install, remove, open the `mods/` folder), launch the game and
watch the live log. Launch settings (username, `-Xmx` memory, resolution,
assets, snapshots, data directory) are shared with the CLI and stored in
`~/.config/runa/config.json`.

### Builds and settings

One config for CLI and GUI: `~/.config/runa/config.json`
(`$XDG_CONFIG_HOME/runa/config.json`; `runa config set user Steve`,
`runa config set memory 8192`). Data lives in `~/.local/share/runa`
(`$XDG_DATA_HOME/runa`, override with `root` in the config or `RUNA_DATA`).

A build works like Prism/MultiMC: name, Minecraft version, loader (`vanilla` or
`neoforge`) and its own folder `instances/<name>/` holding worlds, mods,
configs, shaders and the rest of the game files. Mods can be installed from
Modrinth by slug or copied manually as `.jar` files into `mods/`.

```bash
runa instance new "My Pack" --version 1.21.4 --loader neoforge
runa instance list
runa instance mods "My Pack" search jei
runa instance mods "My Pack" add jei
runa instance mods "My Pack" dir
runa instance mods "My Pack" add-file ~/Downloads/some-mod.jar
runa instance launch "My Pack"
```

Pacman-style short commands are supported too: an uppercase letter selects the
action and lowercase letters are flags/actions, e.g. `runa -Bn pack -v 1.21.4 -l neoforge`,
`runa -Bm pack a jei`, `runa -Bp pack`, `runa -Vso`, `runa -Sdn 1.21.4`.
Both syntaxes are equivalent.

### Run

```bash
./dist/runa help                         # all commands and flags
./dist/runa help instance mods           # help for one command
./dist/runa help -S                      # help for a short command
./dist/runa info                         # launcher info
./dist/runa -I                           # same, short
./dist/runa versions                     # list releases
./dist/runa -Vl                          # latest release/snapshot only
./dist/runa launch 1.21.4 --user Steve   # download and launch
./dist/runa -L 1.21.4 -u Steve           # same, short
./dist/runa neoforge 1.21.4 --user Steve # NeoForge
cargo run -p runa-cli -- launch 1.21.4   # from sources
./dist/runa-gui                          # graphical wrapper
```

### Checks

```bash
./test.sh        # fmt + clippy + tests
./test.sh --fix  # apply automatic fixes
```

### License

GNU GPL v3.0 (or later). Runa is free software: forks and modifications must stay
under the same terms; closed derivatives are not allowed. Not affiliated with
Mojang or Microsoft; game files are not redistributed.
