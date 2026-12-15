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
```

GUI — отдельный крейт `gui/` на Qt 6 + QML (cxx-qt). Он линкует `runa-core`
как библиотеку, поэтому не зависит от CLI-вывода. Сборка только GUI:
`cd gui && cargo build --release`.

В интерфейсе есть память (`-Xmx`), разрешение окна, переключатель NeoForge и
путь инстанса; настройки сохраняются в `$XDG_CONFIG_HOME/runa/gui.json`.

### Сборки и настройки

Конфиг общий для CLI и GUI: `~/.config/runa/config.json`
(`runa config set user Steve`, `runa config set memory 8192`). Данные —
в `~/.local/share/runa` (переопределяется `root` в конфиге).

Сборка — как в Prism/MultiMC: своё имя, версия, лоадер (`vanilla` или
`neoforge`) и собственная папка `instances/<имя>/` со всеми мирами, модами,
конфигами и шейдерами.

```bash
runa instance new "Моя сборка" --version 1.21.4 --loader neoforge
runa instance list
runa instance mods "Моя сборка" search jei
runa instance mods "Моя сборка" add jei
runa instance launch "Моя сборка"
```

### Запуск

```bash
./dist/runa info                         # информация о лаунчере
./dist/runa versions                     # список релизов
./dist/runa launch 1.21.4 --user Steve   # скачать и запустить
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
```

The GUI lives in `gui/` and uses Qt 6 + QML through cxx-qt. It links
`runa-core` as a library, so it never parses CLI output. Build it alone with
`cd gui && cargo build --release`.

The window exposes memory (`-Xmx`), window size, a NeoForge switch and the
instance path; settings are stored in `$XDG_CONFIG_HOME/runa/gui.json`.

### Builds and settings

One config for CLI and GUI: `~/.config/runa/config.json`
(`runa config set user Steve`, `runa config set memory 8192`). Data lives in
`~/.local/share/runa` (override with `root` in the config).

A build works like Prism/MultiMC: name, Minecraft version, loader (`vanilla` or
`neoforge`) and its own folder `instances/<name>/` holding worlds, mods,
configs and shaders.

```bash
runa instance new "My Pack" --version 1.21.4 --loader neoforge
runa instance list
runa instance mods "My Pack" search jei
runa instance mods "My Pack" add jei
runa instance launch "My Pack"
```

### Run

```bash
./dist/runa info                         # launcher info
./dist/runa versions                     # list releases
./dist/runa launch 1.21.4 --user Steve   # download and launch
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
