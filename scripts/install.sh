#!/usr/bin/env bash
# Runa — install the CLI, optional GUI, and optional ZeroTier helper.
#
# The CLI is always installed. The GUI and the privileged network helper are
# optional and are selected either interactively or with explicit flags.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/hexas1x/runamc/main/scripts/install.sh | bash
#   curl -fsSL ... | bash -s -- --version v0.1.10
#   curl -fsSL ... | bash -s -- --gui --no-helper
#   curl -fsSL ... | bash -s -- --no-gui --helper
#   ./scripts/install.sh --prefix /usr/local
#   ./scripts/install.sh --uninstall
#
# Flags:
#   --gui / --no-gui        install or skip the Qt/QML GUI (asks by default)
#   --helper / --no-helper  install or skip runa-net-helper (asks by default)
#   --version TAG           release tag, default: latest
#   --prefix DIR            install prefix for binaries, default: ~/.local
#   --uninstall             remove installed files
#
# Environment:
#   RUNA_VERSION=v0.1.10     same as --version
#   PREFIX=$HOME/.local     same as --prefix
#   RUNA_GUI=ask|yes|no     same as --gui/--no-gui
#   RUNA_HELPER=ask|yes|no  same as --helper/--no-helper
#   RUNA_HELPER_PATH=...    override the helper install path
#   RUNA_RELEASE_BASE=...   override the release download base (mirrors/tests)

set -euo pipefail

REPO="hexas1x/runamc"
VERSION="${RUNA_VERSION:-latest}"
PREFIX="${PREFIX:-$HOME/.local}"
UNINSTALL=0
GUI_MODE="${RUNA_GUI:-ask}"
HELPER_MODE="${RUNA_HELPER:-ask}"
GUI_EXPLICIT=0
HELPER_EXPLICIT=0
SYSTEM_HELPER="${RUNA_HELPER_PATH:-/usr/local/libexec/runa/runa-net-helper}"

usage() {
    cat <<'EOF'
Runa installer — CLI is always installed; GUI and network helper are optional.

Usage:
  curl -fsSL https://raw.githubusercontent.com/hexas1x/runamc/main/scripts/install.sh | bash
  curl -fsSL ... | bash -s -- --version v0.1.10
  curl -fsSL ... | bash -s -- --gui --no-helper
  curl -fsSL ... | bash -s -- --no-gui --helper
  ./scripts/install.sh --prefix /usr/local
  ./scripts/install.sh --uninstall

Flags:
  --gui / --no-gui        install or skip the Qt/QML GUI (asks by default)
  --helper / --no-helper  install or skip runa-net-helper (asks by default)
  --version TAG           release tag, default: latest
  --prefix DIR            install prefix for binaries, default: ~/.local
  --uninstall             remove installed files

Environment:
  RUNA_VERSION            same as --version
  PREFIX                  same as --prefix
  RUNA_GUI=ask|yes|no     same as --gui/--no-gui
  RUNA_HELPER=ask|yes|no  same as --helper/--no-helper
  RUNA_HELPER_PATH        override the helper install path
  RUNA_RELEASE_BASE       override the release download base (mirrors/tests)
EOF
}

normalize_mode() {
    case "${1,,}" in
        ask | "") echo ask ;;
        yes | y | 1 | true | on) echo yes ;;
        no | n | 0 | false | off) echo no ;;
        *)
            echo "error: expected ask, yes or no, got '$1'" >&2
            exit 2
            ;;
    esac
}

run_privileged() {
    if [[ $EUID -eq 0 ]]; then
        "$@"
    elif command -v sudo >/dev/null 2>&1; then
        sudo "$@"
    else
        echo "error: sudo is required for system paths (or use --no-helper)" >&2
        exit 1
    fi
}

path_needs_root() {
    local path="$1"
    [[ "$path" != "$HOME" && "$path" != "$HOME"/* ]]
}

prefix_needs_root() {
    path_needs_root "$PREFIX"
}

helper_needs_root() {
    path_needs_root "$SYSTEM_HELPER"
}

prefix_install() {
    local mode="$1" src="$2" dest="$3"
    if prefix_needs_root; then
        run_privileged install -Dm"$mode" "$src" "$dest"
    else
        install -Dm"$mode" "$src" "$dest"
    fi
}

download() {
    local url="$1" dest="$2"
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL --retry 2 "$url" -o "$dest"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO "$dest" "$url"
    else
        echo "error: curl or wget is required" >&2
        exit 1
    fi
}

ask_yes_no() {
    local prompt="$1" interactive_default="$2" noninteractive_default="$3" answer tty_fd
    if ! { exec {tty_fd}<>/dev/tty; } 2>/dev/null; then
        if [[ "$noninteractive_default" == "yes" ]]; then
            return 0
        else
            return 1
        fi
    fi
    while true; do
        printf '%s' "$prompt" >&"$tty_fd"
        if ! IFS= read -r answer <&"$tty_fd"; then
            exec {tty_fd}>&-
            if [[ "$noninteractive_default" == "yes" ]]; then
                return 0
            else
                return 1
            fi
        fi
        answer="${answer:-$interactive_default}"
        case "${answer,,}" in
            y | yes | д | да)
                exec {tty_fd}>&-
                return 0
                ;;
            n | no | н | нет)
                exec {tty_fd}>&-
                return 1
                ;;
            *) printf 'Please answer yes or no.\n' >&"$tty_fd" ;;
        esac
    done
}

verify_asset() {
    local file="$1" name="$2" expected actual
    if [[ ! -f "$TMP/SHA256SUMS" ]]; then
        echo "warning: SHA256SUMS not found; skipping checksum for $name" >&2
        return 0
    fi
    expected="$(awk -v name="$name" '$2 == name { print $1; exit }' "$TMP/SHA256SUMS")"
    if [[ -z "$expected" ]]; then
        echo "warning: $name is not listed in SHA256SUMS; skipping checksum" >&2
        return 0
    fi
    if command -v sha256sum >/dev/null 2>&1; then
        actual="$(sha256sum "$file" | awk '{ print $1 }')"
    elif command -v shasum >/dev/null 2>&1; then
        actual="$(shasum -a 256 "$file" | awk '{ print $1 }')"
    else
        echo "warning: sha256sum/shasum not found; skipping checksum for $name" >&2
        return 0
    fi
    if [[ "$actual" != "$expected" ]]; then
        echo "error: checksum mismatch for $name" >&2
        echo "  expected: $expected" >&2
        echo "  actual:   $actual" >&2
        exit 1
    fi
    echo "==> checksum ok: $name"
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --version)
            VERSION="${2:?--version requires a tag, e.g. v0.1.10}"
            shift 2
            ;;
        --prefix)
            PREFIX="${2:?--prefix requires a directory}"
            shift 2
            ;;
        --gui)
            GUI_MODE="yes"
            GUI_EXPLICIT=1
            shift
            ;;
        --no-gui)
            GUI_MODE="no"
            GUI_EXPLICIT=1
            shift
            ;;
        --helper)
            HELPER_MODE="yes"
            HELPER_EXPLICIT=1
            shift
            ;;
        --no-helper)
            HELPER_MODE="no"
            HELPER_EXPLICIT=1
            shift
            ;;
        --uninstall)
            UNINSTALL=1
            shift
            ;;
        -h | --help)
            usage
            exit 0
            ;;
        *)
            echo "error: unknown argument '$1'" >&2
            usage >&2
            exit 1
            ;;
    esac
done

GUI_MODE="$(normalize_mode "$GUI_MODE")"
HELPER_MODE="$(normalize_mode "$HELPER_MODE")"

BIN_DIR="$PREFIX/bin"
CLI_BIN="$BIN_DIR/runa"
GUI_BIN="$BIN_DIR/runa-gui"

if [[ "$PREFIX" == "$HOME/.local" && -n "${XDG_DATA_HOME:-}" ]]; then
    DATA_DIR="$XDG_DATA_HOME"
else
    DATA_DIR="$PREFIX/share"
fi
APPS_DIR="$DATA_DIR/applications"
ICON_DIR="$DATA_DIR/icons/hicolor/scalable/apps"
DESKTOP_FILE="$APPS_DIR/runa.desktop"
ICON_FILE="$ICON_DIR/runa.svg"

update_desktop_database() {
    command -v update-desktop-database >/dev/null 2>&1 || return 0
    if prefix_needs_root; then
        run_privileged update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
    else
        update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
    fi
}

if [[ "$UNINSTALL" -eq 1 ]]; then
    if prefix_needs_root; then
        run_privileged rm -f "$CLI_BIN" "$GUI_BIN" "$DESKTOP_FILE" "$ICON_FILE"
    else
        rm -f "$CLI_BIN" "$GUI_BIN" "$DESKTOP_FILE" "$ICON_FILE"
    fi
    if [[ "$HELPER_MODE" != "no" && ( -e "$SYSTEM_HELPER" || -d "$(dirname "$SYSTEM_HELPER")" ) ]]; then
        if helper_needs_root; then
            run_privileged rm -f "$SYSTEM_HELPER"
            run_privileged rmdir "$(dirname "$SYSTEM_HELPER")" 2>/dev/null || true
        else
            rm -f "$SYSTEM_HELPER"
            rmdir "$(dirname "$SYSTEM_HELPER")" 2>/dev/null || true
        fi
    fi
    update_desktop_database
    echo "==> removed Runa from $PREFIX"
    exit 0
fi

OS="$(uname -s)"
ARCH="$(uname -m)"
case "$OS:$ARCH" in
    Linux:x86_64 | Linux:amd64)
        TARGET="x86_64-unknown-linux-gnu"
        ;;
    *)
        echo "error: unsupported platform $OS $ARCH" >&2
        echo "       supported: Linux x86_64" >&2
        exit 1
        ;;
esac

if [[ -n "${RUNA_RELEASE_BASE:-}" ]]; then
    BASE="${RUNA_RELEASE_BASE%/}"
    RAW_REF="main"
elif [[ "$VERSION" == "latest" ]]; then
    BASE="https://github.com/$REPO/releases/latest/download"
    RAW_REF="main"
else
    TAG="$VERSION"
    [[ "$TAG" == v* ]] || TAG="v$TAG"
    BASE="https://github.com/$REPO/releases/download/$TAG"
    RAW_REF="$TAG"
fi
ICON_FALLBACK_URL="https://raw.githubusercontent.com/$REPO/$RAW_REF/assets/runa.svg"

if [[ "$GUI_MODE" == "ask" ]]; then
    if ask_yes_no "Install the GUI launcher (runa-gui)? [Y/n] " yes no; then
        GUI=1
    else
        GUI=0
    fi
elif [[ "$GUI_MODE" == "yes" ]]; then
    GUI=1
else
    GUI=0
fi

if [[ "$HELPER_MODE" == "ask" ]]; then
    if ask_yes_no "Install the network helper (ZeroTier firewall)? [y/N] " no no; then
        HELPER=1
    else
        HELPER=0
    fi
elif [[ "$HELPER_MODE" == "yes" ]]; then
    HELPER=1
else
    HELPER=0
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

ASSET_CLI="runa-$TARGET"
echo "==> downloading $BASE/$ASSET_CLI"
if ! download "$BASE/$ASSET_CLI" "$TMP/cli"; then
    echo "error: failed to download $BASE/$ASSET_CLI" >&2
    exit 1
fi

ASSET_GUI=""
if [[ "$GUI" -eq 1 ]]; then
    ASSET_GUI="runa-gui-$TARGET"
    echo "==> downloading $BASE/$ASSET_GUI"
    if ! download "$BASE/$ASSET_GUI" "$TMP/gui" 2>/dev/null; then
        echo "==> runa-gui-$TARGET not found, trying runa-gui"
        ASSET_GUI="runa-gui"
        echo "==> downloading $BASE/$ASSET_GUI"
        if ! download "$BASE/$ASSET_GUI" "$TMP/gui" 2>/dev/null; then
            if [[ "$GUI_EXPLICIT" -eq 1 ]]; then
                echo "error: this release does not contain runa-gui for Linux x86_64" >&2
                exit 1
            fi
            echo "warning: this release does not contain runa-gui; installing CLI only" >&2
            GUI=0
            ASSET_GUI=""
        fi
    fi
fi

ASSET_HELPER=""
if [[ "$HELPER" -eq 1 ]]; then
    ASSET_HELPER="runa-net-helper-$TARGET"
    echo "==> downloading $BASE/$ASSET_HELPER"
    if ! download "$BASE/$ASSET_HELPER" "$TMP/helper" 2>/dev/null; then
        echo "==> runa-net-helper-$TARGET not found, trying runa-net-helper"
        ASSET_HELPER="runa-net-helper"
        echo "==> downloading $BASE/$ASSET_HELPER"
        if ! download "$BASE/$ASSET_HELPER" "$TMP/helper" 2>/dev/null; then
            if [[ "$HELPER_EXPLICIT" -eq 1 ]]; then
                echo "error: this release does not contain runa-net-helper" >&2
                exit 1
            fi
            echo "warning: this release does not contain runa-net-helper; skipping it" >&2
            HELPER=0
            ASSET_HELPER=""
        fi
    fi
fi

GUI_DEPS_SCRIPT=""
GUI_DEPS_FROM_RELEASE=0
if [[ "$GUI" -eq 1 ]]; then
    ASSET_DEPS="gui-deps.sh"
    if download "$BASE/$ASSET_DEPS" "$TMP/gui-deps.sh" 2>/dev/null && [[ -s "$TMP/gui-deps.sh" ]]; then
        GUI_DEPS_FROM_RELEASE=1
    elif download "https://raw.githubusercontent.com/$REPO/$RAW_REF/scripts/gui-deps.sh" "$TMP/gui-deps.sh" 2>/dev/null && [[ -s "$TMP/gui-deps.sh" ]]; then
        GUI_DEPS_FROM_RELEASE=0
    else
        rm -f "$TMP/gui-deps.sh"
    fi
    [[ -s "$TMP/gui-deps.sh" ]] && GUI_DEPS_SCRIPT="$TMP/gui-deps.sh"
fi

if download "$BASE/SHA256SUMS" "$TMP/SHA256SUMS" 2>/dev/null; then
    verify_asset "$TMP/cli" "$ASSET_CLI"
    if [[ "$GUI" -eq 1 ]]; then
        verify_asset "$TMP/gui" "$ASSET_GUI"
        if [[ "$GUI_DEPS_FROM_RELEASE" -eq 1 && -n "$GUI_DEPS_SCRIPT" ]]; then
            verify_asset "$TMP/gui-deps.sh" "$ASSET_DEPS"
        fi
    fi
    if [[ "$HELPER" -eq 1 ]]; then
        verify_asset "$TMP/helper" "$ASSET_HELPER"
    fi
else
    echo "warning: SHA256SUMS not found; skipping checksum verification" >&2
fi

if [[ "$GUI" -eq 1 ]]; then
    if download "$BASE/runa.svg" "$TMP/runa.svg" 2>/dev/null; then
        verify_asset "$TMP/runa.svg" "runa.svg"
    elif download "$ICON_FALLBACK_URL" "$TMP/runa.svg" 2>/dev/null; then
        echo "==> downloaded icon from repository"
    else
        echo "warning: runa.svg not found; the desktop entry will have no icon" >&2
    fi
fi

echo "==> installing CLI to $CLI_BIN"
prefix_install 0755 "$TMP/cli" "$CLI_BIN"

if [[ "$GUI" -eq 1 ]]; then
    echo "==> installing GUI to $GUI_BIN"
    prefix_install 0755 "$TMP/gui" "$GUI_BIN"

    escaped_gui="${GUI_BIN//\\/\\\\}"
    escaped_gui="${escaped_gui//\"/\\\"}"
    cat > "$TMP/runa.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Runa
Comment=Offline Minecraft launcher
Exec="$escaped_gui"
Icon=runa
Terminal=false
Categories=Game;
EOF
    echo "==> installing desktop entry to $DESKTOP_FILE"
    prefix_install 0644 "$TMP/runa.desktop" "$DESKTOP_FILE"
    if [[ -f "$TMP/runa.svg" ]]; then
        prefix_install 0644 "$TMP/runa.svg" "$ICON_FILE"
    fi
    update_desktop_database

    if [[ -n "$GUI_DEPS_SCRIPT" ]]; then
        bash "$GUI_DEPS_SCRIPT" "$TMP/gui" || true
    elif command -v ldd >/dev/null 2>&1; then
        missing_libs="$(LC_ALL=C ldd "$TMP/gui" 2>/dev/null | awk '/not found/ { print $1 }' | sort -u | tr '\n' ' ')"
        if [[ -n "$missing_libs" ]]; then
            echo "warning: GUI runtime libraries are missing: $missing_libs" >&2
            echo "         install the Qt 6 / QML runtime for your distribution" >&2
        fi
    fi
fi

if [[ "$HELPER" -eq 1 ]]; then
    echo "==> installing helper to $SYSTEM_HELPER (mode 755, no setuid)"
    if helper_needs_root; then
        run_privileged install -Dm0755 "$TMP/helper" "$SYSTEM_HELPER"
    else
        install -Dm0755 "$TMP/helper" "$SYSTEM_HELPER"
    fi

    command -v nft >/dev/null 2>&1 || {
        echo "warning: nft not found; install nftables for the Runa firewall" >&2
    }
    command -v pkexec >/dev/null 2>&1 || {
        echo "warning: pkexec not found; install polkit to authorize the helper" >&2
    }
    command -v zerotier-cli >/dev/null 2>&1 || {
        echo "note: ZeroTier One is not installed; install zerotier-one to use Friends networking"
    }
fi

echo "==> done:"
echo "    CLI: $CLI_BIN"
if [[ "$GUI" -eq 1 ]]; then
    echo "    GUI: $GUI_BIN"
    echo "    app: $DESKTOP_FILE"
fi
if [[ "$HELPER" -eq 1 ]]; then
    echo "    helper: $SYSTEM_HELPER"
fi

if [[ ":$PATH:" != *":$BIN_DIR:"* ]]; then
    echo
    echo "note: $BIN_DIR is not in PATH; add it to your shell profile:"
    echo "      export PATH=\"$BIN_DIR:\$PATH\""
fi
