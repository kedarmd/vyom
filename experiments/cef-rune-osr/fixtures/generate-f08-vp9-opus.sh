#!/usr/bin/env bash
set -euo pipefail
output="${1:-${XDG_CACHE_HOME:-$HOME/.cache}/vyom-dev/f08/f08-vp9-opus-1080p-300s.webm}"
mkdir -p "$(dirname "$output")"
ffmpeg -hide_banner -y \
  -f lavfi -i 'testsrc2=size=1920x1080:rate=30:duration=300' \
  -f lavfi -i 'sine=frequency=440:sample_rate=48000:duration=300' \
  -c:v libvpx-vp9 -deadline realtime -cpu-used 6 -b:v 2500k -g 60 \
  -c:a libopus -b:a 128k -shortest \
  "$output"
ffprobe -v error -show_entries format=duration,size:stream=codec_type,codec_name,width,height,avg_frame_rate,sample_rate -of json "$output"
printf 'Fixture: %s\n' "$output"
