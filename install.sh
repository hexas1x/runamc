#!/usr/bin/env bash
# Runa — install the ready-built binaries into the user's system.
# Installs `runa`, `runa-gui`, and `runa-net-helper` plus a desktop entry.
# Uses sudo automatically for system paths (e.g. the helper or a non-home prefix).
#
# Usage:
#   ./install.sh                    # install into ~/.local + helper into /usr/local
#   ./install.sh --no-helper        # skip runa-net-helper (no sudo needed)
#   ./install.sh --prefix DIR       # custom prefix (sudo used outside ~)
#   ./install.sh --uninstall        # remove installed files
#   ./install.sh -h | --help

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"

PREFIX="${PREFIX:-$HOME/.local}"
UNINSTALL=0
INSTALL_HELPER=1
SYSTEM_HELPER="${RUNA_HELPER_PATH:-/usr/local/libexec/runa/runa-net-helper}"

usage() {
    sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'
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

prefix_needs_root() {
    [[ "$PREFIX" != "$HOME" && "$PREFIX" != "$HOME"/* ]]
}

prefix_install() {
    local mode="$1" src="$2" dest="$3"
    if prefix_needs_root; then
        run_privileged install -Dm"$mode" "$src" "$dest"
    else
        install -Dm"$mode" "$src" "$dest"
    fi
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --uninstall)
            UNINSTALL=1
            shift
            ;;
        --no-helper)
            INSTALL_HELPER=0
            shift
            ;;
        --prefix)
            PREFIX="${2:?--prefix requires a directory}"
            shift 2
            ;;
        -h | --help)
            usage
            exit 0
            ;;
        *)
            echo "error: unknown argument '$1'" >&2
            echo >&2
            usage >&2
            exit 1
            ;;
    esac
done

if [[ "$PREFIX" == "$HOME/.local" && -n "${XDG_DATA_HOME:-}" ]]; then
    DATA_DIR="$XDG_DATA_HOME"
else
    DATA_DIR="$PREFIX/share"
fi

BIN_DIR="$PREFIX/bin"
APPS_DIR="$DATA_DIR/applications"
ICON_DIR="$DATA_DIR/icons/hicolor/scalable/apps"
DESKTOP_FILE="$APPS_DIR/runa.desktop"
ICON_FILE="$ICON_DIR/runa.svg"

CLI_BIN="$BIN_DIR/runa"
GUI_BIN="$BIN_DIR/runa-gui"

if [[ "$UNINSTALL" -eq 1 ]]; then
    if prefix_needs_root; then
        run_privileged rm -f "$CLI_BIN" "$GUI_BIN" "$DESKTOP_FILE" "$ICON_FILE"
    else
        rm -f "$CLI_BIN" "$GUI_BIN" "$DESKTOP_FILE" "$ICON_FILE"
    fi
    if [[ "$INSTALL_HELPER" -eq 1 && ( -e "$SYSTEM_HELPER" || -d "$(dirname "$SYSTEM_HELPER")" ) ]]; then
        run_privileged rm -f "$SYSTEM_HELPER"
        run_privileged rmdir "$(dirname "$SYSTEM_HELPER")" 2>/dev/null || true
    fi
    command -v update-desktop-database >/dev/null 2>&1 \
        && update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
    echo "==> removed Runa from $PREFIX"
    exit 0
fi

SRC_CLI="$ROOT/dist/runa"
SRC_GUI="$ROOT/dist/runa-gui"
SRC_HELPER="$ROOT/dist/runa-net-helper"

if [[ ! -x "$SRC_CLI" || ! -x "$SRC_GUI" ]]; then
    echo "error: built binaries not found in $ROOT/dist" >&2
    echo "       build them first: ./build.sh --gui" >&2
    exit 1
fi
if [[ "$INSTALL_HELPER" -eq 1 && ! -x "$SRC_HELPER" ]]; then
    echo "error: built helper not found: $SRC_HELPER" >&2
    echo "       build it first: ./build.sh" >&2
    exit 1
fi

if [[ -f "$ROOT/scripts/gui-deps.sh" ]]; then
    bash "$ROOT/scripts/gui-deps.sh" "$SRC_GUI" || true
fi

echo "==> installing binaries to $BIN_DIR"
prefix_install 0755 "$SRC_CLI" "$CLI_BIN"
prefix_install 0755 "$SRC_GUI" "$GUI_BIN"

if [[ "$INSTALL_HELPER" -eq 1 ]]; then
    echo "==> installing helper to $SYSTEM_HELPER (mode 755, no setuid)"
    run_privileged install -Dm0755 "$SRC_HELPER" "$SYSTEM_HELPER"
else
    echo "==> skipping runa-net-helper (--no-helper)"
fi

if [[ -f "$ROOT/assets/runa.svg" ]]; then
    prefix_install 0644 "$ROOT/assets/runa.svg" "$ICON_FILE"
fi

echo "==> installing desktop entry to $DESKTOP_FILE"
if prefix_needs_root; then
    run_privileged mkdir -p "$APPS_DIR"
else
    mkdir -p "$APPS_DIR"
fi
ESCAPED_GUI="${GUI_BIN//\\/\\\\}"
ESCAPED_GUI="${ESCAPED_GUI//\"/\\\"}"
DESKTOP_CONTENT="[Desktop Entry]
Type=Application
Name=Runa
Comment=Offline Minecraft launcher
Exec=\"$ESCAPED_GUI\"
Icon=runa
Terminal=false
Categories=Game;"
if prefix_needs_root; then
    printf '%s\n' "$DESKTOP_CONTENT" | run_privileged tee "$DESKTOP_FILE" >/dev/null
else
    printf '%s\n' "$DESKTOP_CONTENT" > "$DESKTOP_FILE"
fi

command -v update-desktop-database >/dev/null 2>&1 \
    && update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true

echo "==> done:"
echo "    CLI:    $CLI_BIN"
echo "    GUI:    $GUI_BIN"
if [[ "$INSTALL_HELPER" -eq 1 ]]; then
    echo "    helper: $SYSTEM_HELPER"
fi
echo "    launch: $DESKTOP_FILE"

if [[ ":$PATH:" != *":$BIN_DIR:"* ]]; then
    echo
    echo "note: $BIN_DIR is not in PATH; add it to your shell profile:"
    echo "      export PATH=\"$BIN_DIR:\$PATH\""
fi
