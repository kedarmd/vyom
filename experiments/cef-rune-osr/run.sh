#!/usr/bin/env bash
set -euo pipefail
repo_root="$(cd "$(dirname "$0")/../.." && pwd)"
cache_root="${XDG_CACHE_HOME:-$HOME/.cache}/vyom-dev"
mode="${VYOM_CEF_MODE:-accelerated}"
export CEF_PATH="$cache_root/cef/cef_binary_158.0.6"
export CARGO_TARGET_DIR="$cache_root/target/vyom-rune-osr"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
export CARGO_PROFILE_DEV_DEBUG=0
export VYOM_CEF_PROFILE="${VYOM_CEF_PROFILE:-$cache_root/profiles/cef-$mode}"
export LD_LIBRARY_PATH="$CEF_PATH${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
cd "$repo_root"
case "$mode" in
  cpu) cargo_args=(--no-default-features); target_args=(--bin vyom-cef-rune-osr) ;;
  rune) cargo_args=(); target_args=(--bin rune_cef) ;;
  accelerated) cargo_args=(); target_args=(--bin vyom-cef-rune-osr) ;;
  *) echo "VYOM_CEF_MODE must be cpu, accelerated, or rune" >&2; exit 2 ;;
esac
nice -n 10 ionice -c2 -n7 cargo run --locked --manifest-path experiments/cef-rune-osr/Cargo.toml "${cargo_args[@]}" "${target_args[@]}" -- "$@"
