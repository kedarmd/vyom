#!/usr/bin/env bash
set -euo pipefail
repo_root="$(cd "$(dirname "$0")/../.." && pwd)"
cache_root="${XDG_CACHE_HOME:-$HOME/.cache}/vyom-dev"
export CEF_PATH="$cache_root/cef/cef_binary_158.0.6"
export CARGO_TARGET_DIR="$cache_root/target/vyom-osr"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
export VYOM_CEF_PROFILE="${VYOM_CEF_PROFILE:-$cache_root/profiles/cef-osr}"
export LD_LIBRARY_PATH="$CEF_PATH${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
cd "$repo_root"
if [[ "${VYOM_CEF_MODE:-accelerated}" == "cpu" ]]; then
  cargo_args=(--no-default-features)
else
  cargo_args=()
fi
nice -n 10 ionice -c2 -n7 cargo run --manifest-path experiments/cef-rune-osr/Cargo.toml "${cargo_args[@]}" -- "$@"
