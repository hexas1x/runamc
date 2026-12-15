#!/usr/bin/env bash
# Runa — install the CLI and ZeroTier helper from a GitHub release.
# Installs `runa` into the prefix and `runa-net-helper` into /usr/local
# (using sudo automatically when needed).
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/hexas1x/runamc/main/scripts/install.sh | sh
#   curl -fsSL ... | sh -s -- --version v0.1.5
#   curl -fsSL ... | sh -s -- --no-helper   # skip runa-net-helper (no sudo)
#   ./scripts/install.sh --prefix /usr/local
#   ./scripts/install.sh --uninstall
#
# Environment:
#   RUNA_VERSION=v0.1.5   release tag, default: latest
#   PREFIX=$HOME/.local   install prefix for the CLI binary

set -euo pipefail

REPO="hexas1x/runamc"
VERSION="${RUNA_VERSION:-latest}"
PREFIX="${PREFIX:-$HOME/.local}"
UNINSTALL=0
INSTALL_HELPER=1
SYSTEM_HELPER="${RUNA_HELPER_PATH:-/usr/local/libexec/runa/runa-net-helper}"

usage() {
    sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//'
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

while [[ $# -gt 0 ]]; do
    case "$1" in
        --version)
            VERSION="${2:?--version requires a tag, e.g. v0.1.5}"
            shift 2
            ;;
        --prefix)
            PREFIX="${2:?--prefix requires a directory}"
            shift 2
            ;;
        --uninstall)
            UNINSTALL=1
            shift
            ;;
        --no-helper)
            INSTALL_HELPER=0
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

BIN_DIR="$PREFIX/bin"
CLI_BIN="$BIN_DIR/runa"

if [[ "$UNINSTALL" -eq 1 ]]; then
    if prefix_needs_root; then
        run_privileged rm -f "$CLI_BIN"
    else
        rm -f "$CLI_BIN"
    fi
    if [[ "$INSTALL_HELPER" -eq 1 && ( -e "$SYSTEM_HELPER" || -d "$(dirname "$SYSTEM_HELPER")" ) ]]; then
        run_privileged rm -f "$SYSTEM_HELPER"
        run_privileged rmdir "$(dirname "$SYSTEM_HELPER")" 2>/dev/null || true
    fi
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

if [[ "$VERSION" == "latest" ]]; then
    BASE="https://github.com/$REPO/releases/latest/download"
else
    TAG="$VERSION"
    [[ "$TAG" == v* ]] || TAG="v$TAG"
    BASE="https://github.com/$REPO/releases/download/$TAG"
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

download() {
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$1" -o "$2"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO "$2" "$1"
    else
        echo "error: curl or wget is required" >&2
        exit 1
    fi
}

ASSET_CLI="runa-$TARGET"
echo "==> downloading $BASE/$ASSET_CLI"
download "$BASE/$ASSET_CLI" "$TMP/cli" || {
    echo "error: failed to download $BASE/$ASSET_CLI" >&2
    exit 1
}

if [[ "$INSTALL_HELPER" -eq 1 ]]; then
    ASSET_HELPER="runa-net-helper-$TARGET"
    echo "==> downloading $BASE/$ASSET_HELPER"
    if ! download "$BASE/$ASSET_HELPER" "$TMP/helper" 2>/dev/null; then
        ASSET_HELPER="runa-net-helper"
        echo "==> $ASSET_HELPER ($TARGET) not found, trying $ASSET_HELPER"
        echo "==> downloading $BASE/$ASSET_HELPER"
        download "$BASE/$ASSET_HELPER" "$TMP/helper" || {
            echo "error: failed to download $BASE/$ASSET_HELPER" >&2
            exit 1
        }
    fi
fi

if [[ -f "$TMP/SHA256SUMS" ]] || download "$BASE/SHA256SUMS" "$TMP/SHA256SUMS" 2>/dev/null; then
    verify_asset() {
        local file="$1" name="$2" expected actual
        expected="$(awk -v name="$name" '$2 == name { print $1 }' "$TMP/SHA256SUMS" | head -n1)"
        if [[ -z "$expected" ]]; then
            return 0
        fi
        if command -v sha256sum >/dev/null 2>&1; then
            actual="$(sha256sum "$file" | awk '{ print $1 }')"
        elif command -v shasum >/dev/null 2>&1; then
            actual="$(shasum -a 256 "$file" | awk '{ print $1 }')"
        else
            actual="$expected"
        fi
        if [[ "$actual" != "$expected" ]]; then
            echo "error: checksum mismatch for $name" >&2
            echo "  expected: $expected" >&2
            echo "  actual:   $actual" >&2
            exit 1
        fi
        echo "==> checksum ok: $name"
    }
    verify_asset "$TMP/cli" "$ASSET_CLI"
    if [[ "$INSTALL_HELPER" -eq 1 ]]; then
        verify_asset "$TMP/helper" "$ASSET_HELPER"
    fi
fi

echo "==> installing CLI to $CLI_BIN"
if prefix_needs_root; then
    run_privileged install -Dm0755 "$TMP/cli" "$CLI_BIN"
else
    install -Dm0755 "$TMP/cli" "$CLI_BIN"
fi

if [[ "$INSTALL_HELPER" -eq 1 ]]; then
    echo "==> installing helper to $SYSTEM_HELPER (mode 755, no setuid)"
    run_privileged install -Dm0755 "$TMP/helper" "$SYSTEM_HELPER"
    echo "==> done: $CLI_BIN + $SYSTEM_HELPER"
else
    echo "==> skipping runa-net-helper (--no-helper)"
    echo "==> done: $CLI_BIN"
fi

if [[ ":$PATH:" != *":$BIN_DIR:"* ]]; then
    echo "note: $BIN_DIR is not in PATH; add it to your shell profile:"
    echo "      export PATH=\"$BIN_DIR:\$PATH\""
fi
