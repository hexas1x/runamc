#!/usr/bin/env bash
# Runa — install the CLI binary (and optionally the ZeroTier helper) from a GitHub release.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/hexas1x/runamc/main/scripts/install.sh | sh
#   curl -fsSL ... | sh -s -- --version v0.1.2
#   ./scripts/install.sh --prefix /usr/local
#   ./scripts/install.sh --uninstall
#   sudo ./scripts/install.sh --system   # install runa-net-helper (root:root 755)
#   sudo ./scripts/install.sh --system --uninstall
#
# Environment:
#   RUNA_VERSION=v0.1.2   release tag, default: latest
#   PREFIX=$HOME/.local   install prefix (binary goes to $PREFIX/bin)

set -euo pipefail

REPO="hexas1x/runamc"
VERSION="${RUNA_VERSION:-latest}"
PREFIX="${PREFIX:-$HOME/.local}"
UNINSTALL=0
SYSTEM=0
SYSTEM_HELPER="/usr/local/libexec/runa/runa-net-helper"

usage() {
    sed -n '2,16p' "$0" | sed 's/^# \{0,1\}//'
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --version)
            VERSION="${2:?--version requires a tag, e.g. v0.1.2}"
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
        --system)
            SYSTEM=1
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

if [[ "$SYSTEM" -eq 1 ]]; then
    if [[ $EUID -eq 0 ]]; then
        SUDO=()
    elif command -v sudo >/dev/null 2>&1; then
        SUDO=(sudo)
    else
        echo "error: --system requires root or sudo" >&2
        exit 1
    fi

    if [[ "$UNINSTALL" -eq 1 ]]; then
        "${SUDO[@]}" rm -f "$SYSTEM_HELPER"
        "${SUDO[@]}" rmdir "$(dirname "$SYSTEM_HELPER")" 2>/dev/null || true
        echo "==> removed $SYSTEM_HELPER"
        exit 0
    fi
fi

if [[ "$UNINSTALL" -eq 1 ]]; then
    rm -f "$CLI_BIN"
    echo "==> removed $CLI_BIN"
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

if [[ "$SYSTEM" -eq 1 ]]; then
    ASSET="runa-net-helper-$TARGET"
else
    ASSET="runa-$TARGET"
fi
URL="$BASE/$ASSET"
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

echo "==> downloading $URL"
if ! download "$URL" "$TMP/$ASSET" 2>/dev/null; then
    if [[ "$SYSTEM" -eq 1 && "$ASSET" != "runa-net-helper" ]]; then
        echo "==> $ASSET not found, trying runa-net-helper"
        ASSET="runa-net-helper"
        URL="$BASE/$ASSET"
        echo "==> downloading $URL"
        download "$URL" "$TMP/$ASSET"
    else
        echo "error: failed to download $URL" >&2
        if [[ "$SYSTEM" -eq 1 ]]; then
            echo "       the release may not include a helper asset yet; build from source:" >&2
            echo "       ./build.sh && sudo ./install.sh --system" >&2
        fi
        exit 1
    fi
fi

if [[ -f "$TMP/SHA256SUMS" ]] || download "$BASE/SHA256SUMS" "$TMP/SHA256SUMS" 2>/dev/null; then
    expected="$(awk -v name="$ASSET" '$2 == name { print $1 }' "$TMP/SHA256SUMS" | head -n1)"
    if [[ -n "$expected" ]]; then
        if command -v sha256sum >/dev/null 2>&1; then
            actual="$(sha256sum "$TMP/$ASSET" | awk '{ print $1 }')"
        elif command -v shasum >/dev/null 2>&1; then
            actual="$(shasum -a 256 "$TMP/$ASSET" | awk '{ print $1 }')"
        else
            actual="$expected"
        fi
        if [[ "$actual" != "$expected" ]]; then
            echo "error: checksum mismatch for $ASSET" >&2
            echo "  expected: $expected" >&2
            echo "  actual:   $actual" >&2
            exit 1
        fi
        echo "==> checksum ok"
    fi
fi

if [[ "$SYSTEM" -eq 1 ]]; then
    echo "==> installing runa-net-helper to $SYSTEM_HELPER (root:root, mode 755, no setuid)"
    "${SUDO[@]}" install -Dm755 "$TMP/$ASSET" "$SYSTEM_HELPER"
    "${SUDO[@]}" chown root:root "$SYSTEM_HELPER"
    "${SUDO[@]}" chmod 0755 "$SYSTEM_HELPER"
    echo "==> done: $SYSTEM_HELPER"
    exit 0
fi

echo "==> installing to $CLI_BIN"
install -Dm755 "$TMP/$ASSET" "$CLI_BIN"

echo "==> done: $CLI_BIN"
if [[ ":$PATH:" != *":$BIN_DIR:"* ]]; then
    echo "note: $BIN_DIR is not in PATH; add it to your shell profile:"
    echo "      export PATH=\"$BIN_DIR:\$PATH\""
fi
