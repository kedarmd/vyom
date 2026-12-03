#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
ffmpeg -hide_banner -y \
  -f lavfi -i 'testsrc2=size=640x360:rate=30:duration=10' \
  -f lavfi -i 'sine=frequency=440:sample_rate=48000:duration=10' \
  -c:v libx264 -preset veryfast -pix_fmt yuv420p -b:v 900k \
  -c:a aac -b:a 96k -shortest -movflags +faststart \
  "$here/media-fixture.mp4"
ffprobe -v error -show_entries stream=codec_type,codec_name,width,height,avg_frame_rate -of compact=p=0:nk=0 "$here/media-fixture.mp4"
