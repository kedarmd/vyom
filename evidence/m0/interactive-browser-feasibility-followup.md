# Interactive browser feasibility follow-up

Date: 2026-12-04. Branch: `m0/rune-cef-feasibility`. Baseline: `56ce28ba108e459c84a47bcd89e258aa7334d272`. This is an M0 implementation and evidence follow-up; acceptance criteria are unchanged.

## Latest owner validation

The owner's latest manual results are recorded separately in [the 2026-12-04 owner record](interactive-stabilization-owner-results-2026-12-04.md): 10 PASS, 2 PARTIAL and 1 FAIL, including YouTube playback FAIL and scrolling/resizing PARTIAL. These do not overwrite the prior 23-scenario owner baseline or agent results.

## YouTube and upstream CEF comparison

CEF issue [#4182](https://github.com/chromiumembedded/cef/issues/4182) reports 40–50-second YouTube interruptions in CEF 146–149 and says the reporter reproduced in `cefclient.app` but not Chrome 148. A later report says a CEF build with proprietary codecs enabled did not show the symptom; the CEF maintainer replied that codec branding could alter YouTube fingerprinting and closed the report as not planned. That upstream issue is macOS-focused and does not establish a Linux root cause.

CEF issue [#3559](https://github.com/chromiumembedded/cef/issues/3559) says default CEF/Chromium builds disable H.264/AAC. It identifies `proprietary_codecs=true ffmpeg_branding=Chrome` as the Chromium GN configuration for enabling them and discusses licensing obligations for redistributed software decoding.

For a separate Linux sample check, the official CEF CDN sample artifact for CEF `158.0.6+g23f1736` / Chromium `158.0.8127.89` was downloaded to the external cache, not installed system-wide. Its CDN ETag `8068a10ddebe02a77c60899f95f1ca57` matched the archive MD5. The artifact contains `cefsimple` rather than `cefclient`; it has no offscreen-rendering switch. `cefsimple` ran on the host's native Wayland session with a fresh unsigned profile and loaded the same public Blender Foundation video as Vyom. Its Chromium log contains `DEMUXER_ERROR_NO_SUPPORTED_STREAMS` and YouTube's `No available adapters` console message. The attempt did not yield reliable video progress/current-time instrumentation, so it does **not** establish that the 30–40-second interruption reproduces in Linux `cefsimple`. A matching upstream Linux offscreen/cefclient comparison was unavailable from this sample artifact. The previous Vyom run did fail at about 38–42 seconds, across CEF-managed and external scheduling and across repeated software/hardware decode configurations; see [the stabilization report](interactive-stabilization-report.md).

A conventional Chromium executable is not installed in the test environment, so same-network Chrome/Chromium comparison was unavailable. No browser binary was installed for this check. No CEF distribution or dependency was changed.

### Codec distribution assessment

The pinned official Spotify-hosted CEF distribution is regularly updated and available with standard/minimal/sample artifacts, but its default Linux build does not provide H.264/AAC. Its CEF/Chromium revision and provenance are explicit. The exact flags of the already cached minimal artifact are not embedded in its manifest; runtime `canPlayType()` evidence independently shows those codecs unavailable.

A codec-enabled build from the exact CEF/Chromium revision is technically possible through CEF's documented Chromium build pipeline, but it requires maintaining and distributing a custom, security-updated Chromium build and resolving jurisdiction-specific patent/codecs licensing. It is a large source build with ongoing Chromium update and provenance obligations. The maintained third-party Linux codec-enabled binary candidates found during this bounded search did not provide enough evidence of alignment with the pinned cef-rs revision, security-update policy, reproducible provenance, licensing, and redistribution terms to recommend or install one. None was downloaded or installed. A custom codec build is not justified by the current evidence and would need a separate owner-approved distribution decision. H.264/AAC remains a separate unresolved compatibility requirement.

## F08 controlled VP9/Opus fixture

A reproducible fixture generator is [here](../../experiments/cef-rune-osr/fixtures/generate-f08-vp9-opus.sh). It produced a cache-only 101,380,381-byte WebM of five minutes, 1920×1080 30 fps VP9 plus 48 kHz Opus; SHA-256 is `95fe31781f42e056eb04a3517dfaeb529795e34a760bba4a9ab16aafca51bbac`. The fixture was served over loopback HTTP with status 200 and started by a real Rune pointer click. After 300.01 seconds the page reported `ended`, `readyState=4`, 1920×1080, no media error, 9,004 total video frames and zero dropped frames (0% reported drops). The `requestVideoFrameCallback` counter was 9,001. A 55.73-second PipeWire monitor capture contained the generated 440 Hz tone (RMS 0.08838 in three 1-second windows). This confirms digital output to the sink but not human audibility.

A 60-second process-tree sample during playback showed 11 processes median, 589,860–631,476 KiB PSS (621,193 KiB median), 0–208.4% aggregate CPU of one core (132.4% median), and 3.54–3.68 GiB MemAvailable. No GPU activity tool/counter was available. The CEF media vmodule did not expose the selected media decoder, so software versus hardware decode remains unknown. Accelerated CEF frame imports and GPU texture composition are independently logged; these do not identify the video decode path. Raw compact evidence is in [F08 results](vyom-f08-vp9-opus-1080p-5min-results.txt), [runtime trace](vyom-f08-vp9-opus-1080p-5min-runtime.log), [process sample](vyom-f08-vp9-opus-process-usage.csv), and [final page capture](vyom-f08-vp9-opus-1080p-5min.png). This validates the supported-codec F08 playback duration and drop-count portion; H.264/AAC remains separately unresolved.

## Scrolling and frame delivery

`VYOM_CEF_FRAME_RATE` configures the CEF-managed OSR maximum from 1 through 60 FPS; default remains 30. Final independent-tab measurements on the animated fixture delivered 29.95 FPS at a 30 FPS cap (33.29 ms p50, 44.02 ms p95, 93.39 ms max) and 59.90 FPS at a 60 FPS cap (16.66 ms p50, 31.96 ms p95, 59.68 ms max). The higher cap nearly doubled actual active-tab callback cadence, but the p95 still missed the provisional 25 ms target. See the [comparison summary](vyom-frame-rate-comparison.txt) and [30 FPS](vyom-frame-rate-30-runtime.log) / [60 FPS](vyom-frame-rate-60-runtime.log) traces. These are per-tab CEF accelerated callback intervals, not Wayland presentation timestamps; compositor presentation and true input-to-display latency remain unmeasured. A wheel-to-next-OSR-frame diagnostic was added, but the final uinput wheel attempts did not reach Rune's wheel handler. Prior notched-wheel page movement is in the stabilization report; normal mouse-wheel mapping is unchanged.

Wheel mapping continues to preserve ordinary notched mouse-wheel handling. Precise/non-notched events retain fractional deltas, phase and momentum through CEF 158's `WheelInputEvent`. Rune exposes page-local pointer coordinates but not the required Wayland desktop origin, so the CEF screen coordinates remain window-relative approximations. Prior synthetic high-resolution events were normalized before reaching the handler. Physical touchpad scrolling and subjective smoothness remain pending owner testing.

## Resize and popup geometry

Rune derives CEF viewport dimensions from physical frame size divided by Rune's current input scale, minus the shared content insets. The compositor now scales the latest CEF texture over the current content viewport during resize, avoiding a stale-size letterbox while CEF processes `WasResized`; after the next OSR frame, CEF texture and viewport dimensions should match. Popup coordinates use independent horizontal/vertical scales based on the current viewport. The latest controlled tiled resize changed the window from 1267×1386 to 1147×1386 and the CEF viewport from 1251×1282 to 1131×1282. However, with the desktop pointer stationary during the compositor's 120 px window reposition, a subsequent click reported page-local x=144 where the visible target corresponded to x≈24; it did not activate the link ([resize capture](vyom-geometry-resize-final.png), [click capture](vyom-geometry-click-final.png)). Earlier testing on a separate run did activate a link after resize, so this is inconsistent and remains unresolved; no fix is claimed. A fresh pointer motion after resize, continuous edge-drag, non-1.0 scale transitions, and popup clipping at each viewport edge still require validation. The existing latest-frame reference and GPU copy path are unchanged.

## Independent review fixes and limits

- Async clipboard reads capture the originating tab and a focus-context epoch. The callback discards data if the tab, epoch, web focus, or address focus changes before resolution. Unit coverage checks each invalidation condition. A focus move within the web document that occurs without Rune receiving a pointer/focus transition cannot be observed by this adapter and remains a framework boundary.
- Normal logs no longer print raw logical key values, selected text/clipboard lengths, page titles, or renderer process arguments. Clipboard contents are never logged. Media/network logs still require redaction before sharing.
- CEF cursor mappings now include text, pointer, crosshair, wait/progress, help, no-drop, move/pan, grab, alias/copy, cell, zoom, hidden, and supported resize forms. CEF custom cursor bitmaps are not imported; unsupported cursor types fall back to Rune's default.
- Rune's pinned `KeyEvent` carries logical key values and modifier pressed state but no physical `DomCode` or general key-up state for ordinary keys. Printable logical text is sent as a CEF raw-key-down/character/key-up sequence; named keys use the pair synthesized by the adapter. Physical key identity/repeat timing cannot be reconstructed from this Rune API.
- IME preedit/commit/finish continue through CEF composition calls. No physical input-method composition was exercised here; IME validation remains pending owner testing and is distinct from the existing direct Unicode insertion check.
- The checkpoint test-count line is corrected to the actual six locked unit tests after the new clipboard-context and cursor tests.

## Reproduction commands

F08 fixture generation:

```sh
experiments/cef-rune-osr/fixtures/generate-f08-vp9-opus.sh
```

The generator writes outside the repository by default. To serve the cached fixture from the repository root, create a temporary symlink, then remove it after the test:

```sh
ln -s "$HOME/.cache/vyom-dev/f08/f08-vp9-opus-1080p-300s.webm" experiments/cef-rune-osr/fixtures/f08-vp9-opus-1080p-300s.webm
```

Serve from the repository root:

```sh
python -m http.server 8765 --bind 127.0.0.1
```

Fish-compatible app launch for the normal 30 FPS owner retest:

```fish
env VYOM_CEF_MODE=rune VYOM_CEF_OZONE_PLATFORM=x11 VYOM_CEF_FRAME_RATE=30 VYOM_CEF_START_URL="http://127.0.0.1:8765/experiments/cef-rune-osr/fixtures/media.html?src=f08-vp9-opus-1080p-300s.webm" CARGO_BUILD_JOBS=1 experiments/cef-rune-osr/run.sh
```

Use a real click on Play, let it run for five minutes, and record the page status and whether audio is audible. For scroll retesting, use the local interactive fixture and exercise both a conventional wheel and a physical touchpad. For resize, continuously edge-drag, maximize/restore, move between displays with different scale factors if available, and open dropdowns near all four content edges. Check that links remain clickable after each transition, including after moving the pointer following a resize. Retest tab/focus changes while pasting so an outstanding clipboard read cannot land in a different field. Also test physical IME composition separately from direct Unicode entry.

Current owner retest priorities: physical touchpad smoothness; YouTube playback beyond 60 seconds; the five-minute VP9/Opus fixture; stationary-pointer and fresh-motion clicks after continuous resize/maximize/restore; popup placement at content edges; asynchronous paste across tab/focus changes; and IME composition. Existing passing interactions should be spot-checked after these transitions.

Remove the temporary fixture link after testing:

```sh
rm experiments/cef-rune-osr/fixtures/f08-vp9-opus-1080p-300s.webm
```
