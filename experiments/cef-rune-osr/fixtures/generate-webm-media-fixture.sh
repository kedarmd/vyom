#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
output="${1:-$here/media-fixture-vp9-opus.webm}"
mkdir -p "$(dirname "$output")"
ffmpeg -hide_banner -y \
  -f lavfi -i 'testsrc2=size=640x360:rate=30:duration=10' \
  -f lavfi -i 'sine=frequency=440:sample_rate=48000:duration=10' \
  -c:v libvpx-vp9 -deadline realtime -cpu-used 6 -b:v 900k \
  -c:a libopus -b:a 96k -shortest \
  "$output"
ffprobe -v error -show_entries stream=codec_type,codec_name,width,height,avg_frame_rate -of compact=p=0:nk=0 "$output"
printf 'Fixture: %s\n' "$output"
