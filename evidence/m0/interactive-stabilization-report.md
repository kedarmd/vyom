# Interactive browser stabilization checkpoint

Date: 2026-12-03. Branch: `m0/rune-cef-feasibility`. Baseline: `80ad0e8a13305b6e9c56982cb61392ab29a606bd`. This is a feasibility checkpoint; M0 remains in progress and security attribution remains an outstanding gate.

## Implementation

- Kept Rune's native Wayland window, CEF's X11 Ozone diagnostic configuration, accelerated OSR imports, synchronous copy into Rune-owned textures, and GPU compositor sampling.
- Kept the active page receiving bounded external begin frames at about 30 Hz after load. The local fixture's `requestAnimationFrame`, CSS animation, canvas counter, and asynchronous DOM update continued without input; log: [dynamic fixture runtime](vyom-stabilization-live-runtime.log).
- Unified content insets for CEF sizing, render placement, and pointer translation. Added primary press/move/release and drag state, page focus, key down/character/up with Ctrl shortcuts and Unicode surrogate handling, Rune IME preedit/commit forwarding, CEF cursor updates, and popup surface paint/composition.
- Encoded search query bytes as UTF-8 percent-encoded components (unit-tested). Added deterministic interactive and local media fixtures plus generators.

The review findings were plausible symptom contributors, not assumed root causes. Local evidence supports that continuous frames fix idle dynamic updates, pointer drag selects text, fixture clicks arrive, Ctrl+A reaches the focused web field, and CEF emits cursor changes. It does not establish that media decoding, audio routing, YouTube policy, clipboard integration, all geometry cases, or popup input now work.

## Owner scenario matrix

Owner results below are the pre-change observations in [the preserved owner record](interactive-stabilization-owner-results.md). The agent column is independently executed evidence after changes. “Not tested” means no post-change validation, not a failure. No result below is presented as owner validation of this patch.

| # | Scenario | Owner baseline | Agent after changes |
|---:|---|---|---|
| 1 | Wikipedia navigation using the address bar | Owner manual PASS | Not tested |
| 2 | Clicking website links | Owner manual PASS | Not tested |
| 3 | Back, Forward and Reload | Owner manual PASS | Not tested |
| 4 | Address-bar search | Owner manual PASS | Automated PASS (query encoding unit test); browser search not tested |
| 5 | Slow and fast touchpad scrolling functionality | Owner manual PASS | Not tested |
| 6 | Uppercase letters, numbers and special characters | Owner manual PASS | Not tested after patch |
| 7 | Switching focus between address bar and website fields | Owner manual PASS | Agent manual PASS (web-field key delivery; address field retest pending) |
| 8 | Different websites in both tabs | Owner manual PASS | Not tested after patch |
| 9 | Rapid tab switching | Owner manual PASS | Not tested after patch |
| 10 | Retained scroll positions | Owner manual PASS | Not tested after patch |
| 11 | Keyboard input reaching the correct tab | Owner manual PASS | Agent manual PASS (focused field key reached; two-tab retest pending) |
| 12 | Maximise and restore | Owner manual PASS | Not tested after patch |
| 13 | Moving between laptop and external monitor | Owner manual PASS | Not tested after patch |
| 14 | Accurate clicks after resizing | Owner manual PASS | Not tested after patch |
| 15 | Scrolling smoothness | Owner manual PARTIAL | Not tested |
| 16 | Typing into Google's search field | Owner manual PARTIAL | Not tested (local fixture only) |
| 17 | Window resizing | Owner manual PARTIAL | Automated geometry calculation/build PASS; live resize not tested |
| 18 | Mouse-drag text selection | Owner manual FAIL | Agent manual PASS on local fixture (visible selection capture: [PNG](vyom-stabilization-drag-selection.png)) |
| 19 | Cursor changes when hovering over links | Owner manual FAIL | Agent manual FAIL / incomplete: CEF cursor callback observed; link hover hand cursor not validated |
| 20 | Ctrl+A, Ctrl+C and Ctrl+V | Owner manual FAIL | Agent manual FAIL: Ctrl+A selected all; Ctrl+C did not populate Wayland clipboard (`wl-paste` empty); Ctrl+V and external app transfer not verified |
| 21 | YouTube playback | Owner manual FAIL | Not tested; public video attempt remains outstanding |
| 22 | Video and audio playback | Owner manual FAIL | FAIL: local 1080p fixture presented black, no attributable app audio stream; codec support and decode path unresolved |
| 23 | Dynamic content and animations without user interaction | Owner manual FAIL | Agent manual PASS for local async DOM, rAF, CSS and canvas fixture, with live frame/import log |

Automated: `cargo test --locked --bin rune_cef` (query encoding). Agent manual evidence: application-level pointer and keyboard events went through the Rune window and CEF; this was not DOM event injection. Owner baseline statuses remain separately attributed above.

## Media, resource and runtime evidence

- Local short media fixture is H.264 video + AAC audio. F08 generator creates a 300-second 1920×1080 30fps H.264 Baseline + AAC file outside the repository at `~/.cache/vyom-dev/f08/`; `ffprobe` confirmed those declared streams. This proves container/stream presence, not CEF decoder support or hardware acceleration.
- F08 application attempt: **FAIL**. The `<video>` control was shown, but the captured content was black ([capture](vyom-f08-black-output.png)) and no app-attributable PipeWire stream was established. A second local short-fixture attempt with the opt-in `disable-accelerated-video-decode` Chromium switch also remained black and produced no further view-frame imports ([software decode diagnostic log](vyom-media-software-decode-runtime.log)). The fixture contains decodable test-pattern H.264/AAC streams: `ffprobe` reports H.264 640×360 30fps and AAC, and `ffmpeg` extracted a visible frame. These observations narrow the problem to the CEF/OSR media path but do not isolate the exact decoder, compositor/overlay presentation, or audio cause. No valid playback duration, dropped-frame count, CPU/GPU media sample, or decode path is available. The older `vyom-f08-1080p-usage.csv` is an invalid no-play sample and must not be treated as a measurement. YouTube was not attempted in this run. Audio routing remains independently unverified.
- Basic post-change resource sample: [CSV](vyom-stabilization-input-usage.csv), 20 seconds with the animated local fixture active: PSS 497,370 KiB initially and 514,108 KiB finally; process count 11; sampled CPU 85.4–91.3% of one core. Workload continuously animates and is not comparable with the owner's exploratory idle/browsing samples.
- Owner baseline (uncontrolled): sample 1 PSS ~469–473 MiB, 13 processes, idle 0%, peak 51.9% of one core; sample 2 initial ~448 MiB, max ~689 MiB, final ~667 MiB, 13–15 processes, peak 247.8% of one core. Browsing activity was not recorded.
- Accelerated runtime log confirms frame imports and GPU texture sampling, with `cpu_copy=false` in the compositor path. This does not establish hardware video decoding.

## Validation and reproduction

Locked build and unit test commands (one compile job, existing cache):

```sh
CEF_PATH="$HOME/.cache/vyom-dev/cef/cef_binary_158.0.6" CARGO_TARGET_DIR="$HOME/.cache/vyom-dev/target/vyom-rune-osr" CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked --manifest-path experiments/cef-rune-osr/Cargo.toml --bin rune_cef
CEF_PATH="$HOME/.cache/vyom-dev/cef/cef_binary_158.0.6" CARGO_TARGET_DIR="$HOME/.cache/vyom-dev/target/vyom-rune-osr" CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo check --locked --manifest-path experiments/cef-rune-osr/Cargo.toml --bins
```

Use the short fixture with `VYOM_CEF_START_URL="file://$PWD/experiments/cef-rune-osr/fixtures/interactive.html"`. The reproducible fixture and generator details are in the [experiment README](../../experiments/cef-rune-osr/README.md).

Fish-compatible launch command for the updated prototype:

```fish
env VYOM_CEF_MODE=rune VYOM_CEF_OZONE_PLATFORM=x11 CARGO_BUILD_JOBS=1 experiments/cef-rune-osr/run.sh
```

## Remaining failures and retest

Known current failures are clipboard transfer from web content to the native Wayland clipboard, local media presentation/audio, and unverified link cursor behavior. Ctrl+V, external native clipboard round-trip, YouTube playback, popups and media decoding telemetry are not tested. Causes are not yet proven; do not attribute media failure to codecs or hardware decode without independent decoder/audio/render evidence. Full sandbox attribution/security validation, native CEF Wayland allocator investigation and owner retest remain mandatory outstanding M0 work.

Owner retest checklist: (1) run the command above; (2) confirm link hand cursor and drag selection in the local fixture; (3) verify Ctrl+A/C/V both within the page and between page, address field and a native text editor; (4) verify dropdown popup rendering/input; (5) test 1080p video+audio and an unsigned public YouTube video while noting playback time/audio; (6) verify no-input animations; (7) repeat all 23 scenarios including touchpad scroll, two-tab history/scroll/focus, resize, maximize and monitor move. Report owner results separately; this report contains no post-change owner validation.
