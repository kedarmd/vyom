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

For a focused accelerated-frame allocator diagnostic, set
`VYOM_CEF_DIAGNOSTICS=1`. To request an OSR size independently of the
compositor's window geometry, set `VYOM_CEF_VIEW_SIZE=640x360`:

```sh
VYOM_CEF_DIAGNOSTICS=1 VYOM_CEF_VIEW_SIZE=640x360 \
  VYOM_CEF_MODE=accelerated experiments/cef-rune-osr/run.sh
```

Each mode defaults to its own profile (`profiles/cef-cpu`, `profiles/cef-accelerated`, or `profiles/cef-rune`); set `VYOM_CEF_PROFILE` to override. Logs remain in the cache. The checked-in fixtures are local `data:` documents; no personal browser profile or credentials are used. Both examples set `Settings.no_sandbox = false`; neither uses TLS-bypass or sandbox-disabling switches.

## Runtime results (2026-12-03, CachyOS/Hyprland Wayland)

- **CEF CPU OSR: PASS.** The standalone winit sample launched CEF with sandboxing enabled and produced a `PET_VIEW` callback at `1267x1386`. The fixture is visible in [cef-osr-cpu-window.png](../../evidence/m0/cef-osr-cpu-window.png); the callback log is [cef-osr-cpu.log](../../evidence/m0/cef-osr-cpu.log).
- **Rune + CEF CPU OSR: PASS.** CEF subprocess dispatch and initialization run before Rune starts, on the process main thread. Rune's frame poll sends CEF external begin frames and pumps CEF. `OnPaint` copies the CEF-owned BGRA bytes before returning, then pushes the owned frame into Rune `NativeSurface`. Runtime reported `PET_VIEW`, `1280x720`, BGRA; [cef-rune-window.png](../../evidence/m0/cef-rune-window.png) shows the actual local CEF page, and [cef-rune-cpu.log](../../evidence/m0/cef-rune-cpu.log) records the callback and selected Rune Vulkan device. Rune's `on_close` hook stops and joins the waker, clears the surface waker, closes CEF, and pumps until `OnBeforeClose` before calling `shutdown()`; that close was exercised and logged.
- The sandboxed process snapshot is [cef-rune-processes.txt](../../evidence/m0/cef-rune-processes.txt). Chromium may pass `--no-zygote-sandbox` to its zygote launcher, which is not the application's global `--no-sandbox` switch. Neither example sets `--no-sandbox`; both explicitly set `Settings.no_sandbox = false`.
- **Linux accelerated OSR: FAIL to deliver a callback on this host.** Three launches of the default accelerated mode created the sandboxed CEF process tree and selected the Intel Vulkan GPU, but displayed a black window and logged `Unable to allocate frame for first frame capture: OOM?`. No `OnAcceleratedPaint` callback occurred, so no DMA-BUF metadata or FDs were returned for inspection. A 640×360 client size was also requested, but Hyprland tiled the window at 1267×1386; that attempt did not test a smaller delivered viewport. See [cef-accelerated-window.png](../../evidence/m0/cef-accelerated-window.png), [cef-osr-accelerated-retry.log](../../evidence/m0/cef-osr-accelerated-retry.log) and [cef-osr-accelerated-small.log](../../evidence/m0/cef-osr-accelerated-small.log). Earlier failure evidence is also retained in `evidence/m0/cef-osr-accelerated-window.png` and `cef-osr-accelerated.log`.

- **Focused allocator diagnostic: FAIL before first paint.** The prototype was rebuilt with diagnostics enabled and launched sandboxed on the active Hyprland Wayland session. The log records `CEF_OSR_VIEW_REQUEST size=640x360 fixed=true`, then Chromium's `Unable to allocate frame for first frame capture: OOM?`; the screenshot is black. The request is fixed at 640×360 inside CEF even though Hyprland tiles the native window to 1267×1386. No `OnPaint` or `OnAcceleratedPaint` event followed, and no DMA-BUF metadata was available. See [cef-osr-accelerated-diagnostics.log](../../evidence/m0/cef-osr-accelerated-diagnostics.log) and [cef-accelerated-diagnostics-window.png](../../evidence/m0/cef-accelerated-diagnostics-window.png). Focused Chromium `vmodule` logging did not expose a lower-level allocation error.

  Chromium 158.0.8127.89's [video capturer first-frame path](https://github.com/chromium/chromium/blob/158.0.8127.89/components/viz/service/frame_sinks/video_capture/frame_sink_video_capturer_impl.cc#L919-L941) calls `frame_pool_->ReserveVideoFrame(...)` and emits this OOM message when the returned frame is null. CEF's matching [Linux OSR consumer](https://github.com/chromiumembedded/cef/blob/23f1736/libcef/browser/osr/video_consumer_osr.cc) requests the native-handle shared-image path; Chromium's [mappable shared-image pool](https://github.com/chromium/chromium/blob/158.0.8127.89/components/viz/service/frame_sinks/video_capture/mappable_shared_image_video_frame_pool.cc#L31-L49) returns null either at capacity or when `MaybeCreateVideoFrame` fails. This narrows the failure to first-frame pool allocation but does not establish why the GPU-backed frame cannot be created on this host. The diagnostic switches and smaller requested view did not resolve it. No sandbox, TLS or GPU-safety setting was relaxed.

The successful Rune screenshot proves actual CEF content in a Rune Wayland window using the CPU diagnostic path. It does **not** pass the M0 GPU integration gate. The accelerated failure is reproducible runtime evidence, not evidence that Linux DMA-BUF support is absent: upstream CEF includes Linux DMA-BUF delivery and EGL import, and this host exposes the needed EGL extensions. The next GPU investigation should determine why CEF's first video-capture frame allocation fails before the accelerated callback.

The small Rune prototype is an intermediate M0 experiment, not the production browser interface. No M0 acceptance criterion is changed or claimed complete here.
