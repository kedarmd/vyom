#!/usr/bin/env bash
set -euo pipefail
cache_root="${XDG_CACHE_HOME:-$HOME/.cache}/vyom-dev/f08"
mkdir -p "$cache_root"
duration="${1:-300}"
ffmpeg -hide_banner -y -threads 2 \
  -f lavfi -i "testsrc2=size=1920x1080:rate=30:duration=$duration" \
  -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=$duration" \
  -c:v libx264 -preset ultrafast -pix_fmt yuv420p -b:v 3500k \
  -maxrate 3500k -bufsize 7000k -threads:v 2 \
  -c:a aac -b:a 128k -shortest -movflags +faststart \
  "$cache_root/vyom-f08-1080p.mp4"
ffprobe -v error -show_entries format=duration,size:stream=codec_type,codec_name,width,height,avg_frame_rate \
  -of compact=p=0:nk=0 "$cache_root/vyom-f08-1080p.mp4"
cat > "$cache_root/f08-1080p.html" <<HTML
<!doctype html><meta charset="utf-8"><title>Vyom F08 1080p fixture</title>
<style>body{font:18px sans-serif;background:white;color:#111;margin:24px}</style>
<h1>F08 1080p video and audio</h1>
<video id="video" controls width="960" src="file://$cache_root/vyom-f08-1080p.mp4"></video>
<p id="status">Ready</p><p id="stats"></p>
<script>
const v=document.querySelector('#video');let frames=0;
function countFrame(){frames++;if(v.requestVideoFrameCallback)v.requestVideoFrameCallback(countFrame)}
v.addEventListener('playing',()=>{document.querySelector('#status').textContent='Playing';if(v.requestVideoFrameCallback)v.requestVideoFrameCallback(countFrame)});
setInterval(()=>{const q=v.getVideoPlaybackQuality?.();document.title='F08 '+v.currentTime.toFixed(1)+'s';document.querySelector('#stats').textContent='time='+v.currentTime.toFixed(1)+'s frames='+frames+' dropped='+(q?.droppedVideoFrames??'unavailable')+' total='+(q?.totalVideoFrames??'unavailable')},1000);
</script>
HTML
