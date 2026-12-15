#!/usr/bin/env bash
# Runa — test & quality checks.
# Runs formatting, clippy and the test suite.
#
# Usage:
#   ./test.sh              # fmt check + clippy + tests
#   ./test.sh --fix        # apply formatting and clippy fixes first
#   ./test.sh -h | --help

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"

FIX=0

usage() {
    sed -n '2,8p' "$0" | sed 's/^# \{0,1\}//'
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --fix)
            FIX=1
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

if [[ "$FIX" -eq 1 ]]; then
    echo "==> cargo fmt"
    cargo fmt --all
    echo "==> cargo clippy --fix"
    cargo clippy --workspace --all-targets --fix --allow-dirty
else
    echo "==> cargo fmt --check"
    cargo fmt --all -- --check
fi

echo "==> cargo clippy"
cargo clippy --workspace --all-targets -- -D warnings

echo "==> cargo test"
cargo test --workspace

echo "==> all checks passed"
