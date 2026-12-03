# Interactive browser stabilization checkpoint

Date: 2026-12-03. Branch: `m0/rune-cef-feasibility`. Baseline: `80ad0e8a13305b6e9c56982cb61392ab29a606bd`. This is a feasibility checkpoint; M0 remains in progress and security attribution remains an outstanding gate.

## Implementation

- Kept Rune's native Wayland window, CEF's X11 Ozone diagnostic configuration, accelerated OSR imports, synchronous copy into Rune-owned textures, and GPU compositor sampling.
- Kept the active page receiving bounded external begin frames at about 30 Hz after load. The local fixture's `requestAnimationFrame`, CSS animation, canvas counter, and asynchronous DOM update continued without input; log: [dynamic fixture runtime](vyom-stabilization-live-runtime.log).
- Unified content insets for CEF sizing, render placement, and pointer translation. Routed primary clicks and drags only through Rune's captured Down/Move/Up phases, preserving distinct down and release events for CEF; added page focus, key down/character/up with Ctrl shortcuts and Unicode surrogate handling, Rune IME preedit/commit forwarding, CEF cursor updates, and popup surface paint/composition.
- Encoded search query bytes as UTF-8 percent-encoded components (unit-tested). Added deterministic interactive and local media fixtures plus generators.

The review findings were plausible symptom contributors, not assumed root causes. The local dropdown initially produced CEF popup `visible=true` then `visible=false` from one ordinary click. Removing the synthetic same-callback mouse down/up pair let the normal click leave the popup open, after which a real pointer click selected an option; this validates the suspected popup/input relationship. Local evidence also supports that continuous frames fix idle dynamic updates, pointer drag selects text, Ctrl+A reaches the focused web field, and CEF emits cursor changes. It does not establish sustained YouTube playback, native clipboard copy-out, all geometry cases, or full audio audibility.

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
| 18 | Mouse-drag text selection | Owner manual FAIL | Agent manual PASS on the local fixture after the final pointer-phase change (visible selection capture: [PNG](vyom-stabilization-drag-selection-updated.png); separate pointer down/up coordinates in [runtime](vyom-popup-click-fixed-runtime.log)) |
| 19 | Cursor changes when hovering over links | Owner manual FAIL | Agent application-level PASS on local fixture: pointer movement over the link produced CEF `CT_HAND` and moving away produced `CT_POINTER`; Rune selects its pointer cursor for `CT_HAND`. The captured desktop image does not include the compositor cursor glyph ([runtime log](vyom-cursor-hover-check-runtime.log), [desktop capture](vyom-cursor-hover-check.png)) |
| 20 | Ctrl+A, Ctrl+C and Ctrl+V | Owner manual FAIL | Agent application-level PASS on the local fixture: Ctrl+A selects page text; Ctrl+C sends CEF's current selection through Rune's native clipboard; `wl-paste` retrieved the selected text; Ctrl+V pasted it into Rune's address field and a separate native Zenity entry. Earlier Ctrl+V into a focused page field also passed. See [page selection/copy runtime](vyom-clipboard-copy-out-bridge-runtime.log), [native clipboard result](vyom-clipboard-copy-out-bridge-result.txt), [address-field paste capture](vyom-clipboard-address-paste-pass.png), [native app paste capture](vyom-clipboard-native-app-paste.png), and [page paste capture](vyom-clipboard-native-paste-pass.png). The earlier direct CEF clipboard attempt remains as before-fix evidence. |
| 21 | YouTube playback | Owner manual FAIL | Agent manual PARTIAL: unsigned Blender Foundation Big Buck Bunny played visibly in CEF for about 38 seconds, then YouTube showed “Something went wrong”; [capture](vyom-youtube-playback-error.png), [runtime log](vyom-youtube-runtime.log) |
| 22 | Video and audio playback | Owner manual FAIL | Agent manual PARTIAL: generated VP9 + Opus 640×360 fixture played to 10.01s; the test-pattern frame counter reached 299 and PipeWire showed an uncorked `rune_cef` playback stream. H.264 + AAC and F08 return media error 4 with zero video frames; no audio route was established for those files. The audio stream was observed, but the agent did not make a perceptual listening judgment. |
| 23 | Dynamic content and animations without user interaction | Owner manual FAIL | Agent manual PASS for local async DOM, rAF, CSS and canvas fixture, with live frame/import log |

Automated: `cargo test --locked --bin rune_cef` (query encoding). Agent manual evidence: application-level pointer and keyboard events went through the Rune window and CEF; this was not DOM event injection. Owner baseline statuses remain separately attributed above.

## Media, resource and runtime evidence

- Media fixtures: generated H.264 + AAC MP4 and VP9 + Opus WebM, both 640×360 at 30fps for 10 seconds. The MP4 source request returned HTTP 200, then CEF reported `MEDIA_ERR_SRC_NOT_SUPPORTED` (code 4), `readyState=0`, and zero frames ([HTTP request log](vyom-media-http-server-log.txt), [HTTP run](vyom-media-http-diagnostic-runtime.log), [instrumented file run](vyom-media-diagnostic-final-runtime.log)). The same fixture did not play with the optional `disable-accelerated-video-decode` switch ([software decode diagnostic log](vyom-media-software-decode-runtime.log)). The WebM fixture reached `readyState=4`, advanced to 10.01 seconds and displayed the moving test pattern; the embedded frame counter reached 299, while 247 `requestVideoFrameCallback` callbacks were observed. PipeWire showed an uncorked `Chromium` stream attributed to `rune_cef` ([runtime log](vyom-media-vp9-runtime.log), [PipeWire observation](vyom-media-vp9-pipewire.txt), [end capture](vyom-media-vp9-played.png)). The page did not expose `audioTracks`; the source contains Opus and a live uncorked output stream was observed, but audio was not perceptually monitored.
- F08 attempt: the generated file is 300 seconds of H.264 Constrained Baseline 1920×1080 at 30fps plus AAC-LC (136,630,207 bytes); `ffprobe` reports those streams. Served through the local fixture server, CEF returned error 4 with `currentTime=0`, `readyState=0`, and 0 frames ([HTTP request log](vyom-media-http-server-log.txt), [runtime log](vyom-f08-diagnostic-final-runtime.log), [capture](vyom-f08-diagnostic-final.png)). Thus playback duration is 0; dropped frames and decode path are not applicable/observable. The media request was accepted with HTTP 200 before CEF cancelled it. The [15-second no-play process sample](vyom-f08-no-play-usage.csv) showed 10–11 processes, PSS 512,322–517,805 KiB and CPU 36.8–52.3% of one core while the active-page scheduler ran; this is a failed-load resource sample, not F08 playback performance, and no GPU decoder attribution is available.
- Codec inference: the H.264/AAC error after a successful HTTP response, alongside successful VP9/Opus playback, points toward missing proprietary codec support in the pinned CEF binary. CEF upstream notes that proprietary codecs are disabled by default in CEF builds and generally require `proprietary_codecs=true` and `ffmpeg_branding=Chrome`; this is supporting context, not direct verification of the exact pinned binary's GN arguments ([CEF upstream issue #3559](https://github.com/chromiumembedded/cef/issues/3559)). No codec flags, binaries or build dependencies were changed.
- Public YouTube attempt: **PARTIAL**. Without signing in, the public Blender Foundation Big Buck Bunny page loaded and played visible video. PipeWire listed an uncorked `Chromium` playback stream whose process binary was `rune_cef`; the screen showed about 0:38 elapsed before YouTube reported “Something went wrong” ([capture](vyom-youtube-playback-error.png), [runtime log](vyom-youtube-runtime.log)). This proves neither sustained playback nor the selected codec/decode path. The YouTube attempt was not the controlled 1080p F08 measurement.
- The older `vyom-f08-1080p-usage.csv` is an invalid no-play sample. The new F08 sample is explicitly labeled failed-load/no-play and must not be treated as playback performance. No hardware decoder is claimed.
- Basic post-change resource sample: [CSV](vyom-stabilization-input-usage.csv), 20 seconds with the animated local fixture active: PSS 497,370 KiB initially and 514,108 KiB finally; process count 11; sampled CPU 85.4–91.3% of one core. Workload continuously animates and is not comparable with the owner's exploratory idle/browsing samples.
- Owner baseline (uncontrolled): sample 1 PSS ~469–473 MiB, 13 processes, idle 0%, peak 51.9% of one core; sample 2 initial ~448 MiB, max ~689 MiB, final ~667 MiB, 13–15 processes, peak 247.8% of one core. Browsing activity was not recorded.
- Accelerated runtime log confirms frame imports and GPU texture sampling, with `cpu_copy=false` in the compositor path. This does not establish hardware video decoding.

## Validation and reproduction

Locked build and unit test commands (one compile job, existing cache):

```sh
CEF_PATH="$HOME/.cache/vyom-dev/cef/cef_binary_158.0.6" CARGO_TARGET_DIR="$HOME/.cache/vyom-dev/target/vyom-rune-osr" CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked --manifest-path experiments/cef-rune-osr/Cargo.toml --bin rune_cef
CEF_PATH="$HOME/.cache/vyom-dev/cef/cef_binary_158.0.6" CARGO_TARGET_DIR="$HOME/.cache/vyom-dev/target/vyom-rune-osr" CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo check --locked --manifest-path experiments/cef-rune-osr/Cargo.toml --bins
```

Both locked commands passed after the checkpoint changes (1 unit test passed). `git diff --check` passed. `python -m py_compile evidence/m0/uinput_pointer_keyboard.py` passed. `cargo fmt --check` was attempted and returned nonzero because rustfmt reports formatting changes throughout the existing experiment binary; automatic formatting was not applied to avoid broad unrelated source churn.

Use the short fixture with `VYOM_CEF_START_URL="file://$PWD/experiments/cef-rune-osr/fixtures/interactive.html"`. The reproducible fixture and generator details are in the [experiment README](../../experiments/cef-rune-osr/README.md).

Fish-compatible launch command for the updated prototype:

```fish
env VYOM_CEF_MODE=rune VYOM_CEF_OZONE_PLATFORM=x11 CARGO_BUILD_JOBS=1 experiments/cef-rune-osr/run.sh
```

## Remaining failures and retest

Known current media failures are H.264/AAC playback and sustained YouTube playback (which stopped after about 38 seconds). The clipboard bridge tracks CEF's `on_text_selection_changed` value per tab and writes it through Rune `Tx::copy` on Ctrl+C. In an application-level run, the page selection reached the native Wayland clipboard (`wl-paste` returned the selected text), and Ctrl+V pasted it into both the Rune address field and a separate native Zenity entry; the earlier native-to-page paste check also passed. See [runtime log](vyom-clipboard-copy-out-bridge-runtime.log), [clipboard text](vyom-clipboard-copy-out-bridge-result.txt), [address field capture](vyom-clipboard-address-paste-pass.png), and [native app capture](vyom-clipboard-native-app-paste.png). The popup regression is documented before and after the pointer-phase fix ([before](vyom-popup-synchronous-close-before-fix.log), [after](vyom-popup-click-fixed-runtime.log)); CEF's option surface rendered and accepted pointer selection ([open menu](vyom-popup-menu-open.png), [selected option](vyom-popup-mouse-open-pass.png)). Do not claim H.264/AAC support or hardware decoding based on the successful VP9/Opus fixture. Full sandbox attribution/security validation, native CEF Wayland allocator investigation and owner retest remain mandatory outstanding M0 work.

Owner retest checklist: (1) run the command above; (2) confirm link hand cursor and drag selection in the local fixture; (3) verify Ctrl+A/C/V both within the page and between page, address field and a native text editor; (4) verify dropdown popup rendering/input; (5) test 1080p video+audio and an unsigned public YouTube video while noting playback time/audio; (6) verify no-input animations; (7) repeat all 23 scenarios including touchpad scroll, two-tab history/scroll/focus, resize, maximize and monitor move. Report owner results separately; this report contains no post-change owner validation.
