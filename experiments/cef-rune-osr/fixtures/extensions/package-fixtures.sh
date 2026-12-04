#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="${1:-${XDG_CACHE_HOME:-$HOME/.cache}/vyom-dev/extensions}"
mkdir -p "$out"
for version in v2 v3; do
  (cd "$here/minimal-$version" && zip -q -r "$out/vyom-minimal-$version.zip" .)
done
printf 'packaged fixtures in %s\n' "$out"
