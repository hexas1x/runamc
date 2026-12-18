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
#   ./build.sh --bundle        # package release assets (implies --gui)
#   ./build.sh -h | --help

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"

PROFILE="release"
CLEAN=0
TARGET=""
GUI=0
BUNDLE=0

usage() {
    sed -n '2,13p' "$0" | sed 's/^# \{0,1\}//'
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
        --bundle | -b)
            BUNDLE=1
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

if [[ "$BUNDLE" -eq 1 ]]; then
    if [[ "$PROFILE" != "release" ]]; then
        echo "error: --bundle requires a release build" >&2
        exit 1
    fi
    if [[ -n "$TARGET" ]]; then
        echo "error: --bundle currently supports native builds only (GUI is not cross-compiled)" >&2
        exit 1
    fi
    GUI=1
fi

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

if [[ "$BUNDLE" -eq 1 ]]; then
    VERSION="$(awk -F'"' '/^version = "/ { print $2; exit }' "$ROOT/Cargo.toml")"
    if [[ -z "$VERSION" ]]; then
        echo "error: could not read workspace version from Cargo.toml" >&2
        exit 1
    fi
    TARGET_TRIPLE="${TARGET:-$(rustc -vV | sed -n 's/^host: //p')}"
    REL_DIR="$ROOT/dist/release-v$VERSION"
    rm -rf "$REL_DIR"
    mkdir -p "$REL_DIR"

    cp "$ROOT/dist/runa$EXT" "$REL_DIR/runa-$TARGET_TRIPLE$EXT"
    chmod +x "$REL_DIR/runa-$TARGET_TRIPLE$EXT"
    if [[ -f "$ROOT/dist/runa-net-helper$EXT" ]]; then
        cp "$ROOT/dist/runa-net-helper$EXT" "$REL_DIR/runa-net-helper-$TARGET_TRIPLE$EXT"
        chmod +x "$REL_DIR/runa-net-helper-$TARGET_TRIPLE$EXT"
    fi
    cp "$ROOT/dist/runa-gui" "$REL_DIR/runa-gui-$TARGET_TRIPLE"
    chmod +x "$REL_DIR/runa-gui-$TARGET_TRIPLE"
    if [[ -f "$ROOT/assets/runa.svg" ]]; then
        cp "$ROOT/assets/runa.svg" "$REL_DIR/runa.svg"
    fi
    cp "$ROOT/scripts/gui-deps.sh" "$REL_DIR/gui-deps.sh"
    chmod +x "$REL_DIR/gui-deps.sh"

    (
        cd "$REL_DIR"
        FILES=("runa-$TARGET_TRIPLE$EXT")
        if [[ -f "runa-gui-$TARGET_TRIPLE" ]]; then
            FILES+=("runa-gui-$TARGET_TRIPLE")
        fi
        if [[ -f "runa-net-helper-$TARGET_TRIPLE$EXT" ]]; then
            FILES+=("runa-net-helper-$TARGET_TRIPLE$EXT")
        fi
        if [[ -f "runa.svg" ]]; then
            FILES+=("runa.svg")
        fi
        FILES+=("gui-deps.sh")
        if command -v sha256sum >/dev/null 2>&1; then
            sha256sum "${FILES[@]}" > SHA256SUMS
        elif command -v shasum >/dev/null 2>&1; then
            shasum -a 256 "${FILES[@]}" > SHA256SUMS
        else
            echo "warning: sha256sum/shasum not found; SHA256SUMS not generated" >&2
        fi
    )

    echo "==> release assets: dist/release-v$VERSION"
    ls -1 "$REL_DIR"
    echo "==> upload these files to the v$VERSION GitHub release"
fi
