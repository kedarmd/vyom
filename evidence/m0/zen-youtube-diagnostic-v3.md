# Bounded Zen comparison: YouTube media V3

Date: 2026-12-04. Browser: installed Zen 1.24.3b. Public unsigned video: Blender Foundation Big Buck Bunny (`aqz-KE-bpKQ`). The diagnostic used a fresh isolated profile at `~/.cache/vyom-dev/profiles/zen-youtube-diagnostic-20261204`; the owner's normal profile and account data were not accessed. Marionette listened on its local loopback endpoint only.

## Result: inconclusive

- Zen loaded the same YouTube page and video at 854×480. It reported a 634.6-second duration, `readyState=4`, and a 20.001-second buffered range.
- Playback stayed paused at `currentTime=0` / YouTube player state `-1` throughout the 80-second observation. The video element reported no media error and no decoded or presented frames beyond its initial count.
- A WebDriver pointer action failed inside Zen's event dispatch with `NS_ERROR_FAILURE`. A `video.play()` fallback was rejected with `NotAllowedError`; it was not treated as a real user action.
- The early resource timing sample had `googlevideo.com` entries with status `0`, but subsequent samples did not show failed entries. Resource Timing is not a complete network-failure log.
- Marionette does not expose Chromium's CDP Media domain, so Zen codec selection and media-pipeline internals were not observable in this run.

This does not show that Zen succeeds or fails at playback. It cannot explain the owner's YouTube FAIL because the player never started in the isolated comparison. The two CEF V3 runs remain the only successful diagnostic playback observations (about 70 seconds each, AV1/Dav1d and Opus); neither reproduced the previous interruption.

Reproduce with:

```bash
profile="$HOME/.cache/vyom-dev/profiles/zen-youtube-diagnostic-20261204"
zen-browser --no-remote --profile "$profile" --marionette \
  'https://www.youtube.com/watch?v=aqz-KE-bpKQ'
python evidence/m0/marionette-zen-youtube-diagnostic.py 2828 80 \
  | tee evidence/m0/zen-youtube-diagnostic-v3-runtime.log
```

The diagnostic script caps the observation at 80 seconds, records only the media host rather than query strings, and does not use the owner's profile. Raw output: [runtime log](zen-youtube-diagnostic-v3-runtime.log).
