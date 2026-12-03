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

On this machine, CEF's native Wayland Ozone backend does not allocate its first accelerated frame. The successful GPU-import diagnostic keeps the Rune window on native Wayland and selects X11/XWayland only for CEF's offscreen GPU backend:

```sh
VYOM_CEF_VIEW_SIZE=640x360 VYOM_CEF_OZONE_PLATFORM=x11 \
  VYOM_CEF_MODE=accelerated experiments/cef-rune-osr/run.sh
```

The `VYOM_CEF_GL_BACKEND` and `VYOM_CEF_ANGLE_BACKEND` switches are diagnostic controls. Do not set the GL switch to `egl` on this CEF build: Chromium rejects that implementation and restarts its GPU process. The ANGLE `vulkan` selection is accepted but does not fix the native-Wayland allocation failure.

Each mode defaults to its own profile (`profiles/cef-cpu`, `profiles/cef-accelerated`, or `profiles/cef-rune`); set `VYOM_CEF_PROFILE` to override. Logs remain in the cache. The checked-in fixtures are local `data:` documents; no personal browser profile or credentials are used. Both examples set `Settings.no_sandbox = false`; neither uses TLS-bypass or sandbox-disabling switches.

## Runtime results (2026-12-03, CachyOS/Hyprland Wayland)

- **CEF CPU OSR: PASS.** The standalone winit sample launched CEF with sandboxing enabled and produced a `PET_VIEW` callback at `1267x1386`. The fixture is visible in [cef-osr-cpu-window.png](../../evidence/m0/cef-osr-cpu-window.png); the callback log is [cef-osr-cpu.log](../../evidence/m0/cef-osr-cpu.log).
- **Rune + CEF CPU OSR: PASS.** CEF subprocess dispatch and initialization run before Rune starts, on the process main thread. Rune's frame poll sends CEF external begin frames and pumps CEF. `OnPaint` copies the CEF-owned BGRA bytes before returning, then pushes the owned frame into Rune `NativeSurface`. Runtime reported `PET_VIEW`, `1280x720`, BGRA; [cef-rune-window.png](../../evidence/m0/cef-rune-window.png) shows the actual local CEF page, and [cef-rune-cpu.log](../../evidence/m0/cef-rune-cpu.log) records the callback and selected Rune Vulkan device. Rune's `on_close` hook stops and joins the waker, clears the surface waker, closes CEF, and pumps until `OnBeforeClose` before calling `shutdown()`; that close was exercised and logged.
- The sandboxed process snapshot is [cef-rune-processes.txt](../../evidence/m0/cef-rune-processes.txt). Chromium may pass `--no-zygote-sandbox` to its zygote launcher, which is not the application's global `--no-sandbox` switch. Neither example sets `--no-sandbox`; both explicitly set `Settings.no_sandbox = false`.
- **CEF native-Wayland accelerated OSR: FAIL before first paint.** Repeated runs, including a CEF-fixed 640×360 viewport, show `Unable to allocate frame for first frame capture: OOM?`; no accelerated callback arrives. Forcing ANGLE's Vulkan backend has the same result. CEF's `SystemInfo.getInfo` reports GPU compositing enabled on Intel ANGLE and EGL DMA-BUF import plus modifier extensions, and a local GBM probe successfully allocates 640×360 ARGB scanout buffers from both the render and primary nodes. These checks rule out an absent GPU, absent EGL import extensions, or basic GBM scanout allocation, but do not explain why CEF's Wayland GPU service fails to create the shared image. See [native-Wayland failure log](../../evidence/m0/cef-osr-accelerated-diagnostics.log), [GPU capabilities](../../evidence/m0/cef-gpu-stack.txt), [GBM probe source](../../evidence/m0/gbm-scanout-probe.c) and [GBM probe output](../../evidence/m0/gbm-scanout-probe.log).

  Further alternatives were tested without changing the Rune window backend. `VYOM_CEF_ANGLE_BACKEND=vulkan` still logs the first-frame allocator error ([log](../../evidence/m0/cef-osr-accelerated-angle-vulkan.log)). `VYOM_CEF_GL_BACKEND=egl` is rejected by this CEF build's GL implementation allowlist before GPU initialization ([log](../../evidence/m0/cef-osr-accelerated-egl.log)). Expanded `vmodule` logging still produced no lower-level shared-image failure reason ([log](../../evidence/m0/cef-osr-accelerated-gpu-diag.log)).

- **Accelerated OSR with X11 Ozone inside a native-Wayland Rune window: PASS.** This is a diagnostic platform workaround; the Rune/Winit surface remains Wayland under Hyprland. CEF's X11/XWayland Ozone backend delivered 397 `OnAcceleratedPaint` callbacks for the animated local fixture. Every callback reported one BGRA plane, 640×360 coded/visible size, stride 2560, offset 0, Intel `i915` DMA-BUF fdinfo, and DRM modifier `0x0100000000000001`. All 397 imports completed without an error and returned an application-owned texture; the screenshot shows the animated frame counter advancing inside the Rune window. See [accelerated callback log](../../evidence/m0/cef-osr-accelerated-clean.log), [Rune window screenshot](../../evidence/m0/cef-accelerated-ozone-x11-window.png), and [sandbox process status](../../evidence/m0/cef-accelerated-sandbox-processes.txt).

  Hyprland reports `xwayland=false` for the Rune window while the runtime environment has `XDG_SESSION_TYPE=wayland`; this verifies that only CEF's offscreen GPU backend uses XWayland in this diagnostic ([window protocol evidence](../../evidence/m0/cef-accelerated-rune-wayland-window.txt)).

  Chromium's [first-frame capturer](https://github.com/chromium/chromium/blob/158.0.8127.89/components/viz/service/frame_sinks/video_capture/frame_sink_video_capturer_impl.cc#L919-L941) reserves from an 11-frame pool; it does not fail due to the pool being full on the first callback. The [native shared-image frame allocator](https://chromium.googlesource.com/chromium/src/+/refs/branch-heads/8127/media/gfx/renderable_mappable_shared_image_video_frame_pool.cc#L207-L269) requests a Linux scanout buffer and returns null when `CreateSharedImage` fails. CEF's [GPU-memory-buffer context](https://chromium.googlesource.com/chromium/src/+/refs/branch-heads/8127/components/viz/service/frame_sinks/gmb_video_frame_pool_context_provider_impl.cc) forces native GMB handles. The remaining uncertainty is why this Ozone Wayland path cannot create that shared image even though its ANGLE/EGL and basic GBM capabilities are present. No CEF/Chromium source was modified or rebuilt.

The successful X11-Ozone import uses the pinned cef-rs [DMA-BUF importer](https://github.com/tauri-apps/cef-rs/blob/32107920c9e9a4ffcd30a8a9bd7243f40d875122/cef/src/osr_texture_import/dmabuf.rs) and [Vulkan copy path](https://github.com/tauri-apps/cef-rs/blob/32107920c9e9a4ffcd30a8a9bd7243f40d875122/cef/src/osr_texture_import/vulkan.rs). The importer validates each fd with `fstat`, imports the DMA-BUF and modifier as an external Vulkan image, transitions ownership from CEF's external queue family, copies GPU-to-GPU into a Vyom-owned texture, transitions ownership back, submits the commands and waits for that submission before returning from the callback. Runtime `CEF_DMA_BUF_IMPORT_OK` is emitted only after this call returns, and the Rune render pass samples the owned texture. No CPU frame readback is used. `Settings.no_sandbox=false`, the runtime log records Chromium sandbox initialization, and the captured child-process status includes `NoNewPrivs=1` with `Seccomp=2`; no global `--no-sandbox` switch is present.

This proves the Linux accelerated CEF-to-Rune DMA-BUF copy path works on the host and displays actual browser content in Rune without CPU readback. Native Wayland CEF Ozone accelerated allocation remains unresolved; the X11 Ozone result does not prove that backend works or pass the native-Wayland subcase. A viable immediate experiment fallback is CEF X11 Ozone inside Rune's Wayland window. Continuing with native Wayland requires isolating the Ozone shared-image creation failure or evaluating a matching prebuilt CEF/driver combination; do not silently make X11 the production backend.

The small Rune prototype is an intermediate M0 experiment, not the production browser interface. No M0 acceptance criterion is changed or claimed complete here.
