# Bounded YouTube media diagnostic: V3

Date: 2026-12-04. Public unsigned video: Blender Foundation Big Buck Bunny (`aqz-KE-bpKQ`). Two fresh-profile runs were capped at 80 seconds wall time each. CEF remote debugging was explicitly enabled for these runs only on `127.0.0.1:19378` and `127.0.0.1:19379`; it remains disabled by default. The isolated profiles were `~/.cache/vyom-dev/profiles/youtube-diag-20261204` and `~/.cache/vyom-dev/profiles/youtube-diag-20261204-repeat`, separate from the owner's normal profile.

## Observations

- CDP `Media.enable` succeeded in both runs. The video element initialized and played after a CDP mouse press/release on YouTube's visible play control; this is an application input simulation, not owner manual validation.
- At the first run's end, player state was still playing at 70.28s of 634.6s, `readyState=4`, 854×480, `buffered=[[0,153.5]]`, 2,113 total frames and 13 dropped frames. The repeat crossed 40.99s and ended still playing at 69.44s, with `buffered=[[0,160]]`, 2,088 total frames and 7 dropped frames. Neither 80-second cap ended with an observed interruption.
- CEF's media pipeline selected **AV1** video through `Dav1dVideoDecoder` and **Opus** audio through `OpusAudioDecoder`. Both were reported non-platform decoders. This run therefore does not support missing H.264/AAC as the cause of this run's outcome; it does not establish why prior YouTube runs failed.
- YouTube media delivery used Fetch POST requests to `googlevideo.com/videoplayback`, returning HTTP 200 with MIME `application/vnd.yt-ump` over HTTP/3. YouTube playback/QoE/watch-time XHR/Fetch statistics returned HTTP 204. No correlated media request failure, CDP media pipeline error, HTML video error, or player interruption transition was observed.
- There is no “before/after interruption” pair in either run because no interruption occurred. Previous owner and agent failure evidence remains recorded separately in [the stabilization report](interactive-stabilization-report.md); these diagnostic runs do not erase it.

Raw sanitized CDP output: [first run](vyom-youtube-diagnostic-v3-runtime.log), [repeat](vyom-youtube-diagnostic-v3-repeat-runtime.log). Query strings and request headers are not recorded. The CEF app used Rune-managed scheduling at its current 30 FPS default; this does not test the owner's 60 FPS retest condition.

## Bounded comparison and limitations

Zen 1.24.3b was available. A fresh profile opened the same unsigned public video and was controlled locally through its Marionette endpoint; the owner's normal profile was not opened or inspected. The page loaded at 854×480 and buffered 20.001 seconds, but stayed paused at 0:00 for the 80-second observation. A real pointer action failed inside Zen's Wayland event dispatch (`NS_ERROR_FAILURE`), and a programmatic `video.play()` attempt was rejected with `NotAllowedError`. No video element error or player interruption appeared. This is an **inconclusive comparison**, not evidence that Zen playback passes or fails: unlike the CEF run, playback did not start. No codec could be selected/observed because no frame was decoded. See [Zen comparison evidence](zen-youtube-diagnostic-v3.md) and [raw Marionette log](zen-youtube-diagnostic-v3-runtime.log).

The prior failure has not been reproduced in either fresh CEF V3 run, including across the 30–40 second failure window. It remains unresolved across the earlier runs and the owner V3 FAIL. The Zen comparison could not establish a playback result because Zen's player remained paused after the input dispatch failed. No codec switch, engine replacement, Chromium build, or binary installation was performed. Both temporary profiles were removed after capture. This completes the bounded diagnostic; further media/frame investigation is deferred.

## Reproduction

From the repository root, launch the existing Rune CEF prototype with the isolated profile and temporary loopback CDP endpoint:

```bash
VYOM_CEF_MODE=rune \
VYOM_CEF_PROFILE="$HOME/.cache/vyom-dev/profiles/youtube-diag-20261204" \
VYOM_CEF_DEVTOOLS_PORT=19378 \
CARGO_BUILD_JOBS=1 \
./experiments/cef-rune-osr/run.sh
```

In another terminal:

```bash
node evidence/m0/cdp-media-diagnostics.js 19378 80 --navigate \
  | tee evidence/m0/vyom-youtube-diagnostic-v3-runtime.log
```

The script redacts query strings and sensitive headers, observes Media/XHR/Fetch requests for media delivery and YouTube playback statistics, polls player state once per second, and records CEF Media domain decoder/pipeline messages where supported. Stop the app after the bounded capture. Delete the diagnostic profile when no longer needed.
