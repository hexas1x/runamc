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
- CLI-ядро, позже — GUI на Tauri

### Статус

Ранняя стадия: собран каркас проекта. Игровой логики пока нет.

### Сборка

Требуется Rust (stable). Сборка и упаковка — одним скриптом:

```bash
./build.sh          # release-бинарник → dist/runa
./build.sh --debug  # debug-бинарник
./build.sh --clean  # очистить target перед сборкой
```

### Запуск

```bash
./dist/runa info            # информация о лаунчере
cargo run -p runa-cli -- info   # из исходников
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
- CLI core, Tauri GUI later

### Status

Early stage: project scaffold only. No game logic yet.

### Build

Requires Rust (stable). Build and package with a single script:

```bash
./build.sh          # release binary → dist/runa
./build.sh --debug  # debug binary
./build.sh --clean  # clean target before building
```

### Run

```bash
./dist/runa info                # launcher info
cargo run -p runa-cli -- info   # from sources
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
