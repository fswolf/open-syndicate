#!/usr/bin/env bash
# Build the game for macOS from Linux, as one universal binary (Intel and Apple Silicon), ad-hoc
# signed so Apple Silicon will run it: dist/macos/ with "Open Syndicate.app"
# (with its icon) and a .tar.gz.
# Needs:
#   rustup target add x86_64-apple-darwin aarch64-apple-darwin
#   zig on PATH, and cargo install cargo-zigbuild
#   SDKROOT=/path/to/MacOSX.sdk   (Apple's SDK, from Xcode; winit and cpal link its AppKit and CoreAudio)
#   cargo install apple-codesign  (rcodesign: the ad-hoc signature)
# Unnotarized: Mac users right-click → Open the first time.
set -euo pipefail
cd "$(dirname "$0")"

BIN=open-syndicate
VER=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
T=universal2-apple-darwin
NAME="open-syndicate-$VER-macos"
OUT="dist/macos/$NAME"

die() { echo "!! $*" >&2; exit 1; }
have() { command -v "$1" >/dev/null 2>&1; }

# (Fedora's packaged Rust has no Apple targets: these need rustup's toolchain.)
for a in x86_64-apple-darwin aarch64-apple-darwin; do
    [[ -d "$(rustc --print sysroot)/lib/rustlib/$a/lib" ]] || die "needs rustup's Rust with: rustup target add x86_64-apple-darwin aarch64-apple-darwin"
done
have zig || die "needs zig on PATH (sudo dnf install zig)"
have cargo-zigbuild || die "needs cargo-zigbuild (cargo install cargo-zigbuild)"
[[ -n ${SDKROOT:-} && -d ${SDKROOT:-} ]] || die "set SDKROOT to a MacOSX.sdk"
have rcodesign || die "needs rcodesign to sign (cargo install apple-codesign)"

cargo zigbuild --release --target $T -p syn-game

rm -rf dist/macos && mkdir -p "$OUT"
# The game as an app (with its icon); put syndicate/ next to it.
APP="$OUT/Open Syndicate.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "target/$T/release/$BIN" "$APP/Contents/MacOS/"
cp icon/open-syndicate.icns "$APP/Contents/Resources/"
sed "s/@VERSION@/$VER/" packaging/macos/Info.plist > "$APP/Contents/Info.plist"
rcodesign sign "$APP" >/dev/null
for f in README.md LICENSE crates/syn-shell/assets/Inter-LICENSE.txt; do [[ -f $f ]] && cp "$f" "$OUT/"; done
tar -C dist/macos -czf "dist/macos/$NAME.tar.gz" "$NAME"
echo "== ok → $OUT (and $NAME.tar.gz)"
