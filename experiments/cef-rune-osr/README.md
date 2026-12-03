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
- The sandboxed process snapshot is [cef-rune-processes.txt](../../evidence/m0/cef-rune-processes.txt). Chromium may pass `--no-zygote-sandbox` to its zygote launcher, which is not the application's global `--no-sandbox` switch. Neither example sets `--no-sandbox`; both explicitly set `Settings.no_sandbox = false`.
- **Standalone winit + accelerated CEF OSR: PASS.** The standalone experiment delivered 397 `OnAcceleratedPaint` callbacks for the animated local fixture. Every callback reported one BGRA plane, 640×360 coded/visible size, stride 2560, offset 0, Intel `i915` DMA-BUF fdinfo, and DRM modifier `0x0100000000000001`. All 397 imports copied into a winit-owned texture without an error; its compositor evidence identifies that window as `winit window`. Preserve this as separate upstream/importer evidence: [accelerated callback log](../../evidence/m0/cef-osr-accelerated-clean.log), [standalone winit screenshot](../../evidence/m0/cef-accelerated-ozone-x11-window.png), and [sandbox process status](../../evidence/m0/cef-accelerated-sandbox-processes.txt).

  Standalone lifecycle revalidation closes through CEF and logs `CEF_ON_BEFORE_CLOSE`, `CEF_BROWSER_REFERENCE_RELEASED`, and `CEF_SHUTDOWN_COMPLETE` in [shutdown evidence](../../evidence/m0/cef-standalone-shutdown.log). No remote-debugging switch is set.

- **Rune + accelerated CEF OSR: PASS on the isolated X11 Ozone CEF backend.** The actual Rune window is a native Wayland surface (`xwayland=false` in [Hyprland compositor evidence](../../evidence/m0/rune-cef-accelerated-compositor.json)). CEF callbacks are associated with the Rune executable in [runtime log](../../evidence/m0/rune-cef-accelerated.log): `RUNE_CEF_GPU_IMPORT_OK` records CEF modifier/dimensions and `RUNE_COMPOSITOR_FRAME_ENCODED` plus `RUNE_COMPOSITOR_QUEUE_COMPLETED` record Rune submission and completion. `RUNE_CEF_PUMP_SCHEDULED` confirms CEF’s demand callback wakes Rune’s message pump. The [screenshot](../../evidence/m0/rune-cef-accelerated-screen.png) shows the animated local CEF fixture drawn in the Rune window. [A second bounded launch](../../evidence/m0/rune-cef-accelerated-repeat.log) also completed close acknowledgment, reference release, and GPU drain.

  The CEF DMA-BUF is copied synchronously into a Rune-device-owned texture by pinned cef-rs `SharedTextureHandle::import_texture`; the importer waits for the GPU copy before returning from `OnAcceleratedPaint`. Rune's compositor samples that owned texture. The accelerated code contains no framebuffer `OnPaint`, CPU readback, or retained CEF-owned FD. CEF's frame return and buffer reuse therefore occur only after the owned copy completes. Evidence lines report `gpu_copy_waited_before_callback_return=true cpu_readback=false`.

  CEF's [renderer callbacks](../../evidence/m0/rune-cef-accelerated.log) report three renderer processes in their PID namespaces. The [saved host-side sandbox result](../../evidence/m0/rune-cef-sandbox-processes.txt) correlates those callback namespace IDs with live process descendants reporting `NoNewPrivs=1` and `Seccomp=2`; this is renderer sandbox evidence, not a claim that the browser process itself is sandboxed. CEF remains configured with `Settings.no_sandbox=false` and no `--no-sandbox` switch. The same snapshot verifies remote debugging switches are absent. Browser close acknowledgment, browser-reference release and Rune GPU queue drain all completed on repeated bounded launches. Actual process-tree PSS, aggregate CPU and host memory pressure are recorded in [raw CSV](../../evidence/m0/rune-cef-process-usage.csv): 10 processes, approximately 484–489 MiB PSS and 44–56% of one CPU core during the 20-second animated-fixture sample; host `MemAvailable` was approximately 3.16–3.28 GiB.

  Rune's pinned `NativeSurface.push_dmabuf` importer [accepts only linear ARGB8888 modifier 0](https://github.com/anomalyco/rune/blob/db60aabee07a81cf388500394b7ba930c1611ea2/crates/rune-media/src/native_surface/linux.rs), while CEF returns tiled modifier `0x0100000000000001`. Rune's NativeSurface completion path also does not provide a callback-lifetime guarantee for retaining CEF buffers. This prototype therefore uses `Frame::gpu_handle()` and the same renderer device for an owned GPU copy and compositor sampling; it does not forward a duplicated CEF FD into `push_dmabuf`. See the pinned [Rune frame/compositor API](https://github.com/anomalyco/rune/blob/db60aabee07a81cf388500394b7ba930c1611ea2/crates/rune-media/src/native_surface/mod.rs) and cef-rs [DMA-BUF import](https://github.com/tauri-apps/cef-rs/blob/32107920c9e9a4ffcd30a8a9bd7243f40d875122/cef/src/osr_texture_import/dmabuf.rs) / [Vulkan copy path](https://github.com/tauri-apps/cef-rs/blob/32107920c9e9a4ffcd30a8a9bd7243f40d875122/cef/src/osr_texture_import/vulkan.rs).

- **CEF native-Wayland accelerated OSR: FAIL before first paint.** This remains unresolved: repeated runs, including a CEF-fixed 640×360 viewport, show `Unable to allocate frame for first frame capture: OOM?`; no accelerated callback arrives. Forcing ANGLE's Vulkan backend has the same result. The Rune window remains native Wayland during the X11 Ozone CEF integration experiment; X11 is not the production backend.

  Further alternatives were tested without changing the Rune window backend. `VYOM_CEF_ANGLE_BACKEND=vulkan` still logs the first-frame allocator error ([log](../../evidence/m0/cef-osr-accelerated-angle-vulkan.log)). `VYOM_CEF_GL_BACKEND=egl` is rejected by this CEF build's GL implementation allowlist before GPU initialization ([log](../../evidence/m0/cef-osr-accelerated-egl.log)). Expanded `vmodule` logging still produced no lower-level shared-image failure reason ([log](../../evidence/m0/cef-osr-accelerated-gpu-diag.log)).

  Chromium's [first-frame capturer](https://github.com/chromium/chromium/blob/158.0.8127.89/components/viz/service/frame_sinks/video_capture/frame_sink_video_capturer_impl.cc#L919-L941) reserves from an 11-frame pool; it does not fail due to the pool being full on the first callback. The [native shared-image frame allocator](https://chromium.googlesource.com/chromium/src/+/refs/branch-heads/8127/media/gfx/renderable_mappable_shared_image_video_frame_pool.cc#L207-L269) requests a Linux scanout buffer and returns null when `CreateSharedImage` fails. CEF's [GPU-memory-buffer context](https://chromium.googlesource.com/chromium/src/+/refs/branch-heads/8127/components/viz/service/frame_sinks/gmb_video_frame_pool_context_provider_impl.cc) forces native GMB handles. The remaining uncertainty is why this Ozone Wayland path cannot create that shared image even though its ANGLE/EGL and basic GBM capabilities are present. No CEF/Chromium source was modified or rebuilt.

The native Wayland CEF allocation failure, CPU Rune sample, and standalone winit diagnostic remain separately reported. No M0 acceptance criterion is changed by this implementation checkpoint; this experiment does not claim full M0 completion or production browser readiness.

The small Rune prototype is an intermediate M0 experiment, not the production browser interface. No M0 acceptance criterion is changed or claimed complete here.
