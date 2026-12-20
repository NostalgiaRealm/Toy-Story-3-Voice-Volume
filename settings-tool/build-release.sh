#!/bin/sh
# Builds TS3Settings for Linux (x86_64-unknown-linux-gnu) and Windows
# (x86_64-pc-windows-gnu, needs mingw-w64), with build-machine paths
# removed from the binaries. Flags are passed via CARGO_ENCODED_RUSTFLAGS
# (0x1F-separated) so paths containing spaces work.
set -e
cd "$(dirname "$0")"
CARGO_HOME=${CARGO_HOME:-$HOME/.cargo}
RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}
US=$(printf '\037')
REMAP="--remap-path-prefix=$CARGO_HOME=/cargo$US--remap-path-prefix=$RUSTUP_HOME=/rustup$US--remap-path-prefix=$PWD=/ts3settings"
CARGO_ENCODED_RUSTFLAGS="$REMAP" cargo build --release
CARGO_ENCODED_RUSTFLAGS="$REMAP$US-Ctarget-feature=+crt-static" cargo build --release --target x86_64-pc-windows-gnu
echo "built target/release/TS3Settings and target/x86_64-pc-windows-gnu/release/TS3Settings.exe"
