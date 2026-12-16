//! Localisation shared by `runa-core`, the CLI and the GUI.
//!
//! Language selection order: explicit `language` in the shared config wins;
//! otherwise the system locale (`LC_ALL`, `LC_MESSAGES`, `LANG`, `LANGUAGE`)
//! decides between Russian and English. Callers pass English source strings to
//! [`tr`] / [`tf`] and get the active language back.

use serde::{Deserialize, Serialize};
use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};

/// Language preference stored in the config file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Auto,
    En,
    Ru,
}

impl Language {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "" | "auto" => Some(Self::Auto),
            "en" | "english" => Some(Self::En),
            "ru" | "russian" | "русский" => Some(Self::Ru),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::En => "en",
            Self::Ru => "ru",
        }
    }

    /// Resolve `Auto` against the system locale.
    pub fn resolve(self) -> Resolved {
        match self {
            Self::En => Resolved::En,
            Self::Ru => Resolved::Ru,
            Self::Auto => detect_system_language(),
        }
    }
}

/// Effective UI language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolved {
    En,
    Ru,
}

impl Resolved {
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ru => "ru",
        }
    }
}

/// Raw locale string from the environment, or `"en"` as a fallback.
pub fn system_locale() -> String {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
        if let Ok(value) = std::env::var(key) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    "en".to_string()
}

/// Detect Russian vs English from the system locale.
pub fn detect_system_language() -> Resolved {
    let locale = system_locale().to_ascii_lowercase();
    // `LANGUAGE` is a colon-separated priority list (`ru:en`).
    for part in locale.split(':') {
        let lang = part.split(['_', '.', '@', '-']).next().unwrap_or("");
        if lang == "ru" {
            return Resolved::Ru;
        }
        if !lang.is_empty() && lang != "c" && lang != "posix" {
            return Resolved::En;
        }
    }
    Resolved::En
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// Set the process-wide active language.
pub fn set_language(language: Resolved) {
    CURRENT.store(
        match language {
            Resolved::En => 0,
            Resolved::Ru => 1,
        },
        Ordering::Relaxed,
    );
}

/// Active UI language for this process.
pub fn current() -> Resolved {
    if CURRENT.load(Ordering::Relaxed) == 1 {
        Resolved::Ru
    } else {
        Resolved::En
    }
}

/// Resolve a preference, install it as the process language and return it.
pub fn init(language: Language) -> Resolved {
    let resolved = language.resolve();
    set_language(resolved);
    resolved
}

/// Translate an English source string into the active language.
pub fn tr(key: &'static str) -> &'static str {
    tr_in(current(), key)
}

/// Translate an English source string into a specific language.
pub fn tr_in(language: Resolved, key: &'static str) -> &'static str {
    match language {
        Resolved::En => key,
        Resolved::Ru => tr_ru(key).unwrap_or(key),
    }
}

/// Translate a template and substitute `{0}`, `{1}`, ... placeholders.
pub fn tf(key: &'static str, args: &[&dyn Display]) -> String {
    let mut out = tr(key).to_string();
    for (index, arg) in args.iter().enumerate() {
        out = out.replace(&format!("{{{index}}}"), &arg.to_string());
    }
    out
}

fn tr_ru(key: &'static str) -> Option<&'static str> {
    Some(match key {
        // ------------------------------------------------------------- help
        "Runa — offline Minecraft launcher" => "Runa — оффлайн-лаунчер Minecraft",
        "Runa {0} — offline Minecraft launcher" => "Runa {0} — оффлайн-лаунчер Minecraft",
        "Usage: runa <command> [options]   |   runa -<X>[flags] [args]" => {
            "Использование: runa <команда> [опции]   |   runa -<X>[флаги] [аргументы]"
        }
        "Details: runa help <command> (e.g. runa help instance mods, runa help -S)" => {
            "Подробнее: runa help <команда> (напр. runa help instance mods, runa help -S)"
        }
        "Commands:" => "Команды:",
        "Pacman-style short commands:" => "Короткие команды в стиле pacman:",
        "Global flags: -h, --help   --version" => "Глобальные флаги: -h, --help   --version",
        "  runa -I                          help (alias info)" => {
            "  runa -I                          справка (алиас info)"
        }
        "  runa -V[solj]                    versions (s snapshots, o old, l latest, j json)" => {
            "  runa -V[solj]                    версии (s снапшоты, o старые, l последние, j json)"
        }
        "  runa -X[j] <version>             inspect" => {
            "  runa -X[j] <версия>              осмотреть"
        }
        "  runa -S[dn] <version>            install (d dry-run, n no-assets; -r root, -p jobs)" => {
            "  runa -S[dn] <версия>             установить (d пробный, n без ассетов; -r каталог, -p потоки)"
        }
        "  runa -L[dn] <version>            launch (-u user, -r root, -p jobs)" => {
            "  runa -L[dn] <версия>             запустить (-u игрок, -r каталог, -p потоки)"
        }
        "  runa -N[dn] <mc>                 neoforge (-l loader, -u user, -r root, -p jobs)" => {
            "  runa -N[dn] <mc>                 neoforge (-l загрузчик, -u игрок, -r каталог, -p потоки)"
        }
        "  runa -C[j]                       config (add s <key> <value> or p)" => {
            "  runa -C[j]                       конфиг (добавьте s <ключ> <значение> или p)"
        }
        "  runa -B[lj]                      list builds" => {
            "  runa -B[lj]                      список сборок"
        }
        "  runa -Bn <name> -v <mc> [-l loader]   new build" => {
            "  runa -Bn <имя> -v <mc> [-l загрузчик]   новая сборка"
        }
        "  runa -Bi[j] <name>               build info" => {
            "  runa -Bi[j] <имя>                информация о сборке"
        }
        "  runa -Br[y] <name>               remove build" => {
            "  runa -Br[y] <имя>                удалить сборку"
        }
        "  runa -Bp[dn] <name>              launch build" => {
            "  runa -Bp[dn] <имя>               запустить сборку"
        }
        "  runa -Bm <name> [l|s <q>|a <slug>|f <path>|r <file>|d]  build mods" => {
            "  runa -Bm <имя> [l|s <з>|a <slug>|f <путь>|r <файл>|d]  моды сборки"
        }
        "  runa -Z[sj]                      net status (s status, j json)" => {
            "  runa -Z[sj]                      сеть: статус (s статус, j json)"
        }
        "  runa -Zj <network>               net join" => {
            "  runa -Zj <сеть>                  сеть: подключиться"
        }
        "  runa -Zp [-n network] [-p port]  net prepare" => {
            "  runa -Zp [-n сеть] [-p порт]     сеть: подготовить"
        }
        "  runa -Zu -p <port>               net update-port" => {
            "  runa -Zu -p <порт>               сеть: обновить порт"
        }
        "  runa -Zr                         net reset" => {
            "  runa -Zr                         сеть: сбросить"
        }
        "  runa -Za                         net access (grant authtoken read access)" => {
            "  runa -Za                         сеть: доступ (выдать чтение authtoken)"
        }
        // ------------------------------------------------------ clap metadata
        "List Minecraft versions from the official manifest" => {
            "Список версий Minecraft из официального манифеста"
        }
        "Include snapshots" => "Включить снапшоты",
        "Include old alpha/beta versions" => "Включить старые версии alpha/beta",
        "Print only the latest release and snapshot" => "Показать только последние релиз и снапшот",
        "Inspect a Minecraft version: resolver result for this platform" => {
            "Показать разбор версии Minecraft для этой платформы"
        }
        "Minecraft version id (e.g. 1.21.4)" => "ID версии Minecraft (напр. 1.21.4)",
        "Download a version and its libraries/assets into the data directory" => {
            "Скачать версию, библиотеки и ассеты в каталог данных"
        }
        "Data directory (default: $XDG_DATA_HOME/runa)" => {
            "Каталог данных (по умолчанию: $XDG_DATA_HOME/runa)"
        }
        "Skip asset downloads" => "Не скачивать ассеты",
        "Number of parallel downloads" => "Число параллельных загрузок",
        "Show the download plan without fetching anything" => {
            "Показать план загрузки без скачивания"
        }
        "Install (if needed) and launch a version offline" => {
            "Установить (при необходимости) и запустить версию оффлайн"
        }
        "Offline username (default from config)" => "Оффлайн-имя игрока (по умолчанию из конфига)",
        "Skip asset downloads (metadata/libraries are still installed)" => {
            "Не скачивать ассеты (метаданные и библиотеки всё равно ставятся)"
        }
        "Print the Java command instead of launching" => "Показать команду Java вместо запуска",
        "Install and launch NeoForge for a Minecraft version" => {
            "Установить и запустить NeoForge для версии Minecraft"
        }
        "NeoForge loader version (auto-detected if omitted)" => {
            "Версия загрузчика NeoForge (автоопределение, если не указана)"
        }
        "Show or change launcher settings (~/.config/runa/config.json)" => {
            "Показать или изменить настройки лаунчера (~/.config/runa/config.json)"
        }
        "Manage builds (instances): one game folder per build" => {
            "Управление сборками: отдельная папка игры для каждой сборки"
        }
        "ZeroTier friends network diagnostics and helper actions" => {
            "Диагностика и настройка сети ZeroTier для друзей"
        }
        "Show all commands and flags, or help for one command (e.g. `runa help instance mods`)" => {
            "Показать все команды и флаги или справку по команде (напр. `runa help instance mods`)"
        }
        "Command path, e.g. `instance mods`" => "Путь команды, напр. `instance mods`",
        "Set a value, e.g. `runa config set user Steve`" => {
            "Задать значение, напр. `runa config set user Steve`"
        }
        "Print the config file path" => "Показать путь к файлу конфига",
        "List builds" => "Список сборок",
        "Create a build" => "Создать сборку",
        "Build name (folder name)" => "Имя сборки (имя папки)",
        "Loader: vanilla or neoforge" => "Загрузчик: vanilla или neoforge",
        "Pin a specific NeoForge version" => "Зафиксировать версию NeoForge",
        "Show build details" => "Показать информацию о сборке",
        "Delete a build with its worlds, mods and configs" => {
            "Удалить сборку вместе с мирами, модами и настройками"
        }
        "Do not ask for confirmation" => "Не спрашивать подтверждение",
        "Manage mods of a build (Modrinth)" => "Управление модами сборки (Modrinth)",
        "Install (if needed) and launch a build" => {
            "Установить (при необходимости) и запустить сборку"
        }
        "Show ZeroTier, selected network and Runa firewall status" => {
            "Показать ZeroTier, выбранную сеть и статус фаервола Runa"
        }
        "Join a ZeroTier network (16 hex chars) via the helper" => {
            "Подключить сеть ZeroTier (16 hex-символов) через helper"
        }
        "ZeroTier network ID" => "ID сети ZeroTier",
        "Prepare a PRIVATE network and Runa's nftables table via the helper" => {
            "Подготовить приватную сеть и таблицу nftables Runa через helper"
        }
        "ZeroTier network ID (default: selected in config)" => {
            "ID сети ZeroTier (по умолчанию выбранная в конфиге)"
        }
        "Minecraft TCP port (default: config zerotierPort)" => {
            "TCP-порт Minecraft (по умолчанию zerotierPort из конфига)"
        }
        "Update the open Minecraft port in Runa's firewall table" => {
            "Обновить открытый порт Minecraft в таблице фаервола Runa"
        }
        "Minecraft TCP port" => "TCP-порт Minecraft",
        "Remove Runa's firewall table and restore ZeroTier flags Runa changed" => {
            "Удалить таблицу фаервола Runa и вернуть изменённые флаги ZeroTier"
        }
        "Grant the user read access to ZeroTier's authtoken.secret (root, polkit)" => {
            "Выдать пользователю чтение authtoken.secret ZeroTier (root, polkit)"
        }
        "List installed mod jars" => "Список установленных jar-модов",
        "Search Modrinth for this build's version and loader" => {
            "Поиск модов на Modrinth для версии и загрузчика сборки"
        }
        "Download a mod by project slug (e.g. `jei`) into mods/" => {
            "Скачать мод по slug проекта (напр. `jei`) в mods/"
        }
        "Copy a locally downloaded .jar into mods/" => "Скопировать локальный .jar в mods/",
        "Delete a mod jar by file name" => "Удалить jar-мод по имени файла",
        "Print the build's mods folder (drop manual jars here)" => {
            "Показать папку модов сборки (сюда кладут jar вручную)"
        }
        "Maximum number of results" => "Максимум результатов",
        // ------------------------------------------------------- CLI errors
        "unknown command: {0}" => "неизвестная команда: {0}",
        "unknown short flag '-{0}' for {1}" => "неизвестный короткий флаг '-{0}' для {1}",
        "unknown short command '-{0}'" => "неизвестная короткая команда '-{0}'",
        "unknown build mods action '-Bm{0}'" => "неизвестное действие модов сборки '-Bm{0}'",
        "unknown build action '-B{0}'" => "неизвестное действие сборки '-B{0}'",
        "unknown net action '-Z{0}'" => "неизвестное действие сети '-Z{0}'",
        // ------------------------------------------------------- CLI output
        "latest release:  {0}" => "последний релиз:  {0}",
        "latest snapshot: {0}" => "последний снапшот: {0}",
        "version '{0}' not found in manifest" => "версия '{0}' не найдена в манифесте",
        "unspecified" => "не указано",
        "{0} (major {1})" => "{0} (мажор {1})",
        "{0} ({1} bytes)" => "{0} ({1} байт)",
        "version:     {0}" => "версия:      {0}",
        "type:        {0}" => "тип:         {0}",
        "main class:  {0}" => "главный класс: {0}",
        "java:        {0}" => "java:        {0}",
        "assets:      {0}" => "ассеты:      {0}",
        "client jar:  {0}" => "клиент jar:  {0}",
        "platform:    {0} / {1}" => "платформа:   {0} / {1}",
        "libraries:   {0} total, {1} for platform, {2} natives" => {
            "библиотеки:  {0} всего, {1} для платформы, {2} нативных"
        }
        "inherits:    {0}" => "наследует:   {0}",
        "version:   {0}" => "версия:    {0}",
        "downloads: {0} files, ~{1} MiB" => "загрузки:  {0} файлов, ~{1} МиБ",
        "installed {0} into {1}" => "установлено {0} в {1}",
        "downloading" => "загрузка",
        "launching build {0} ({1}) into {2}" => "запуск сборки {0} ({1}) в {2}",
        "Minecraft exited with code {0}" => "Minecraft завершился с кодом {0}",
        "config: {0}" => "конфиг: {0}",
        "no builds yet — create one with: runa instance new <name> --version <mc>" => {
            "сборок пока нет — создайте: runa instance new <имя> --version <mc>"
        }
        "--loader-version only applies to neoforge builds" => {
            "--loader-version применим только к neoforge-сборкам"
        }
        "created build {0} ({1}, {2}) at {3}" => "создана сборка {0} ({1}, {2}) в {3}",
        "build:    {0}" => "сборка:   {0}",
        "version:  {0}" => "версия:   {0}",
        "loader:   {0}" => "загрузчик: {0}",
        "loader v: {0}" => "загрузчик v: {0}",
        "folder:   {0}" => "папка:    {0}",
        "mods:     {0}" => "моды:     {0}",
        "refusing to delete {0} without --yes (worlds and mods are lost)" => {
            "отказ удалять {0} без --yes (миры и моды будут потеряны)"
        }
        "removed build {0}" => "сборка {0} удалена",
        "no mods in {0}" => "в {0} нет модов",
        "nothing found for \"{0}\"" => "ничего не найдено по запросу \"{0}\"",
        "added {0} {1} -> {2}" => "добавлен {0} {1} -> {2}",
        "added {0} -> {1}" => "добавлен {0} -> {1}",
        "removed {0}" => "удалён {0}",
        // --------------------------------------------------------- CLI net
        "Connecting to network {0}" => "Подключение к сети {0}",
        "network not selected: pass --network or `runa config set zerotierNetwork <id>`" => {
            "сеть не выбрана: укажите --network или `runa config set zerotierNetwork <id>`"
        }
        "Preparing network" => "Подготовка сети",
        "Updating port" => "Обновление порта",
        "Resetting Runa settings" => "Сброс настроек Runa",
        "warning: {0}" => "предупреждение: {0}",
        "Networks: no data" => "Сети: нет данных",
        "Networks:" => "Сети:",
        "      flags: allowDefault={0} allowGlobal={1} allowManaged={2}" => {
            "      флаги: allowDefault={0} allowGlobal={1} allowManaged={2}"
        }
        "      warning: PUBLIC network — setup is forbidden; Central: {0}" => {
            "      предупреждение: PUBLIC-сеть — настройка запрещена; Central: {0}"
        }
        "      warning: ACCESS_DENIED — the network owner must authorise the node ID in Central" => {
            "      предупреждение: ACCESS_DENIED — владелец сети должен авторизовать node ID в Central"
        }
        "      warning: managed routes into LAN: {0}" => {
            "      предупреждение: managed routes в LAN: {0}"
        }
        "Selected: {0}" => "Выбрана: {0}",
        "Minecraft port: {0} (autoPrepare={1})" => "Порт Minecraft: {0} (autoPrepare={1})",
        "Connection address: {0}" => "Адрес для подключения: {0}",
        "Runa helper: network {0}, {1} TCP {2}, applied={3}" => {
            "Runa helper: сеть {0}, {1} TCP {2}, applied={3}"
        }
        "Runa helper: no rules" => "Runa helper: правил нет",
        "nft: table inet runa_net present, port {0}" => "nft: таблица inet runa_net есть, порт {0}",
        "unknown" => "не определено",
        "nft: table inet runa_net absent" => "nft: таблицы inet runa_net нет",
        "nft: table state unknown" => "nft: состояние таблицы неизвестно",
        "root is required to read nftables" => "нужен root для чтения nftables",
        "nft: table state unavailable ({0})" => "nft: состояние таблицы недоступно ({0})",
        "nft: nft not found" => "nft: nft не найден",
        "not installed" => "не установлен",
        "runa-net-helper is not installed — reinstall Runa (./install.sh or the install script)" => {
            "runa-net-helper не установлен — переустановите Runa (./install.sh или скрипт установки)"
        }
        "pkexec not found (polkit required)" => "pkexec не найден (нужен polkit)",
        "failed to run pkexec: {0}" => "не удалось запустить pkexec: {0}",
        "helper returned no JSON (code {0}): {1}; stdout: {2}; stderr: {3}" => {
            "helper не вернул JSON (код {0}): {1}; stdout: {2}; stderr: {3}"
        }
        "helper failed" => "helper завершился с ошибкой",
        "sudo/pkexec not found — no way to request root" => {
            "sudo/pkexec не найден — нет способа запросить root"
        }
        "Root access is required for ZeroTier: run `runa net access` (polkit) to grant it once." => {
            "Для ZeroTier нужны права root: выполните `runa net access` (polkit), чтобы выдать доступ один раз."
        }
        "Granting ZeroTier access" => "Выдача доступа ZeroTier",
        // ---------------------------------------------------- core net diagnostics
        "ZeroTier check has not run yet" => "Проверка ZeroTier ещё не выполнялась",
        "ZeroTier is not installed: `zerotier-cli` not found in PATH" => {
            "ZeroTier не установлен: `zerotier-cli` не найден в PATH"
        }
        "Failed to run {0}: {1}" => "Не удалось запустить {0}: {1}",
        "Root access is required to read ZeroTier's authtoken.secret. Grant access once — Runa will request administrator rights via polkit." => {
            "Для чтения authtoken.secret ZeroTier нужны права root. Выдайте доступ один раз — Runa запросит права администратора через polkit."
        }
        "No access to ZeroTier CLI. Run as a user with access to zerotier-one (zerotier group) or use the helper." => {
            "Нет доступа к ZeroTier CLI. Запускайте от пользователя с доступом к zerotier-one (группа zerotier) или используйте helper."
        }
        "ZeroTier service is not running or unavailable (zerotier-one)." => {
            "Сервис ZeroTier не запущен или недоступен (zerotier-one)."
        }
        "zerotier-cli info exited with {0}" => "zerotier-cli info завершился с {0}",
        "ZeroTier CLI error: {0}" => "Ошибка ZeroTier CLI: {0}",
        "Failed to parse ZeroTier response: {0}" => "Не удалось разобрать ответ ZeroTier: {0}",
        "Failed to parse the ZeroTier network list: {0}" => {
            "Не удалось разобрать список сетей ZeroTier: {0}"
        }
        "No access to the ZeroTier network list (zerotier group or rights required)." => {
            "Нет доступа к списку сетей ZeroTier (нужны права/группа zerotier)."
        }
        "ZeroTier network list error: {0}" => "Ошибка списка сетей ZeroTier: {0}",
        "Failed to run listnetworks: {0}" => "Не удалось запустить listnetworks: {0}",
        "helper exited with {0}" => "helper завершился с {0}",
        "Invalid helper response: {0}{1}" => "Некорректный ответ helper: {0}{1}",
        "Failed to run helper: {0}" => "Не удалось запустить helper: {0}",
        // ---------------------------------------------------- net helper messages
        "ZeroTier CLI: no access to the service (helper/polkit rights required)" => {
            "ZeroTier CLI: нет доступа к сервису (нужны права helper/polkit)"
        }
        "zerotier-cli exited with an error" => "zerotier-cli завершился с ошибкой",
        "failed to run zerotier-cli: {0}" => "не удалось запустить zerotier-cli: {0}",
        "network list parse error: {0}" => "разбор сетей: {0}",
        "Network {0} is public (PUBLIC). Runa does not configure public networks automatically: make it private in ZeroTier Central ({1})." => {
            "Сеть {0} публичная (PUBLIC). Runa не настраивает публичные сети автоматически: сделайте её приватной в ZeroTier Central ({1})."
        }
        "Network {0} is waiting for authorisation (ACCESS_DENIED). The network owner must allow this PC's node ID in ZeroTier Central." => {
            "Сеть {0} ожидает авторизации (ACCESS_DENIED). Владелец сети должен разрешить node ID этого ПК в ZeroTier Central."
        }
        "Network {0} is not ready: status {1}" => "Сеть {0} не готова: статус {1}",
        "Network {0} is not private (type {1})" => "Сеть {0} не является приватной (тип {1})",
        "Network {0} has no ZeroTier IP assigned yet" => "Сети {0} ещё не назначен ZeroTier IP",
        "The network has no zt* interface" => "У сети нет интерфейса zt*",
        "Invalid interface name from zerotier-cli: {0}" => {
            "Некорректное имя интерфейса от zerotier-cli: {0}"
        }
        "Install the nftables package and apply the rules manually:" => {
            "Установите пакет nftables и примените правила вручную:"
        }
        "failed to run nft: {0}" => "не удалось запустить nft: {0}",
        "failed to pass nft rules: {0}" => "не удалось передать правила nft: {0}",
        "error waiting for nft: {0}" => "ошибка ожидания nft: {0}",
        "nft exited with {0}" => "nft завершился с {0}",
        "failed to check the runa_net table: {0}" => "не удалось проверить таблицу runa_net: {0}",
        "nft delete table: {0}" => "nft delete table: {0}",
        "helper state file is corrupted ({0}); run reset or delete {1}" => {
            "файл состояния helper повреждён ({0}); выполните reset или удалите {1}"
        }
        "Failed to read helper state: {0}" => "Не удалось прочитать состояние helper: {0}",
        "nft not found" => "nft не найден",
        "Join request for network {0} sent" => "Запрос на подключение к сети {0} отправлен",
        "Network {0} not found in ZeroTier — join it first" => {
            "Сеть {0} не найдена в ZeroTier — сначала подключитесь к ней"
        }
        "ZeroTier did not apply allowDefault=0/allowGlobal=0" => {
            "ZeroTier не применил allowDefault=0/allowGlobal=0"
        }
        "nftables (nft) is not installed — Runa rules were not applied" => {
            "nftables (nft) не установлен — правила Runa не применены"
        }
        "Failed to apply nftables rules: {0}" => "Не удалось применить правила nftables: {0}",
        "Failed to save helper state: {0}" => "Не удалось сохранить состояние helper: {0}",
        "Network {0} is prepared: TCP {1} is open only on {2}" => {
            "Сеть {0} подготовлена: TCP {1} открыт только на {2}"
        }
        "The network is not prepared yet — run prepare first" => {
            "Сеть ещё не подготовлена — сначала выполните prepare"
        }
        "Network {0} is no longer joined" => "Сеть {0} больше не подключена",
        "nftables (nft) is not installed" => "nftables (nft) не установлен",
        "Failed to update the nftables port: {0}" => "Не удалось обновить порт в nftables: {0}",
        "Runa rule updated: TCP {0} on {1}" => "Правило Runa обновлено: TCP {0} на {1}",
        "nft not found — delete the inet runa_net table manually" => {
            "nft не найден — таблицу inet runa_net удалите вручную"
        }
        "zerotier-cli not found — failed to restore allowDefault/allowGlobal" => {
            "zerotier-cli не найден — не удалось вернуть allowDefault/allowGlobal"
        }
        "Reset was incomplete: {0}" => "Сброс выполнен не полностью: {0}",
        "failed to delete {0}: {1}" => "не удалось удалить {0}: {1}",
        "Runa settings reset: the inet runa_net table is removed and ZeroTier flags are restored" => {
            "Настройки Runa сброшены: таблица inet runa_net удалена, флаги ZeroTier восстановлены"
        }
        "Root privileges are required to grant ZeroTier access" => {
            "Для выдачи доступа ZeroTier нужны права root"
        }
        "Cannot determine which user to grant access to (PKEXEC_UID/SUDO_UID missing)" => {
            "Не удалось определить пользователя для выдачи доступа (нет PKEXEC_UID/SUDO_UID)"
        }
        "Refusing to grant ZeroTier access to root" => {
            "Отказ выдавать доступ ZeroTier пользователю root"
        }
        "ZeroTier authtoken not found: {0}" => "authtoken ZeroTier не найден: {0}",
        "setfacl (acl package) is not installed" => "setfacl (пакет acl) не установлен",
        "Install the acl package, then run: sudo setfacl -m u:<uid>:r /var/lib/zerotier-one/authtoken.secret" => {
            "Установите пакет acl, затем выполните: sudo setfacl -m u:<uid>:r /var/lib/zerotier-one/authtoken.secret"
        }
        "failed to run setfacl: {0}" => "не удалось запустить setfacl: {0}",
        "setfacl failed: {0}" => "setfacl завершился с ошибкой: {0}",
        "Read access to {0} granted for user {1}. zerotier-cli now works without root." => {
            "Чтение {0} разрешено пользователю {1}. Теперь zerotier-cli работает без root."
        }
        "Requesting administrator rights (polkit)…" => "Запрос прав администратора (polkit)…",
        "Administrator authorisation was cancelled" => "Авторизация администратора отменена",
        "Administrator authorisation was cancelled or failed: {0}" => {
            "Авторизация администратора отменена или не удалась: {0}"
        }
        // -------------------------------------------------- GUI backend/worker
        "Create your first build" => "Создайте первую сборку",
        "Select a build or launch it" => "Выберите сборку или запустите её",
        "Build {0} not found" => "Сборка {0} не найдена",
        "No build selected" => "Сборка не выбрана",
        "Build is ready to install or launch" => "Сборка готова к установке/запуску",
        "Build {0} created" => "Создана сборка {0}",
        "Error: {0}" => "Ошибка: {0}",
        "Build {0} removed" => "Сборка {0} удалена",
        "Select a build first" => "Сначала выберите сборку",
        "Loading mods from Modrinth…" => "Загружаю моды с Modrinth…",
        "Mod list error: {0}" => "Ошибка списка модов: {0}",
        "No mod selected" => "Не выбрано ни одного мода",
        "Installing selected mods…" => "Установка выбранных модов…",
        "Cannot create {0}: {1}" => "Не удалось создать {0}: {1}",
        "Mods folder opened" => "Открыта папка модов",
        "Cannot open {0}: {1}" => "Не удалось открыть {0}: {1}",
        "Mod {0} removed" => "Удалён мод {0}",
        "Player name cannot be empty" => "Имя игрока не может быть пустым",
        "Data directory changed" => "Каталог данных изменён",
        "ZeroTier network selected" => "Сеть ZeroTier выбрана",
        "ZeroTier network cleared" => "Сеть ZeroTier не выбрана",
        "Invalid network ID: {0}" => "Некорректный network ID: {0}",
        "Joining network {0}…" => "Подключение к сети {0}…",
        "Port must be in range 1..65535" => "Порт должен быть в диапазоне 1..65535",
        "Preparing network and nftables rules…" => "Подготовка сети и правил nftables…",
        "Updating Runa rule to port {0}…" => "Обновление правила Runa на порт {0}…",
        "Resetting Runa settings…" => "Сброс настроек Runa…",
        "Server not saved: {0}" => "Сервер не сохранён: {0}",
        "Server {0} saved" => "Сервер {0} сохранён",
        "Server save error: {0}" => "Ошибка сохранения сервера: {0}",
        "Server {0} removed" => "Сервер {0} удалён",
        "Game exited (code {0})" => "Игра завершилась (код {0})",
        "Mods found: {0}" => "Найдено модов: {0}",
        "Open to LAN detected on port {0}; Runa network is not prepared" => {
            "Open to LAN обнаружен на порту {0}; сеть Runa не подготовлена"
        }
        "Auto-updating Runa rule to port {0}…" => "Автообновление правила Runa на порт {0}…",
        "Open to LAN detected on port {0}. Confirm updating the Runa rule." => {
            "Обнаружен Open to LAN на порту {0}. Подтвердите обновление правила Runa."
        }
        "Select or create a build first" => "Сначала выберите или создайте сборку",
        "Opened folder {0}" => "Открыта папка {0}",
        "Preparing build {0}…" => "Подготовка сборки {0}…",
        "{0} files" => "{0} файлов",
        "Build {0} installed" => "Сборка {0} установлена",
        "Game launched" => "Игра запущена",
        "Preparing to install mods ({0})…" => "Подготовка установки модов ({0})…",
        "Downloading mod {0} ({1}/{2})…" => "Скачиваю мод {0} ({1}/{2})…",
        "Mods installed: {0}" => "Установлено модов: {0}",
        "Installed: {0}, errors: {1} — {2}" => "Установлено: {0}, ошибок: {1} — {2}",
        "ZeroTier diagnostics failed: {0}" => "Не удалось выполнить диагностику ZeroTier: {0}",
        "Done" => "Готово",
        // ----------------------------------------------------- GUI CLI help
        "Runa GUI — wrapper over runa-core" => "Runa GUI — обёртка над runa-core",
        "Usage: runa-gui [--version] [--help]" => "Использование: runa-gui [--version] [--help]",
        "Data directory is set by RUNA_ROOT (or RUNA_DATA)." => {
            "Каталог данных задаётся переменной RUNA_ROOT (или RUNA_DATA)."
        }
        "Arguments: [build] [--user NAME] [--no-assets]" => {
            "Аргументы: [сборка] [--user ИМЯ] [--no-assets]"
        }
        "unknown argument: {0}" => "неизвестный аргумент: {0}",
        "invalid value for --language: {0}" => "неверное значение для --language: {0}",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_language_values() {
        assert_eq!(Language::parse("auto"), Some(Language::Auto));
        assert_eq!(Language::parse("EN"), Some(Language::En));
        assert_eq!(Language::parse("ru"), Some(Language::Ru));
        assert_eq!(Language::parse("de"), None);
        assert_eq!(Language::default(), Language::Auto);
    }

    #[test]
    fn formats_russian_templates() {
        assert_eq!(
            tr_in(Resolved::En, "Build {0} removed"),
            "Build {0} removed"
        );
        assert_eq!(
            tr_in(Resolved::Ru, "Build {0} removed"),
            "Сборка {0} удалена"
        );
    }
}
