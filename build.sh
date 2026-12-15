#!/usr/bin/env bash
# Runa — build script.
# Builds the launcher and copies the binary into ./dist.
#
# Usage:
#   ./build.sh                 # release build
#   ./build.sh --debug         # debug build
#   ./build.sh --clean         # cargo clean before building
#   ./build.sh --target <T>    # cross-compile to target triple
#   ./build.sh --gui           # also build the optional Qt/QML wrapper
#   ./build.sh -h | --help

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"

PROFILE="release"
CLEAN=0
TARGET=""
GUI=0

usage() {
    sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --debug | -d)
            PROFILE="debug"
            shift
            ;;
        --clean | -c)
            CLEAN=1
            shift
            ;;
        --gui | -g)
            GUI=1
            shift
            ;;
        --target | -t)
            TARGET="${2:?--target requires a target triple}"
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

CARGO_ARGS=(build)
if [[ "$PROFILE" == "release" ]]; then
    CARGO_ARGS+=(--release)
fi
if [[ -n "$TARGET" ]]; then
    CARGO_ARGS+=(--target "$TARGET")
fi

if [[ "$CLEAN" -eq 1 ]]; then
    echo "==> cargo clean"
    cargo clean
fi

echo "==> cargo ${CARGO_ARGS[*]}"
cargo "${CARGO_ARGS[@]}"

# Resolve the produced binary path.
BIN="runa"
EXT=""
if [[ "$TARGET" == *windows* ]] || [[ "$(uname -s)" == MINGW* || "$(uname -s)" == MSYS* || "$(uname -s)" == CYGWIN* ]]; then
    EXT=".exe"
fi
if [[ -n "$TARGET" ]]; then
    BIN_DIR="target/$TARGET/$PROFILE"
else
    BIN_DIR="target/$PROFILE"
fi

SRC="$BIN_DIR/$BIN$EXT"
if [[ ! -f "$SRC" ]]; then
    echo "error: expected binary not found: $SRC" >&2
    exit 1
fi

mkdir -p dist
cp "$SRC" "dist/$BIN$EXT"
chmod +x "dist/$BIN$EXT" 2>/dev/null || true

echo "==> done: dist/$BIN$EXT"

HELPER_SRC="$BIN_DIR/runa-net-helper$EXT"
if [[ -f "$HELPER_SRC" ]]; then
    cp "$HELPER_SRC" "dist/runa-net-helper$EXT"
    chmod +x "dist/runa-net-helper$EXT" 2>/dev/null || true
    echo "==> done: dist/runa-net-helper$EXT"
fi

if [[ "$GUI" -eq 1 ]]; then
    echo "==> building optional GUI (Qt/QML)"
    (cd gui && cargo build --release)
    cp "$ROOT/gui/target/release/runa-gui" "dist/runa-gui"
    chmod +x "dist/runa-gui" 2>/dev/null || true
    echo "==> done: dist/runa-gui"
fi
