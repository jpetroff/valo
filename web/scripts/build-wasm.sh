#!/usr/bin/env bash
# Builds the browser version of valo (tooling/web) and writes the wasm-bindgen
# glue to src/lib/valo/pkg, where the site imports it. Run by `npm run wasm`
# (and before `npm run dev` / `npm run build`).
#
# Needs rustup (the repository's rust-toolchain.toml names the toolchain and the
# wasm32 targets) and wasm-bindgen-cli at the version in Cargo.lock.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
root=$(cd "$here/.." && pwd)
out="$here/src/lib/valo/pkg"
target=wasm32-unknown-unknown

die() {
  printf 'error: %s\n' "$@" >&2
  exit 1
}

cd "$root"

# rustup's toolchain, ahead of any other Rust on PATH (one without the wasm32
# standard library fails with "can't find crate for `core`"). Homebrew's rustup
# is keg-only, so look in its prefix too.
rustup=$(command -v rustup || true)
[ -n "$rustup" ] || [ ! -x /home/linuxbrew/.linuxbrew/opt/rustup/bin/rustup ] ||
  rustup=/home/linuxbrew/.linuxbrew/opt/rustup/bin/rustup
[ -n "$rustup" ] || die "rustup not found: brew install rustup (https://rustup.rs)"
if ! cargo=$("$rustup" which cargo 2>/dev/null) ||
  ! "$rustup" target list --installed 2>/dev/null | grep -qx "$target"; then
  echo "wasm: installing the toolchain of rust-toolchain.toml"
  "$rustup" toolchain install
  cargo=$("$rustup" which cargo)
fi
export PATH="$(dirname "$cargo"):$PATH"

# The CLI must be the version of the wasm-bindgen crate in Cargo.lock.
want=$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/version = |"/, ""); print }' Cargo.lock)
install_hint="cargo install wasm-bindgen-cli --version $want --locked"
command -v wasm-bindgen >/dev/null 2>&1 || die "no wasm-bindgen on PATH: $install_hint"
have=$(wasm-bindgen --version | awk '{ print $2 }')
[ "$have" = "$want" ] || die "wasm-bindgen is $have, Cargo.lock wants $want: $install_hint"

cargo build --profile web -p valo-web --target "$target"
wasm-bindgen --target web --remove-name-section --remove-producers-section \
  --out-dir "$out" "target/$target/web/valo_web.wasm"
ls -la "$out"/*.wasm
