#!/usr/bin/env bash
set -euo pipefail

fixture_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(git -C "$fixture_dir" rev-parse --show-toplevel)"
react_source="${VYOM_REACT_SOURCE_ROOT:?Set VYOM_REACT_SOURCE_ROOT to the pinned React source checkout}"
output_dir="${VYOM_REACT_FIXTURE_OUTPUT:-$HOME/.cache/vyom-dev/fixtures/react-app}"
react_build="$react_source/build/oss-experimental"
react_commit_file="$react_source/build/COMMIT_SHA"

test -f "$react_commit_file" || {
  printf 'Missing verified React CI build at %s\n' "$react_build" >&2
  exit 1
}
test "$(cat "$react_commit_file")" = "65cb72f3257a847b44b8f318f9d81b275681f294" || {
  printf 'React CI artifact commit does not match the fixture pin\n' >&2
  exit 1
}

mkdir -p "$output_dir"
cp "$fixture_dir/index.html" "$output_dir/index.html"
VYOM_REACT_SOURCE_ROOT="$react_source" \
VYOM_REACT_FIXTURE_OUTPUT="$output_dir" \
VYOM_REACT_FIXTURE_ENTRY="$fixture_dir/app.js" \
node "$fixture_dir/webpack.config.js" --build

printf 'React fixture ready at %s\n' "$output_dir"
