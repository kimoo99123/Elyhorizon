#!/usr/bin/env bash
# Build the Windows launcher and game client on a Windows host, then package the King Client installer.
# Usage: packaging/windows/build-installer.sh [out-dir]   (default: out)
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT="${1:-$ROOT/out}"
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
TARGET="${HORIZON_WINDOWS_TARGET:-x86_64-pc-windows-msvc}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
STAGE="$OUT/stage"
rm -rf "$STAGE"
mkdir -p "$STAGE"

echo "==> building launcher ($TARGET, fast)"
cargo build --profile fast --manifest-path "$ROOT/launcher/Cargo.toml" --target "$TARGET"
cp "$CARGO_TARGET_DIR/$TARGET/fast/horizon-launcher.exe" "$STAGE/"

echo "==> building game client ($TARGET, fast)"
cargo build --profile fast -p horizon-game --target "$TARGET"
cp "$CARGO_TARGET_DIR/$TARGET/fast/horizon-client.exe" "$STAGE/"

echo "==> packaging"
( cd "$OUT" && makensis -V2 -DSRC="$STAGE" -DOUTFILE="$OUT/King-Client-0.6.32-test.4-Setup.exe" "$ROOT/packaging/windows/installer.nsi" )
ls -l "$OUT/King-Client-0.6.32-test.4-Setup.exe"