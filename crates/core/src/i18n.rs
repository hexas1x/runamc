//! Localisation shared by `runa-core`, the CLI and the GUI.
//!
//! Language selection order: explicit `language` in the shared config wins;
//! otherwise the system locale file (`/etc/locale.conf`, then Debian's
//! `/etc/default/locale`) decides between Russian and English. Callers pass
//! English source strings to [`tr`] / [`tf`] and get the active language back.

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

/// Locale files read in order (systemd and Debian/Ubuntu layouts).
const LOCALE_FILES: &[&str] = &["/etc/locale.conf", "/etc/default/locale"];
/// Locale keys in lookup priority order.
const LOCALE_KEYS: &[&str] = &["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"];

/// Parse a systemd/Debian locale file (`KEY=value`, optional `export`, quotes
/// and comments) and return the effective locale value.
fn parse_locale_file(text: &str) -> Option<String> {
    let mut values: [Option<String>; 4] = Default::default();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line).trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let Some(index) = LOCALE_KEYS.iter().position(|known| *known == key) else {
            continue;
        };
        let value = value.trim().trim_matches(['"', '\'']).trim();
        if !value.is_empty() {
            values[index] = Some(value.to_string());
        }
    }
    values.into_iter().flatten().next()
}

/// Raw locale string from the system locale file, or `"en"` as a fallback.
/// Environment variables are intentionally not consulted.
pub fn system_locale() -> String {
    for path in LOCALE_FILES {
        if let Ok(text) = std::fs::read_to_string(path)
            && let Some(locale) = parse_locale_file(&text)
        {
            return locale;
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
        "  runa -Bm <name> [l|s <q>|a <slug>|f <path>|F <dir>|r <file>|d]  build mods" => {
            "  runa -Bm <имя> [l|s <з>|a <slug>|f <путь>|F <папка>|r <файл>|d]  моды сборки"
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
        "  runa -Zo                         net unprepare (remove firewall rules)" => {
            "  runa -Zo                         сеть: убрать правила (unprepare)"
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
        "Prepare a PRIVATE network and Runa's firewall rules via the helper" => {
            "Подготовить приватную сеть и правила фаервола Runa через helper"
        }
        "ZeroTier network ID (default: selected in config)" => {
            "ID сети ZeroTier (по умолчанию выбранная в конфиге)"
        }
        "Minecraft TCP port (default: config zerotierPort)" => {
            "TCP-порт Minecraft (по умолчанию zerotierPort из конфига)"
        }
        "Update the open Minecraft port in Runa's firewall rules" => {
            "Обновить открытый порт Minecraft в правилах фаервола Runa"
        }
        "Minecraft TCP port" => "TCP-порт Minecraft",
        "Remove Runa's firewall rules (nftables, firewalld, ufw, iptables) without restoring ZeroTier flags" => {
            "Удалить правила фаервола Runa (nftables, firewalld, ufw, iptables), не трогая флаги ZeroTier"
        }
        "Remove Runa's firewall rules and restore ZeroTier flags Runa changed" => {
            "Удалить правила фаервола Runa и вернуть изменённые флаги ZeroTier"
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
        // --------------------------------------------------- CLI servers help
        "Manage local dedicated Minecraft servers (auto-created or imported folders)" => {
            "Управление локальными выделенными серверами (создание или импорт папки)"
        }
        "List registered servers" => "Список серверов",
        "Create a server folder and install vanilla/NeoForge files" => {
            "Создать папку сервера и установить vanilla/NeoForge"
        }
        "Server name (folder name)" => "Имя сервера (имя папки)",
        "Minecraft version id (e.g. 1.21.1)" => "ID версии Minecraft (напр. 1.21.1)",
        "JVM memory in MiB" => "Память JVM в МиБ",
        "Create metadata only without downloading server files" => {
            "Создать только метаданные без скачивания файлов сервера"
        }
        "Import an existing server folder" => "Импортировать существующую папку сервера",
        "Server name in Runa" => "Имя сервера в Runa",
        "Existing server folder" => "Существующая папка сервера",
        "Minecraft version (auto-detected for NeoForge)" => {
            "Версия Minecraft (автоопределение для NeoForge)"
        }
        "Pin/override the NeoForge version" => "Зафиксировать/переопределить версию NeoForge",
        "Override the Minecraft TCP port" => "Переопределить TCP-порт Minecraft",
        "Override JVM memory in MiB" => "Переопределить память JVM в МиБ",
        "Show server details" => "Показать информацию о сервере",
        "Unregister a server (optionally delete its folder and worlds)" => {
            "Убрать сервер из Runa (при желании удалить папку и миры)"
        }
        "Delete the whole server folder including worlds and mods" => {
            "Удалить всю папку сервера вместе с мирами и модами"
        }
        "Install (if needed) and start a server" => {
            "Установить (при необходимости) и запустить сервер"
        }
        "Delete the server's worlds so a fresh map is generated on next start" => {
            "Удалить миры сервера, чтобы при следующем запуске создалась новая карта"
        }
        "Override and save JVM memory in MiB" => "Переопределить и сохранить память JVM в МиБ",
        "Run in the background (PID file + log file)" => "Запустить в фоне (PID-файл и лог-файл)",
        "Prepare/update Runa's firewall rules for the server port via the helper" => {
            "Подготовить/обновить правила фаервола Runa для порта сервера через helper"
        }
        "Prepare or remove Runa's firewall rules for a server folder" => {
            "Подготовить или убрать правила фаервола Runa для папки сервера"
        }
        "Override the server's TCP port" => "Переопределить TCP-порт сервера",
        "Remove Runa's firewall rules instead of creating them" => {
            "Удалить правила фаервола Runa вместо создания"
        }
        "Print JSON" => "Вывести JSON",
        "Stop a running server" => "Остановить запущенный сервер",
        "Show whether a server is running" => "Показать, запущен ли сервер",
        "Manage mods of a server (Modrinth)" => "Управление модами сервера (Modrinth)",
        "Search Modrinth for this server's version and loader" => {
            "Поиск модов на Modrinth для версии и загрузчика сервера"
        }
        "Print the server's mods folder (drop manual jars here)" => {
            "Показать папку модов сервера (сюда кладут jar вручную)"
        }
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
        "added {0} {1} from {2} -> {3}" => "добавлено {0} {1} из {2} -> {3}",
        "renamed {0} -> {1} (name already taken)" => "переименован {0} -> {1} (имя уже занято)",
        "skipped {0} duplicate(s): {1}" => "пропущено копий: {0} ({1})",
        "ignored {0} file(s) that are not {1}" => {
            "проигнорировано файлов не из категории «{1}»: {0}"
        }
        "Copy every .jar from a folder into mods/, skipping duplicates" => {
            "Скопировать все .jar из папки в mods/ без дублей"
        }
        "Copy every .zip from a folder into resourcepacks/, skipping duplicates" => {
            "Скопировать все .zip из папки в resourcepacks/ без дублей"
        }
        "Copy every .zip from a folder into shaderpacks/, skipping duplicates" => {
            "Скопировать все .zip из папки в shaderpacks/ без дублей"
        }
        "removed {0}" => "удалён {0}",
        "no {0} in {1}" => "в {1} нет {0}",
        "Manage resource packs of a build (Modrinth or local .zip)" => {
            "Управление ресурспаками сборки (Modrinth или локальный .zip)"
        }
        "List installed resource pack files" => "Список установленных ресурспаков",
        "Search Modrinth for this build's version" => "Поиск в Modrinth под версию этой сборки",
        "Download a resource pack by slug into resourcepacks/" => {
            "Скачать ресурспак по slug в resourcepacks/"
        }
        "Copy a locally downloaded .zip into resourcepacks/" => {
            "Скопировать локальный .zip в resourcepacks/"
        }
        "Delete a resource pack file by name" => "Удалить файл ресурспака по имени",
        "Print the build's resourcepacks folder (drop manual zips here)" => {
            "Показать папку resourcepacks сборки (сюда кладут свои .zip)"
        }
        "Manage shader packs of a build (Modrinth or local .zip)" => {
            "Управление шейдерами сборки (Modrinth или локальный .zip)"
        }
        "List installed shader pack files" => "Список установленных шейдеров",
        "Download a shader pack by slug into shaderpacks/" => {
            "Скачать шейдеры по slug в shaderpacks/"
        }
        "Copy a locally downloaded .zip into shaderpacks/" => {
            "Скопировать локальный .zip в shaderpacks/"
        }
        "Delete a shader pack file by name" => "Удалить файл шейдеров по имени",
        "Print the build's shaderpacks folder (drop manual zips here)" => {
            "Показать папку shaderpacks сборки (сюда кладут свои .zip)"
        }
        "Manage resource packs of a server (Modrinth, local .zip, active pack)" => {
            "Управление ресурспаками сервера (Modrinth, локальный .zip, активный пак)"
        }
        "Search Modrinth for this server's version" => "Поиск в Modrinth под версию этого сервера",
        "Print the server's resourcepacks folder (drop manual zips here)" => {
            "Показать папку resourcepacks сервера (сюда кладут свои .zip)"
        }
        "Advertise a local pack to joining players (writes server.properties)" => {
            "Предложить локальный пак игрокам (пишет server.properties)"
        }
        "File name inside resourcepacks/" => "Имя файла в resourcepacks/",
        "Public http(s) URL clients can download the pack from" => {
            "Публичный http(s)-URL, откуда клиенты скачают пак"
        }
        "Kick clients that decline the pack (require-resource-pack)" => {
            "Кикать клиентов, отказавшихся от пака (require-resource-pack)"
        }
        "Stop advertising a resource pack" => "Перестать предлагать ресурспак",
        "Show the pack currently advertised in server.properties" => {
            "Показать пак, указанный сейчас в server.properties"
        }
        "serving resource pack {0} to players: {1}" => "ресурспак {0} предлагается игрокам: {1}",
        "sha1:     {0}" => "sha1:     {0}",
        "required: {0}" => "обязателен: {0}",
        "required:      {0}" => "обязателен:   {0}",
        "resource pack: {0}" => "ресурспак: {0}",
        "sha1:          {0}" => "sha1:          {0}",
        "resource pack disabled; players use their own packs" => {
            "ресурспак отключён; игроки используют свои паки"
        }
        "no resource pack configured" => "ресурспак не настроен",
        "serving {0} at {1}; press Ctrl+C to stop" => {
            "раздаю {0} по адресу {1}; Ctrl+C — остановить"
        }
        "invalid resource pack file name: {0}" => "неверное имя файла ресурспака: {0}",
        "resource pack not found in {0}: {1}" => "ресурспак не найден в {0}: {1}",
        "warning: no ZeroTier or LAN address found; friends cannot reach 127.0.0.1" => {
            "предупреждение: не найден адрес ZeroTier или локальной сети; друзья не смогут открыть 127.0.0.1"
        }
        "resource pack host stopped; pack is no longer offered" => {
            "раздача ресурспака остановлена; пак больше не предлагается"
        }
        "Resource pack {0} is hosted at {1}" => "Ресурспак {0} раздаётся по адресу {1}",
        "Resource pack host TCP port {0} is open on {1}" => {
            "TCP-порт {0} раздатчика ресурспаков открыт на {1}"
        }
        "Resource pack host port closed" => "Порт раздатчика ресурспаков закрыт",
        "Failed to update nftables: {0}" => "Не удалось обновить nftables: {0}",
        "Resource pack host started, but the firewall port could not be opened: {0}" => {
            "Раздатчик ресурспака запущен, но порт в фаерволе открыть не удалось: {0}"
        }
        "Resource pack was not offered: the firewall port could not be opened: {0}" => {
            "Ресурспак не предложен: не удалось открыть порт в фаерволе: {0}"
        }
        "Resource pack host port could not be reopened: {0}" => {
            "Не удалось заново открыть порт раздатчика ресурспака: {0}"
        }
        "Resource pack host is not running; resource pack disabled on server {0}" => {
            "Раздатчик ресурспака не запущен; ресурспак отключён на сервере {0}"
        }
        "Resource pack disabled on server {0}: its local host is not running" => {
            "Ресурспак отключён на сервере {0}: его локальный раздатчик не запущен"
        }
        "warning: could not close the pack host firewall port: {0}" => {
            "предупреждение: не удалось закрыть порт раздатчика в фаерволе: {0}"
        }
        // ------------------------------------------------------ CLI servers
        "no servers yet — create one with: runa server new <name> --version <mc>" => {
            "серверов пока нет — создайте: runa server new <имя> --version <mc>"
        }
        "--loader-version only applies to neoforge servers" => {
            "--loader-version применим только к neoforge-серверам"
        }
        "created server {0} ({1}, {2}) at {3}" => "создан сервер {0} ({1}, {2}) в {3}",
        "You accept Minecraft EULA? [y/n]: " => "Принимаете Minecraft EULA? [y/n]: ",
        "note: eula.txt was not created — set eula=true later to accept the Minecraft EULA" => {
            "примечание: eula.txt не создан — позже поставьте eula=true, чтобы принять Minecraft EULA"
        }
        "installed {0} server files in {1} (java {2})" => {
            "файлы сервера {0} установлены в {1} (java {2})"
        }
        "imported server {0} ({1}, {2}, port {3}) at {4}" => {
            "импортирован сервер {0} ({1}, {2}, порт {3}) в {4}"
        }
        "server:   {0}" => "сервер:   {0}",
        "memory:   {0} MiB" => "память:   {0} МиБ",
        "eula:     {0}" => "eula:     {0}",
        "state:    {0}" => "состояние: {0}",
        "refusing to remove server {0} without --yes (worlds and mods may be lost with --files)" => {
            "отказ удалять сервер {0} без --yes (с --files миры и моды будут потеряны)"
        }
        "refusing to wipe server {0} without --yes (all worlds will be deleted)" => {
            "отказ сбрасывать сервер {0} без --yes (все миры будут удалены)"
        }
        "no worlds found on server {0}" => "у сервера {0} нет миров",
        "wiped worlds of server {0}: {1} folder(s) removed, {2} freed" => {
            "миры сервера {0} сброшены: удалено папок {1}, освобождено {2}"
        }
        "server {0} is running — stop it before wiping worlds" => {
            "сервер {0} запущен — остановите его перед сбросом миров"
        }
        "invalid level-name in server.properties: {0}" => {
            "некорректное значение level-name в server.properties: {0}"
        }
        "removed server {0} and deleted {1}" => "сервер {0} удалён вместе с {1}",
        "removed server {0} from Runa (files kept in {1})" => {
            "сервер {0} убран из Runa (файлы сохранены в {1})"
        }
        "warning: server port {0} differs from Runa network port {1}; use `runa server start {2} --net` or update the rule" => {
            "предупреждение: порт сервера {0} отличается от сетевого порта Runa {1}; используйте `runa server start {2} --net` или обновите правило"
        }
        "started server {0} in background (pid {1})" => "сервер {0} запущен в фоне (pid {1})",
        "log: {0}" => "лог: {0}",
        "stop with: runa server stop {0}" => "остановить: runa server stop {0}",
        "starting server {0} on port {1} (Ctrl+C or `stop` in console to stop)" => {
            "запуск сервера {0} на порту {1} (Ctrl+C или `stop` в консоли для остановки)"
        }
        "server {0} exited with code {1}" => "сервер {0} завершился с кодом {1}",
        "server {0} stopped" => "сервер {0} остановлен",
        "warning: server {0} did not stop within {1}s and was killed (pid {2})" => {
            "предупреждение: сервер {0} не остановился за {1} с и был убит (pid {2})"
        }
        "stopped server {0} (pid {1})" => "сервер {0} остановлен (pid {1})",
        "server: {0}" => "сервер: {0}",
        "state:  {0}" => "состояние: {0}",
        "pid:    {0}" => "pid:    {0}",
        "stale PID file (process is gone)" => "устаревший PID-файл (процесс завершён)",
        "port:   {0}" => "порт:   {0}",
        "folder: {0}" => "папка:  {0}",
        "Preparing Runa firewall for TCP {0}" => "Подготовка фаервола Runa для TCP {0}",
        "server reports TCP port {0}; updated zerotierPort in config" => {
            "сервер сообщил TCP-порт {0}; zerotierPort в конфиге обновлён"
        }
        "Runa firewall rule updated for TCP {0}" => "правило фаервола Runa обновлено для TCP {0}",
        "warning: failed to update Runa firewall for TCP {0}: {1}" => {
            "предупреждение: не удалось обновить фаервол Runa для TCP {0}: {1}"
        }
        "warning: failed to apply server TCP port {0}: {1}" => {
            "предупреждение: не удалось применить TCP-порт сервера {0}: {1}"
        }
        "warning: server port watcher stopped: {0}" => {
            "предупреждение: наблюдатель порта сервера остановлен: {0}"
        }
        "warning: failed to start server port watcher: {0}" => {
            "предупреждение: не удалось запустить наблюдатель порта сервера: {0}"
        }
        // --------------------------------------------------------- CLI net
        "Connecting to network {0}" => "Подключение к сети {0}",
        "network not selected: pass --network or `runa config set zerotierNetwork <id>`" => {
            "сеть не выбрана: укажите --network или `runa config set zerotierNetwork <id>`"
        }
        "Preparing network" => "Подготовка сети",
        "Updating port" => "Обновление порта",
        "Removing Runa firewall rules" => "Удаление правил фаервола Runa",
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
        "firewall {0}: {1}, Runa rule: {2}" => "фаервол {0}: {1}, правило Runa: {2}",
        "active" => "активен",
        "inactive" => "неактивен",
        "present" => "есть",
        "absent" => "нет",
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
        "failed to run firewall-cmd: {0}" => "не удалось запустить firewall-cmd: {0}",
        "firewall-cmd failed: {0}" => "firewall-cmd завершился с ошибкой: {0}",
        "failed to run ufw: {0}" => "не удалось запустить ufw: {0}",
        "ufw failed: {0}" => "ufw завершился с ошибкой: {0}",
        "failed to run {0}: {1}" => "не удалось запустить {0}: {1}",
        "{0} failed: {1}" => "{0} завершился с ошибкой: {1}",
        "Apply the firewall rule manually:" => "Примените правило фаервола вручную:",
        "Failed to configure firewall {0}: {1}" => "Не удалось настроить фаервол {0}: {1}",
        "Failed to remove firewall {0}: {1}" => "Не удалось удалить правило фаервола {0}: {1}",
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
        "Network {0} is prepared: TCP {1} is open only on {2} ({3})" => {
            "Сеть {0} подготовлена: TCP {1} открыт только на {2} ({3})"
        }
        "The network is not prepared yet — run prepare first" => {
            "Сеть ещё не подготовлена — сначала выполните prepare"
        }
        "Network {0} is no longer joined" => "Сеть {0} больше не подключена",
        "nftables (nft) is not installed" => "nftables (nft) не установлен",
        "Failed to update the nftables port: {0}" => "Не удалось обновить порт в nftables: {0}",
        "Runa rule updated: TCP {0} on {1}" => "Правило Runa обновлено: TCP {0} на {1}",
        "Runa rule updated: TCP {0} on {1} ({2})" => "Правило Runa обновлено: TCP {0} на {1} ({2})",
        "nft not found — delete the inet runa_net table manually" => {
            "nft не найден — таблицу inet runa_net удалите вручную"
        }
        "zerotier-cli not found — failed to restore allowDefault/allowGlobal" => {
            "zerotier-cli не найден — не удалось вернуть allowDefault/allowGlobal"
        }
        "Reset was incomplete: {0}" => "Сброс выполнен не полностью: {0}",
        "Unprepare was incomplete: {0}" => "Удаление правил выполнено не полностью: {0}",
        "failed to delete {0}: {1}" => "не удалось удалить {0}: {1}",
        "Runa firewall rules removed; ZeroTier settings were kept" => {
            "Правила фаервола Runa удалены; настройки ZeroTier сохранены"
        }
        "Runa settings reset: firewall rules are removed and ZeroTier flags are restored" => {
            "Настройки Runa сброшены: правила фаервола удалены, флаги ZeroTier восстановлены"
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
        "Unknown content kind: {0}" => "Неизвестный вид контента: {0}",
        "Loading resource packs from Modrinth…" => "Загружаю ресурспаки с Modrinth…",
        "Loading shader packs from Modrinth…" => "Загружаю шейдеры с Modrinth…",
        "No resource pack selected" => "Не выбрано ни одного ресурспака",
        "No shader pack selected" => "Не выбран ни один шейдер",
        "Installing selected resource packs…" => "Установка выбранных ресурспаков…",
        "Installing selected shader packs…" => "Установка выбранных шейдеров…",
        "Cannot add file: {0}" => "Не удалось добавить файл: {0}",
        "Resource pack {0} added" => "Ресурспак {0} добавлен",
        "Shader pack {0} added" => "Шейдер {0} добавлен",
        "Resource pack {0} removed" => "Удалён ресурспак {0}",
        "Shader pack {0} removed" => "Удалён шейдер {0}",
        "Resource packs found: {0}" => "Найдено ресурспаков: {0}",
        "Shader packs found: {0}" => "Найдено шейдеров: {0}",
        "Preparing to install resource packs ({0})…" => "Подготовка установки ресурспаков ({0})…",
        "Preparing to install shader packs ({0})…" => "Подготовка установки шейдеров ({0})…",
        "Downloading resource pack {0} ({1}/{2})…" => "Скачиваю ресурспак {0} ({1}/{2})…",
        "Downloading shader pack {0} ({1}/{2})…" => "Скачиваю шейдер {0} ({1}/{2})…",
        "Resource packs installed: {0}" => "Установлено ресурспаков: {0}",
        "Shader packs installed: {0}" => "Установлено шейдеров: {0}",
        "Resource pack {0} is offered to players" => "Ресурспак {0} предложен игрокам",
        "Cannot offer resource pack: {0}" => "Не удалось предложить ресурспак: {0}",
        "Cannot disable resource pack: {0}" => "Не удалось отключить ресурспак: {0}",
        "Cannot add resource pack: {0}" => "Не удалось добавить ресурспак: {0}",
        "Cannot remove resource pack: {0}" => "Не удалось удалить ресурспак: {0}",
        "Resource pack disabled — players use their own packs" => {
            "Ресурспак отключён — игроки используют свои паки"
        }
        "Server resource packs found: {0}" => "Найдено ресурспаков сервера: {0}",
        "Installing resource packs ({0})…" => "Установка ресурспаков ({0})…",
        "Server resource packs installed: {0}" => "Ресурспаки сервера установлены: {0}",
        "Done" => "Готово",
        // --------------------------------------------------- local servers GUI
        "Cannot accept EULA: {0}" => "Не удалось принять EULA: {0}",
        "Cannot add mod: {0}" => "Не удалось добавить мод: {0}",
        "Cannot create server: {0}" => "Не удалось создать сервер: {0}",
        "Cannot import server: {0}" => "Не удалось импортировать сервер: {0}",
        "Cannot open folder: {0}" => "Не удалось открыть папку: {0}",
        "Cannot read servers: {0}" => "Не удалось прочитать серверы: {0}",
        "Cannot remove mod: {0}" => "Не удалось удалить мод: {0}",
        "Cannot remove server: {0}" => "Не удалось удалить сервер: {0}",
        "Console input is available only for servers started from Runa" => {
            "Ввод команд доступен только для серверов, запущенных из Runa"
        }
        "Enter a server name" => "Введите имя сервера",
        "Enter the server folder path" => "Введите путь к папке сервера",
        "Invalid port: {0}" => "Неверный порт: {0}",
        "Minecraft EULA accepted for {0}" => "Minecraft EULA принята для {0}",
        "Mod {0} added" => "Мод {0} добавлен",
        "Server memory must be greater than 0 MiB" => "Память сервера должна быть больше 0 МиБ",
        "Server {0} and its files removed" => "Сервер {0} и его файлы удалены",
        "Server {0} created" => "Сервер {0} создан",
        "Server {0} imported" => "Сервер {0} импортирован",
        "Server {0} removed from Runa" => "Сервер {0} удалён из Runa",
        "Server {0} started (pid {1})" => "Сервер {0} запущен (pid {1})",
        "Server {0} stopped (code {1})" => "Сервер {0} остановлен (код {1})",
        "Server {0} was not found" => "Сервер {0} не найден",
        "Stop server {0} before removing it" => "Остановите сервер {0} перед удалением",
        "Stop server {0} before wiping its worlds" => "Остановите сервер {0} перед сбросом миров",
        "Wiping worlds of server {0}…" => "Сброс миров сервера {0}…",
        "Wiped worlds of server {0}: {1} folder(s), freed {2}" => {
            "Миры сервера {0} сброшены: папок {1}, освобождено {2}"
        }
        "No worlds found to wipe on server {0}" => "У сервера {0} нет миров для сброса",
        "Cannot wipe worlds: {0}" => "Не удалось сбросить миры: {0}",
        "Installing mods ({0})…" => "Установка модов ({0})…",
        "Installing server {0}…" => "Установка сервера {0}…",
        "Preparing server {0}…" => "Подготовка сервера {0}…",
        "Server mods installed: {0}" => "Моды сервера установлены: {0}",
        "Server {0} files installed" => "Файлы сервера {0} установлены",
        "Starting server {0}…" => "Запуск сервера {0}…",
        "Stopping server {0}…" => "Остановка сервера {0}…",
        "eula.txt is not accepted — accept the Minecraft EULA first" => {
            "eula.txt не принята — сначала примите Minecraft EULA"
        }
        "server memory must be greater than 0 MiB" => "память сервера должна быть больше 0 МиБ",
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
    fn parses_locale_files() {
        assert_eq!(
            parse_locale_file("LANG=ru_RU.UTF-8\n").as_deref(),
            Some("ru_RU.UTF-8")
        );
        assert_eq!(
            parse_locale_file("# comment\nexport LANG=\"ru_RU.UTF-8\"\n").as_deref(),
            Some("ru_RU.UTF-8")
        );
        assert_eq!(
            parse_locale_file("LANG=en_US.UTF-8\nLC_MESSAGES=ru_RU.UTF-8\n").as_deref(),
            Some("ru_RU.UTF-8")
        );
        assert_eq!(
            parse_locale_file("LC_ALL=C\nLANG=ru_RU.UTF-8\n").as_deref(),
            Some("C")
        );
        assert_eq!(
            parse_locale_file("LANGUAGE='ru:en'\n").as_deref(),
            Some("ru:en")
        );
        assert_eq!(parse_locale_file("UNRELATED=value\n"), None);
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
