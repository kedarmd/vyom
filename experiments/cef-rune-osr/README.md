# CEF OSR experiment

Pinned dependencies: Rune `db60aabee07a81cf388500394b7ba930c1611ea2`, cef-rs `32107920c9e9a4ffcd30a8a9bd7243f40d875122`, CEF 158.0.6 (`g23f1736`, Chromium 158.0.8127.89). The binary distribution is derived from cef-rs at the pinned revision. Do not build Chromium or CEF from source.

CEF's matching Linux OSR renderer validates DMA-BUF planes, imports EGL images and copies them to an application-owned texture before the callback returns (`tests/shared/browser/osr_renderer_gl_linux.cc`). The prototype keeps CEF accelerated OSR enabled in the default mode. It does not retain CEF-owned FDs or buffers after callbacks.

## Reproducible local setup

Keep downloaded and generated files outside the repository under `~/.cache/vyom-dev/{sources,cef,target,profiles,logs}`. Install the compatible CEF distribution in `~/.cache/vyom-dev/cef/cef_binary_158.0.6`, and set `CEF_PATH` to that directory. The project Cargo config uses two build jobs. `run.sh` sets a persistent target directory, disables development debug symbols, isolates browser profiles, and lowers process priority with `nice`/`ionice`. Set `CARGO_BUILD_JOBS=1` if memory pressure persists. No system-wide Cargo, kernel, swap, compositor or application settings are changed.

```sh
VYOM_CEF_MODE=cpu experiments/cef-rune-osr/run.sh
VYOM_CEF_MODE=accelerated experiments/cef-rune-osr/run.sh
VYOM_CEF_MODE=rune experiments/cef-rune-osr/run.sh
```

The Rune accelerated compositor experiment is reproducible with CEF on X11 Ozone and Rune on the current native Wayland session:

```sh
VYOM_CEF_MODE=rune VYOM_CEF_OZONE_PLATFORM=x11 \
  VYOM_CEF_PROFILE="$HOME/.cache/vyom-dev/profiles/cef-rune" \
  CARGO_BUILD_JOBS=1 experiments/cef-rune-osr/run.sh
```

For a check-only build using the same pinned lockfile and cache:

```sh
CEF_PATH="$HOME/.cache/vyom-dev/cef/cef_binary_158.0.6" \
CARGO_TARGET_DIR="$HOME/.cache/vyom-dev/target/vyom-rune-osr" \
CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 \
cargo check --locked --manifest-path experiments/cef-rune-osr/Cargo.toml --bins
```

For a bounded runtime and sandbox evidence, set `VYOM_CEF_AUTOCLOSE_SECS=45`, capture the live root PID, then run `evidence/m0/verify-renderer-sandbox.py <root-pid> <runtime-log>` and `evidence/m0/sample-process-tree.py <root-pid> 20`. The root PID is the `rune_cef` process without a `--type=` argument. `run.sh` always invokes Cargo with `--locked`.

For a focused accelerated-frame allocator diagnostic, set
`VYOM_CEF_DIAGNOSTICS=1`. To request an OSR size independently of the
compositor's window geometry, set `VYOM_CEF_VIEW_SIZE=640x360`:

```sh
VYOM_CEF_DIAGNOSTICS=1 VYOM_CEF_VIEW_SIZE=640x360 \
  VYOM_CEF_MODE=accelerated experiments/cef-rune-osr/run.sh
```

On this machine, CEF's native Wayland Ozone backend does not allocate its first accelerated frame. The successful GPU-import diagnostic keeps the Rune window on native Wayland and selects X11/XWayland only for CEF's offscreen GPU backend:

```sh
VYOM_CEF_VIEW_SIZE=640x360 VYOM_CEF_OZONE_PLATFORM=x11 \
  VYOM_CEF_MODE=accelerated experiments/cef-rune-osr/run.sh
```

The `VYOM_CEF_GL_BACKEND` and `VYOM_CEF_ANGLE_BACKEND` switches are diagnostic controls. Do not set the GL switch to `egl` on this CEF build: Chromium rejects that implementation and restarts its GPU process. The ANGLE `vulkan` selection is accepted but does not fix the native-Wayland allocation failure.

Each mode defaults to its own profile (`profiles/cef-cpu`, `profiles/cef-accelerated`, or `profiles/cef-rune`); set `VYOM_CEF_PROFILE` to override. Logs remain in the cache. The checked-in fixtures are local `data:` documents; no personal browser profile or credentials are used. Both examples set `Settings.no_sandbox = false`; neither uses TLS-bypass or sandbox-disabling switches.

## Runtime results (2026-12-03, CachyOS/Hyprland Wayland)

- **CEF CPU OSR: PASS.** The standalone winit sample launched CEF with sandboxing enabled and produced a `PET_VIEW` callback at `1267x1386`. The fixture is visible in [cef-osr-cpu-window.png](../../evidence/m0/cef-osr-cpu-window.png); the callback log is [cef-osr-cpu.log](../../evidence/m0/cef-osr-cpu.log).
- **Rune + CEF CPU OSR: PASS.** CEF subprocess dispatch and initialization run before Rune starts, on the process main thread. Rune's frame poll sends CEF external begin frames and pumps CEF. `OnPaint` copies the CEF-owned BGRA bytes before returning, then pushes the owned frame into Rune `NativeSurface`. Runtime reported `PET_VIEW`, `1280x720`, BGRA; [cef-rune-window.png](../../evidence/m0/cef-rune-window.png) shows the actual local CEF page, and [cef-rune-cpu.log](../../evidence/m0/cef-rune-cpu.log) records the callback and selected Rune Vulkan device.
- Both examples set `Settings.no_sandbox = false` and the process tree has no application-level `--no-sandbox` switch. This confirms the configured launch path, but exact renderer callback to host-process attribution remains **BLOCKED**; see the updated sandbox discussion below. Chromium's `--no-zygote-sandbox` applies to its zygote launcher and does not by itself establish renderer sandbox status.
- **Standalone winit + accelerated CEF OSR: PASS.** The standalone experiment delivered 397 `OnAcceleratedPaint` callbacks for the animated local fixture. Every callback reported one BGRA plane, 640×360 coded/visible size, stride 2560, offset 0, Intel `i915` DMA-BUF fdinfo, and DRM modifier `0x0100000000000001`. All 397 imports copied into a winit-owned texture without an error; its compositor evidence identifies that window as `winit window`. Preserve this as separate upstream/importer evidence: [accelerated callback log](../../evidence/m0/cef-osr-accelerated-clean.log), [standalone winit screenshot](../../evidence/m0/cef-accelerated-ozone-x11-window.png), and [process snapshot](../../evidence/m0/cef-accelerated-sandbox-processes.txt). The snapshot shows sandbox-related process fields but does not independently correlate a renderer callback to a host PID.

  Standalone lifecycle revalidation closes through CEF and logs `CEF_ON_BEFORE_CLOSE`, `CEF_BROWSER_REFERENCE_RELEASED`, and `CEF_SHUTDOWN_COMPLETE` in [shutdown evidence](../../evidence/m0/cef-standalone-shutdown.log). No remote-debugging switch is set.

- **Rune + accelerated CEF OSR: PASS on the isolated X11 Ozone CEF backend.** Rune remains a native Wayland surface (`xwayland=false` in [Hyprland compositor evidence](../../evidence/m0/rune-cef-accelerated-compositor.json)). The refreshed [runtime log](../../evidence/m0/rune-cef-x11-review-final.log) reports 609 imports, renderer device `DeviceKey(0)`, synchronized copies into owned textures before the CEF callback returns, and Rune queue completions. Import callbacks run on the Rune message-pump/UI thread: the accumulated import wait was 4,122,555 μs over 609 frames (mean 6.77 ms, max 26.30 ms), so this path has measurable UI-thread blocking that remains a performance risk. The [static page screenshot](../../evidence/m0/rune-cef-static-idle-final.png) and earlier [animated fixture screenshot](../../evidence/m0/rune-cef-accelerated-screen.png) show actual CEF-rendered content. A separate resize test is recorded in [resize log](../../evidence/m0/rune-cef-resize-validation.log) and before/after [compositor states](../../evidence/m0/rune-cef-resize-before.json) and [compositor state](../../evidence/m0/rune-cef-resize-after.json): the Rune content width changed from 1267 to 1087 DIP, CEF imported at 1087×1386, and the reverse resize restored 1267×1386.

  The CEF DMA-BUF is copied synchronously into a Rune-device-owned texture by pinned cef-rs `SharedTextureHandle::import_texture`; the importer waits for the GPU copy before returning from `OnAcceleratedPaint`. Rune's compositor samples that owned texture. The accelerated code contains no framebuffer `OnPaint`, CPU readback, or retained CEF-owned FD. CEF's frame return and buffer reuse therefore occur only after the owned copy completes. Evidence lines report `gpu_copy_waited_before_callback_return=true cpu_readback=false`.

  **Renderer sandbox status is BLOCKED, not PASS.** Renderer-side callbacks report namespace-local PID 1 and cannot read `/proc/self/ns/pid` under the sandbox. The host sees multiple descendants whose `NSpid` ends in 1 (including zygotes and renderer candidates), so the earlier PID-only correlation was ambiguous and is retracted. The corrected [verifier output](../../evidence/m0/rune-cef-sandbox-ambiguity.txt) deliberately refuses to claim an identity match. `NoNewPrivs=1` / `Seccomp=2` on some candidates is not attributable to a particular callback. The application still sets `Settings.no_sandbox=false`; the bounded process snapshot also confirms remote-debugging switches are absent. Browser close acknowledgment, browser-reference release and Rune GPU queue drain completed in repeated bounded launches.

  The refreshed animated run's [raw resource CSV](../../evidence/m0/rune-cef-x11-review-final-usage.csv) uses KiB units: the process tree ranged from 10–11 processes and 469.9–476.1 MiB PSS (481,191–487,560 KiB), with 3.38–3.44 GiB MemAvailable (3,547,808–3,610,320 KiB) during the measured interval. The separate [static-page run log](../../evidence/m0/rune-cef-static-idle-final.log), [raw CSV](../../evidence/m0/rune-cef-static-idle-final-usage.csv), and window-only [screenshot](../../evidence/m0/rune-cef-static-idle-window.png) show 10 stable processes after startup, 463.8–472.3 MiB PSS, median sampled process-tree CPU of 0.0% of one core, and 3.43–3.59 GiB MemAvailable. Its 75-second run invoked the CEF pump 153 times (about 2.0 calls/s), delivered 101 scheduled callbacks, and stopped requesting external frames after the first static frame. No remote-debugging port is enabled by default.

  Rune's pinned `NativeSurface.push_dmabuf` importer [accepts only linear ARGB8888 modifier 0](https://github.com/anomalyco/rune/blob/db60aabee07a81cf388500394b7ba930c1611ea2/crates/rune-media/src/native_surface/linux.rs), while CEF returns tiled modifier `0x0100000000000001`. Rune's NativeSurface completion path also does not provide a callback-lifetime guarantee for retaining CEF buffers. This prototype therefore uses `Frame::gpu_handle()` and the same renderer device for an owned GPU copy and compositor sampling; it does not forward a duplicated CEF FD into `push_dmabuf`. See the pinned [Rune frame/compositor API](https://github.com/anomalyco/rune/blob/db60aabee07a81cf388500394b7ba930c1611ea2/crates/rune-media/src/native_surface/mod.rs) and cef-rs [DMA-BUF import](https://github.com/tauri-apps/cef-rs/blob/32107920c9e9a4ffcd30a8a9bd7243f40d875122/cef/src/osr_texture_import/dmabuf.rs) / [Vulkan copy path](https://github.com/tauri-apps/cef-rs/blob/32107920c9e9a4ffcd30a8a9bd7243f40d875122/cef/src/osr_texture_import/vulkan.rs).

- **CEF native-Wayland accelerated OSR: FAIL before first paint.** This remains unresolved: repeated runs, including a CEF-fixed 640×360 viewport, show `Unable to allocate frame for first frame capture: OOM?`; no accelerated callback arrives. Forcing ANGLE's Vulkan backend has the same result. The Rune window remains native Wayland during the X11 Ozone CEF integration experiment; X11 is not the production backend.

  Revalidation on the current build and dynamic viewport is captured in [native-Wayland runtime log](../../evidence/m0/rune-cef-native-wayland-final.log) and [process usage CSV](../../evidence/m0/rune-cef-native-wayland-final-usage.csv): at 1267×1386, Chromium emitted the first-frame allocation error, delivered zero imports, and then closed cleanly. The source-linked investigation and [Wayland DMA-BUF feedback](../../evidence/m0/wayland-dmabuf-ar24.txt) record the bounded GBM and modifier probes. The probes show the tested render nodes can allocate AR24 with compositor-advertised modifiers at the tested sizes; they do not validate Chromium's full SharedImageFactory path. See [allocation investigation](../../evidence/m0/wayland-ozone-allocation-investigation.md) and [raw probe output](../../evidence/m0/gbm-wayland-modifier-probe.log).

  Further alternatives were tested without changing the Rune window backend. `VYOM_CEF_ANGLE_BACKEND=vulkan` still logs the first-frame allocator error ([log](../../evidence/m0/cef-osr-accelerated-angle-vulkan.log)). `VYOM_CEF_GL_BACKEND=egl` is rejected by this CEF build's GL implementation allowlist before GPU initialization ([log](../../evidence/m0/cef-osr-accelerated-egl.log)). Expanded `vmodule` logging still produced no lower-level shared-image failure reason ([log](../../evidence/m0/cef-osr-accelerated-gpu-diag.log)).

  Chromium's [first-frame capturer](https://github.com/chromium/chromium/blob/158.0.8127.89/components/viz/service/frame_sinks/video_capture/frame_sink_video_capturer_impl.cc#L919-L941) reserves from an 11-frame pool; it does not fail due to the pool being full on the first callback. The [native shared-image frame allocator](https://chromium.googlesource.com/chromium/src/+/refs/branch-heads/8127/media/gfx/renderable_mappable_shared_image_video_frame_pool.cc#L207-L269) requests a Linux scanout buffer and returns null when `CreateSharedImage` fails. CEF's [GPU-memory-buffer context](https://chromium.googlesource.com/chromium/src/+/refs/branch-heads/8127/components/viz/service/frame_sinks/gmb_video_frame_pool_context_provider_impl.cc) forces native GMB handles. The remaining uncertainty is why this Ozone Wayland path cannot create that shared image even though its ANGLE/EGL and basic GBM capabilities are present. No CEF/Chromium source was modified or rebuilt.

The native Wayland CEF allocation failure, CPU Rune sample, and standalone winit diagnostic remain separately reported. No M0 acceptance criterion is changed by this implementation checkpoint; this experiment does not claim full M0 completion or production browser readiness.

The small Rune prototype is an intermediate M0 experiment, not the production browser interface. No M0 acceptance criterion is changed or claimed complete here.

## Interactive browser checkpoint (2026-12-04)

The Rune-hosted accelerated binary now opens two independent CEF browser instances in separate tabs. Rune owns the tabs, address field, navigation buttons and hit regions; CEF owns each page. Address submission accepts HTTP/HTTPS URLs, resolves bare hostnames to HTTPS, and sends other text to a search URL. Each tab keeps its own browser history and GPU frame. Pointer movement, primary click, wheel and focused keyboard events are translated from Rune layout points to the active CEF view. The content viewport excludes Rune's 8-point side padding and 104-point toolbar, and follows the window size. Page focus is forwarded to CEF.

The initial pages are `https://example.com` and `https://httpbin.org/forms/post` so the prototype presents both an HTTPS document and a public form fixture. The form fixture is not submitted. By default, CEF manages OSR frame scheduling with a 30 fps maximum. An application-level no-input test confirmed that asynchronous DOM updates, `requestAnimationFrame`, CSS animation, and canvas drawing continued; a 10.01-second VP9/Opus fixture also completed with media audio routed to the active PipeWire sink. `VYOM_CEF_FRAME_MODE=external` selects the separately validated Rune-driven external begin-frame path, bounded at about 30 fps. Both use the pinned CEF API and preserve accelerated imports as synchronous copies into Rune-owned textures before the CEF callback returns. See the [scheduler comparison](../../evidence/m0/vyom-frame-scheduler-comparison.txt). For CEF-managed diagnostics, `VYOM_CEF_FRAME_RATE=30` or `60` selects the per-browser maximum (accepted range 1–60); default remains 30. Accelerated frame delivery is measured per tab, including mean, p50, p95 and maximum callback interval. This is not Wayland presentation feedback. The five-minute 1080p VP9/Opus fixture is generated by `fixtures/generate-f08-vp9-opus.sh`. See the [interactive browser feasibility follow-up](../../evidence/m0/interactive-browser-feasibility-followup.md) for owner results, upstream CEF media investigation, frame-rate comparison, and remaining test limits.

Remote debugging remains disabled in normal runs: the launch strips inherited debugging switches and `Settings.remote_debugging_port` is always `0`. For the process-identification experiment only, set `VYOM_CEF_DEVTOOLS_PORT` to an unused port. The opt-in path adds one `remote-debugging-port` switch and binds its address to `127.0.0.1`. Use a fresh profile and close the app after the query. The CEF sandbox remains enabled.

### Local functionality fixtures

`fixtures/interactive.html` covers asynchronous DOM updates, `requestAnimationFrame`, CSS animation, canvas drawing, link cursor, pointer movement, selection, text editing, keyboard down/up event values, clipboard API, a website dropdown, and an 80-row long page with a visible scroll offset. Point the application at it with `VYOM_CEF_START_URL="file://$PWD/experiments/cef-rune-osr/fixtures/interactive.html"`. The checkpoint's app-level wheel check uses `python evidence/m0/uinput_pointer_keyboard.py scroll 0 1` with the pointer over the page; it records the Rune wheel callback and shows the fixture offset advancing. The `scroll-hi-res DX DY` injector option emits Linux high-resolution wheel events, but that device is not a physical touchpad and does not replace owner touchpad retesting. `fixtures/media.html` displays readiness, media error, time, video-frame and dropped-frame counters in its page and title. Run `fixtures/generate-media-fixture.sh [output.mp4]` for H.264/AAC or `fixtures/generate-webm-media-fixture.sh [output.webm]` for VP9/Opus. Use `?src=media-fixture-vp9-opus.webm` to select the WebM in the fixture page. Run `fixtures/generate-f08-media.sh [output-directory] [duration-seconds]` for the 1920×1080 30fps five-minute F08 fixture; outputs default outside the repository under `~/.cache/vyom-dev/f08/`.

To serve the media fixtures over loopback HTTP (which separates codec support from `file://` loading), run `python -m http.server 8765 --bind 127.0.0.1` from the repository root, then launch with `VYOM_CEF_START_URL="http://127.0.0.1:8765/experiments/cef-rune-osr/fixtures/media.html?src=media-fixture-vp9-opus.webm"`.

To isolate CEF's GPU video decoder from OSR presentation during media diagnosis, set `VYOM_CEF_SOFTWARE_VIDEO_DECODE=1`. This adds Chromium's `disable-accelerated-video-decode` switch only for a browser-process diagnostic run. It is unset by default and does not change the accelerated CEF rendering path.

The application-level stabilization findings, all 23 owner scenarios with distinct result attribution, reproducible build commands, post-change resource sample, media codec comparison, F08 no-play sample and owner retest checklist are in [the checkpoint report](../../evidence/m0/interactive-stabilization-report.md). VP9/Opus local playback reached 10.01 seconds with 300 total and 43 dropped frames; a PipeWire sink-monitor capture contained the generated 440 Hz audio signal. The pinned CEF runtime reports the tested H.264/MP4 and AAC/MP4 strings as unsupported, while VP9/WebM and Opus report `probably`; the H.264/AAC fixture then fails with `DEMUXER_ERROR_NO_SUPPORTED_STREAMS`. Upstream CEF describes H.264/AAC as disabled in default builds and requires `proprietary_codecs=true ffmpeg_branding=Chrome` to enable them ([CEF issue #3559](https://github.com/chromiumembedded/cef/issues/3559)); the exact flags for this downloaded bundle are not present in its metadata. See [codec capability evidence](../../evidence/m0/vyom-codec-capability-check.txt) and its [screenshot](../../evidence/m0/vyom-codec-capability-check.png). No hardware video decoder is claimed.

An unsigned YouTube Big Buck Bunny playback was retried with CEF-managed frame scheduling and with the existing software-video-decode diagnostic switch. Managed scheduling still reached YouTube's “Something went wrong” error while CEF imports continued. The software-decode run showed video at 0:42 once, then a repeat showed the error at 0:41; this does not establish a reliable playback fix or identify the site/network/media cause. Captures and raw runtime logs are linked from the [checkpoint report](../../evidence/m0/interactive-stabilization-report.md).

For web-content Ctrl+V, the app reads the native clipboard asynchronously through Rune and sends the resulting UTF-16 text to the focused CEF field. For Ctrl+C, CEF's `on_text_selection_changed` callback updates per-tab selected text and Rune writes the active tab's selection through `Tx::copy` to the native clipboard. Both directions passed local application checks: selected web text was read by `wl-paste`, then pasted into a Rune address field and a separate native Zenity entry. See the report for screenshots and runtime logs.

Ordinary notched wheel events use the established integer wheel API; non-notched input uses CEF 158 `WheelInputEvent` to preserve fractional deltas and gesture phases. Locked tests cover mapping. CEF requires desktop screen coordinates for this portable event, while Rune's current Wayland handler only provides page-local coordinates and no desktop origin. The adapter currently supplies window-relative approximations. The synthetic high-resolution injector was normalized by Wayland to a notched event, so precision touchpad smoothness remains unverified.

Printable punctuation and Unicode keyboard input are checked through the actual Rune window using `wtype`, then selected in the CEF page and read through Ctrl+C and the native clipboard. The regression was that ASCII punctuation code points such as `#` (35) were also sent as Windows virtual keys, colliding with navigation codes. CEF 158's portable `KeyboardInputEvent` now carries the Unicode DomKey and uses `cef_windows_key_code_from_dom_code_and_key` to derive a non-conflicting virtual key; distinct RAWKEYDOWN, CHAR and KEYUP events preserve input text and event phases. A locked unit test verifies the mapping, and the app-level fixture round-tripped `AZ09 !@#$%^&*()_+-={}[]:;<>.?/` and `é日本語🙂`. IME composition remains unverified. See [the input regression record](../../evidence/m0/vyom-input-punctuation-regression.txt).

### Reproduction

Build using the existing cache and pinned lockfile:

```sh
CEF_PATH="$HOME/.cache/vyom-dev/cef/cef_binary_158.0.6" \
CARGO_TARGET_DIR="$HOME/.cache/vyom-dev/target/vyom-rune-osr" \
CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 \
cargo check --locked --offline --manifest-path experiments/cef-rune-osr/Cargo.toml --bin rune_cef
```

Launch the normal diagnostic configuration (Rune remains native Wayland; CEF uses X11 Ozone):

```sh
VYOM_CEF_MODE=rune VYOM_CEF_OZONE_PLATFORM=x11 \
VYOM_CEF_PROFILE="$HOME/.cache/vyom-dev/profiles/cef-rune-interactive" \
CARGO_BUILD_JOBS=1 experiments/cef-rune-osr/run.sh
```

For the isolated DevTools query, use a different fresh profile and an unused loopback port, then run the protocol helper with the exact WebSocket URL printed by CEF:

```sh
VYOM_CEF_MODE=rune VYOM_CEF_OZONE_PLATFORM=x11 \
VYOM_CEF_PROFILE="$HOME/.cache/vyom-dev/profiles/cef-rune-systeminfo" \
VYOM_CEF_DEVTOOLS_PORT=19327 VYOM_CEF_AUTOCLOSE_SECS=65 \
CARGO_BUILD_JOBS=1 experiments/cef-rune-osr/run.sh

python evidence/m0/query-systeminfo.py \
  ws://127.0.0.1:19327/devtools/browser/<id> \
  evidence/m0/vyom-browser-systeminfo-processes.json
```

The captured [SystemInfo result](../../evidence/m0/vyom-browser-systeminfo-processes.json) lists four renderer host PIDs. The CEF callback still reports namespace-local PID 1 and cannot read its PID namespace; this query identifies renderer processes but does not map one callback to one host PID. Remote debugging was used only in the isolated diagnostic launch and is not enabled by default.

### Checkpoint evidence and limits

- The Rune window and real HTTPS pages are visible in [the initial screenshot](../../evidence/m0/vyom-browser-prototype-initial.png), [address navigation screenshot](../../evidence/m0/vyom-browser-address-navigation.png), [Tab 2 screenshot](../../evidence/m0/vyom-browser-tab2.png), and [form input screenshot](../../evidence/m0/vyom-browser-form-input.png). The bounded prototype lifecycle log is [here](../../evidence/m0/vyom-browser-prototype-final-runtime.log); it records native Wayland Rune operation, the 1251×1282 CEF content viewport in a 1267×1386 window, accelerated imports into `DeviceKey(0)`, queue completion, two `OnBeforeClose` notifications and GPU drain. The initial one-frame and later resized texture dimensions are distinguished in the log.
- `cargo check --locked --offline ... --bin rune_cef` and `git diff --check` passed. The pinned GPU import path and clean shutdown behavior remain intact.
- Hands-on checks with a temporary local uinput mouse and `wtype` verified URL field editing and HTTPS navigation to `example.org`, per-tab URL/history separation, Back, Forward, Reload, tab switching, and keyboard text in the HTTPBin HTML form. [Tab 2 capture](../../evidence/m0/vyom-browser-tab2.png) shows its independent page; [form capture](../../evidence/m0/vyom-browser-form-input.png) shows `Vyom-Input-Check` entered into the form field. The earlier [interaction log](../../evidence/m0/vyom-browser-interaction-runtime.log) and this checkpoint's [accelerated runtime log](../../evidence/m0/vyom-browser-interaction-validation-runtime.log) record the X11 Ozone CEF diagnostic configuration. One fresh-session input attempt did not accept typed characters after focus changed; the earlier successful interaction and form captures remain the positive evidence, and that focus regression needs retesting.
- Mouse hit testing is visible in the successful tab and form interaction captures. Scroll-wheel movement could not be confirmed: the follow-up long-page test did not establish that the wheel reached CEF. Viewport resizing and pixel coordinate mapping after the toolbar/content inset change also remain unverified in this checkpoint; the earlier tiled resize round-trip evidence above predates that change.
- The latest bounded run recorded a 2528×1386 logical window and 2528×1282 CEF viewport at scale 1.0, with accelerated DMA-BUF import into `DeviceKey(0)` and no CPU readback. Its 300-second timeout produced a clean shutdown in the earlier bounded log; this interaction-validation run ended during the automatic-close window and should not be used as a shutdown proof.
- This is not M0 completion. Native Wayland CEF allocator debugging and exact callback-to-host renderer attribution remain unresolved. X11 Ozone is an M0 diagnostic backend only; the Rune app stays native Wayland. Mandatory M0 gates and their acceptance criteria are unchanged.
