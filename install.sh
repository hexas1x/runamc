#!/usr/bin/env bash
# Runa — install the ready-built binaries into the user's system.
# Installs `runa` + `runa-gui` into ~/.local/bin and a desktop entry into
# ~/.local/share/applications (respects XDG_DATA_HOME).
#
# Usage:
#   ./install.sh                    # install from ./dist into ~/.local
#   ./install.sh --uninstall        # remove installed user files
#   sudo ./install.sh --system      # install runa-net-helper (root:root 755)
#   sudo ./install.sh --system --uninstall  # remove the helper
#   PREFIX=/usr/local ./install.sh  # custom prefix (may need permissions)
#   ./install.sh -h | --help

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"

PREFIX="${PREFIX:-$HOME/.local}"
UNINSTALL=0
SYSTEM=0
SYSTEM_HELPER="/usr/local/libexec/runa/runa-net-helper"

usage() {
    sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --uninstall)
            UNINSTALL=1
            shift
            ;;
        --system)
            SYSTEM=1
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

if [[ "$SYSTEM" -eq 1 ]]; then
    if [[ $EUID -eq 0 ]]; then
        SUDO=()
    elif command -v sudo >/dev/null 2>&1; then
        SUDO=(sudo)
    else
        echo "error: --system requires root or sudo (polkit helper is installed by the admin)" >&2
        exit 1
    fi

    if [[ "$UNINSTALL" -eq 1 ]]; then
        "${SUDO[@]}" rm -f "$SYSTEM_HELPER"
        "${SUDO[@]}" rmdir "$(dirname "$SYSTEM_HELPER")" 2>/dev/null || true
        echo "==> removed Runa helper: $SYSTEM_HELPER"
        exit 0
    fi

    SRC_HELPER="$ROOT/dist/runa-net-helper"
    if [[ ! -x "$SRC_HELPER" ]]; then
        echo "error: built helper not found: $SRC_HELPER" >&2
        echo "       build it first: ./build.sh" >&2
        exit 1
    fi
    echo "==> installing runa-net-helper to $SYSTEM_HELPER (root:root, mode 755, no setuid)"
    "${SUDO[@]}" install -Dm755 "$SRC_HELPER" "$SYSTEM_HELPER"
    "${SUDO[@]}" chown root:root "$SYSTEM_HELPER"
    "${SUDO[@]}" chmod 0755 "$SYSTEM_HELPER"
    echo "==> done: helper installed; GUI/CLI invoke it through pkexec"
    exit 0
fi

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

GUI_BIN="$BIN_DIR/runa-gui"
CLI_BIN="$BIN_DIR/runa"

if [[ "$UNINSTALL" -eq 1 ]]; then
    rm -f "$CLI_BIN" "$GUI_BIN" "$DESKTOP_FILE" "$ICON_FILE"
    command -v update-desktop-database >/dev/null 2>&1 \
        && update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
    echo "==> removed Runa from $PREFIX"
    exit 0
fi

SRC_CLI="$ROOT/dist/runa"
SRC_GUI="$ROOT/dist/runa-gui"

if [[ ! -x "$SRC_CLI" || ! -x "$SRC_GUI" ]]; then
    echo "error: built binaries not found in $ROOT/dist" >&2
    echo "       build them first: ./build.sh --gui" >&2
    exit 1
fi

echo "==> installing binaries to $BIN_DIR"
install -Dm755 "$SRC_CLI" "$CLI_BIN"
install -Dm755 "$SRC_GUI" "$GUI_BIN"

if [[ -f "$ROOT/assets/runa.svg" ]]; then
    install -Dm644 "$ROOT/assets/runa.svg" "$ICON_FILE"
fi

echo "==> installing desktop entry to $DESKTOP_FILE"
mkdir -p "$APPS_DIR"
ESCAPED_GUI="${GUI_BIN//\\/\\\\}"
ESCAPED_GUI="${ESCAPED_GUI//\"/\\\"}"
cat > "$DESKTOP_FILE" <<EOF
[Desktop Entry]
Type=Application
Name=Runa
Comment=Offline Minecraft launcher
Exec="$ESCAPED_GUI"
Icon=runa
Terminal=false
Categories=Game;
EOF

command -v update-desktop-database >/dev/null 2>&1 \
    && update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true

echo "==> done:"
echo "    CLI:    $CLI_BIN"
echo "    GUI:    $GUI_BIN"
echo "    launch: $DESKTOP_FILE"

if [[ ":$PATH:" != *":$BIN_DIR:"* ]]; then
    echo
    echo "note: $BIN_DIR is not in PATH; add it to your shell profile:"
    echo "      export PATH=\"$BIN_DIR:\$PATH\""
fi
