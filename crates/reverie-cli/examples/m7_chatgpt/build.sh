#!/bin/sh
# Optional Linux build, entirely separate from Reverie's locked workspace.
# No authentication, catalog lookup, model traffic or installation.
set -eu
umask 077
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
cd "$here/../../../.."
mkdir -p target
work=$(mktemp -d "$PWD/target/m7-codex.XXXXXXXX")
cd "$work"
printf 'Building the optional Codex adapter in %s\n' "$work"
curl -q -fsSL --proto '=https' --max-time 240 \
    'https://codeload.github.com/openai/codex/tar.gz/refs/tags/rust-v0.178.0' \
    --output codex.tar.gz
echo '44a68c4466567396139c47c29b8e7f254f19eaf442e989246f3d06396720410a  codex.tar.gz' | sha256sum --check
tar --no-same-owner -xzf codex.tar.gz
mkdir -p companion/src
cd companion
cp "$here/adapter.rs" src/main.rs
cp "$here/Cargo.toml.in" Cargo.toml
cp ../codex-rust-v0.178.0/codex-rs/Cargo.lock Cargo.lock
# Prune the vendor lock to the adapter graph. Reject drift before compilation.
cargo +stable tree --quiet --depth 0
echo '0447e221440e3fcc3ab08bff16bac874fc22f7e47637a5521e4ada6ef8887fef  Cargo.lock' | sha256sum --check
export CARGO_TARGET_DIR="$PWD/target"
cargo +stable test --release --locked
cargo +stable build --release --locked
sha256sum "$CARGO_TARGET_DIR/release/m7-codex-adapter"
