# Runa

Offline Minecraft launcher. No Microsoft account required.

[Русский](#ru) · [English](#en)

<a id="ru"></a>
## Русский

Runa запускает ванильный Minecraft и NeoForge без онлайн-аккаунта. Вводишь ник — лаунчер сам скачивает версию, библиотеки, ассеты и Java с официальных серверов Mojang и NeoForge.

Сейчас работает CLI: ваниль, NeoForge, сборки, моды с Modrinth и сеть «Друзья» через ZeroTier. GUI на Qt 6 / QML лежит в `gui/`, но пока сырой. Fabric и Forge ещё не поддерживаются.

ZeroTier не входит в Runa: установите `zerotier-one` отдельно. Для правил фаервола Runa ставит helper: `./build.sh && sudo ./install.sh --system` (`/usr/local/libexec/runa/runa-net-helper`, 755, без setuid). Изменения идут через `pkexec` после подтверждения и живут только в таблице nftables `inet runa_net`. Адреса серверов — в `<каталог данных>/servers.json`.

### Установка

Готовый CLI-бинарник из последнего релиза:

```bash
curl -fsSL https://raw.githubusercontent.com/hexas1x/runamc/main/scripts/install.sh | sh
curl -fsSL https://raw.githubusercontent.com/hexas1x/runamc/main/scripts/install.sh | sh -s -- --system   # helper (нужен sudo/polkit)
```

Версию и каталог можно задать: `--version v0.1.3`, `--prefix /usr/local`, удалить — `--uninstall`. `--system` ставит `runa-net-helper` в `/usr/local/libexec/runa` из того же релиза (ассет `runa-net-helper-x86_64-unknown-linux-gnu` или `runa-net-helper`).

### Сборка

Нужен Rust stable.

```bash
./build.sh          # release -> dist/runa
./build.sh --gui    # + GUI -> dist/runa-gui, нужен Qt 6
./install.sh        # поставить runa и runa-gui в ~/.local
./install.sh --uninstall
sudo ./install.sh --system   # helper в /usr/local/libexec/runa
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

Поддерживается короткий синтаксис в духе pacman: `runa -Bn pack -v 1.21.4 -l neoforge`, `runa -Bm pack a jei`, `runa -Bp pack`, `runa -Sdn 1.21.4`, `runa -Vso`.

Конфиг — `~/.config/runa/config.json`, данные — `~/.local/share/runa`. Сборка хранится в `instances/<имя>/` и содержит `mods/`, `saves/`, `config/` и остальные файлы игры.

### Лицензия

GPL-3.0-or-later. Проект не связан с Mojang или Microsoft; файлы игры не распространяются.

<a id="en"></a>
## English

Runa runs vanilla Minecraft and NeoForge offline. Enter a username and it downloads the version, libraries, assets and Java from official Mojang and NeoForge servers.

The CLI currently supports vanilla, NeoForge, per-build folders, Modrinth mods and ZeroTier "Friends" networking. The Qt 6 / QML GUI in `gui/` is an early work in progress. Fabric and Forge are not supported yet.

ZeroTier is not bundled: install `zerotier-one` separately. The firewall helper is installed with `./build.sh && sudo ./install.sh --system` (`/usr/local/libexec/runa/runa-net-helper`, mode 755, no setuid). Changes run through `pkexec` after confirmation and stay in the dedicated `inet runa_net` nftables table. Saved server addresses live in `<data root>/servers.json`.

### Install

Prebuilt CLI binary from the latest release:

```bash
curl -fsSL https://raw.githubusercontent.com/hexas1x/runamc/main/scripts/install.sh | sh
curl -fsSL https://raw.githubusercontent.com/hexas1x/runamc/main/scripts/install.sh | sh -s -- --system   # helper (needs sudo/polkit)
```

Options: `--version v0.1.3`, `--prefix /usr/local`, `--uninstall`. `--system` installs `runa-net-helper` into `/usr/local/libexec/runa` from the same release (asset `runa-net-helper-x86_64-unknown-linux-gnu` or `runa-net-helper`).

### Build

Requires Rust stable.

```bash
./build.sh          # release -> dist/runa
./build.sh --gui    # + GUI -> dist/runa-gui, requires Qt 6
./install.sh        # install runa and runa-gui into ~/.local
./install.sh --uninstall
sudo ./install.sh --system   # helper into /usr/local/libexec/runa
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

Pacman-style short syntax is supported as well: `runa -Bn pack -v 1.21.4 -l neoforge`, `runa -Bm pack a jei`, `runa -Bp pack`, `runa -Sdn 1.21.4`, `runa -Vso`.

Config lives in `~/.config/runa/config.json`, data in `~/.local/share/runa`. Each build has its own `instances/<name>/` folder with `mods/`, `saves/`, `config/` and the rest of the game files.

### License

GPL-3.0-or-later. Not affiliated with Mojang or Microsoft; game files are not redistributed.
