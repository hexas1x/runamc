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

Ранняя стадия: CLI запускает ваниль и NeoForge — скачивание версии, автоскачивание Java, установка загрузчика и запуск игры. Fabric/Forge — впереди. GUI — отдельная опциональная обёртка, в `runa` не входит.

### Сборка

Требуется Rust (stable). Сборка и упаковка — одним скриптом:

```bash
./build.sh          # release-бинарник → dist/runa
./build.sh --debug  # debug-бинарник
./build.sh --clean  # очистить target перед сборкой
```

### Запуск

```bash
./dist/runa info                         # информация о лаунчере
./dist/runa versions                     # список релизов
./dist/runa launch 1.21.4 --user Steve   # скачать и запустить
./dist/runa neoforge 1.21.4 --user Steve # NeoForge
cargo run -p runa-cli -- launch 1.21.4   # из исходников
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
- Pure console launcher; the GUI is a separate optional wrapper

### Status

Early stage: the CLI launches vanilla and NeoForge — version download, automatic Java setup, loader install and launching the game. Fabric/Forge are next. The GUI is a separate optional wrapper, not part of `runa`.

### Build

Requires Rust (stable). Build and package with a single script:

```bash
./build.sh          # release binary → dist/runa
./build.sh --debug  # debug binary
./build.sh --clean  # clean target before building
```

### Run

```bash
./dist/runa info                         # launcher info
./dist/runa versions                     # list releases
./dist/runa launch 1.21.4 --user Steve   # download and launch
./dist/runa neoforge 1.21.4 --user Steve # NeoForge
cargo run -p runa-cli -- launch 1.21.4   # from sources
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
