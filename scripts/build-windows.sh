#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cache="${GVMP_LAUNCHER_BUILD_CACHE:-$HOME/.cache/gvmp-launcher-build}"
image="${GVMP_LAUNCHER_BUILD_IMAGE:-messense/cargo-xwin}"
target="x86_64-pc-windows-msvc"

mkdir -p "$cache/cargo" "$cache/rustup" "$cache/xwin" "$cache/home"

cd "$root"
node scripts/check-version.mjs
npm run build

docker run --rm \
  --user "$(id -u):$(id -g)" \
  -v "$root":/io \
  -v "$cache":/cache \
  -w /io \
  -e HOME=/cache/home \
  -e CARGO_HOME=/cache/cargo \
  -e RUSTUP_HOME=/cache/rustup \
  -e RUSTUP_TOOLCHAIN=stable \
  -e XWIN_CACHE_DIR=/cache/xwin \
  -e CARGO_TARGET_DIR=/io/target/docker \
  "$image" \
  bash -c "rustup toolchain install stable --profile minimal --target $target --no-self-update \
    && cargo xwin build --locked --release --target $target -p gvmp-launcher --features custom-protocol"

cp "$root/target/docker/$target/release/gvmp-launcher.exe" "$root/target/GVMP-Launcher.exe"
echo "$root/target/GVMP-Launcher.exe"
