# Native Wayland CEF Ozone allocation investigation

Date: 2026-12-03. CEF distribution: 158.0.6 (Chromium 158.0.8127.89, CEF revision `23f1736`), supplied by pinned cef-rs `32107920c9e9a4ffcd30a8a9bd7243f40d875122`. Rune is pinned to `db60aabee07a81cf388500394b7ba930c1611ea2`.

## Runtime outcome

The native Wayland Ozone backend still fails before its first accelerated callback. A Rune window remains a native Wayland surface and the same binary succeeds with `VYOM_CEF_OZONE_PLATFORM=x11`; the X11 value selects only CEF's isolated Ozone backend and is not approved as the production window backend.

Reproduction:

```sh
VYOM_CEF_MODE=rune \
VYOM_CEF_OZONE_PLATFORM=wayland \
VYOM_CEF_AUTOCLOSE_SECS=22 \
VYOM_CEF_PROFILE="$HOME/.cache/vyom-dev/profiles/cef-rune-wayland-allocator-1" \
CARGO_BUILD_JOBS=1 experiments/cef-rune-osr/run.sh
```

Captured output: [`rune-cef-native-wayland-allocator.log`](rune-cef-native-wayland-allocator.log). The first-frame capturer reports `Unable to allocate frame for first frame capture: OOM?`; there are no `RUNE_CEF_GPU_IMPORT_OK` callbacks and close, CEF reference release, and GPU drain all finish. This run used the Rune-derived physical viewport (1267×1386 at scale 1), in addition to prior fixed 640×360 and ANGLE/Vulkan failures.

## Pinned Chromium allocation path

- The capturer treats an empty first frame as fatal after `ReserveVideoFrame` fails: [`frame_sink_video_capturer_impl.cc`](https://chromium.googlesource.com/chromium/src/+/refs/branch-heads/8127/components/viz/service/frame_sinks/video_capture/frame_sink_video_capturer_impl.cc#L919-L941).
- The Linux mappable shared-image frame pool uses `BufferUsage::SCANOUT` when CPU access is not required, and adds shared-image GLES2, raster, display and optional scanout usages. It passes the derived format/size/usage into `CreateSharedImage`: [`renderable_mappable_shared_image_video_frame_pool.cc`](https://chromium.googlesource.com/chromium/src/+/refs/branch-heads/8127/media/gfx/renderable_mappable_shared_image_video_frame_pool.cc#L198-L269).
- The CEF/Viz pool context eagerly creates native GMB handles for those shared images: [`gmb_video_frame_pool_context_provider_impl.cc`](https://chromium.googlesource.com/chromium/src/+/refs/branch-heads/8127/components/viz/service/frame_sinks/gmb_video_frame_pool_context_provider_impl.cc#L55-L112).
- Wayland's `CreateNativePixmap` requires a GBM device and a format accepted by `CanCreateBufferForFormat`, converts Chromium buffer usage to GBM flags, then `GbmPixmapWayland::InitializeBuffer` tries compositor-advertised modifiers first. It may retry implicit allocation only when the compositor advertised `DRM_FORMAT_MOD_INVALID`: [`wayland_surface_factory.cc`](https://chromium.googlesource.com/chromium/src/+/refs/branch-heads/8127/ui/ozone/platform/wayland/gpu/wayland_surface_factory.cc#L255-L280), [`gbm_pixmap_wayland.cc`](https://chromium.googlesource.com/chromium/src/+/refs/branch-heads/8127/ui/ozone/platform/wayland/gpu/gbm_pixmap_wayland.cc#L45-L110).
- The Wayland buffer manager receives the platform-selected DRM render-node path before GPU sandboxing, opens that node and creates its GBM device from the fd: [`wayland_buffer_manager_gpu.cc`](https://chromium.googlesource.com/chromium/src/+/refs/branch-heads/8127/ui/ozone/platform/wayland/gpu/wayland_buffer_manager_gpu.cc#L449-L485).
- X11's `X11SurfaceFactory` delegates to `GBMSupportX11::CreateBuffer`. That path obtains an authenticated DRI3 device fd from the X server and calls ordinary `GbmDevice::CreateBuffer` with usage-derived flags; it pre-probes format/usage pairs using 2×2 allocations. It does not use Wayland's compositor modifier-feedback list: [`x11_surface_factory.cc`](https://chromium.googlesource.com/chromium/src/+/refs/branch-heads/8127/ui/ozone/platform/x11/x11_surface_factory.cc#L215-L241), [`gbm_support_x11.cc`](https://chromium.googlesource.com/chromium/src/+/refs/branch-heads/8127/ui/gfx/linux/gbm_support_x11.cc#L33-L146).

## Host capability experiments

`wayland-info` reports dmabuf protocol version 5, main and tranche device `/dev/dri/card1` or `/dev/dri/renderD128`, and AR24 feedback for LINEAR, Intel X/Y tiled, Intel CCS and INVALID modifiers. See [`wayland-dmabuf-ar24.txt`](wayland-dmabuf-ar24.txt).

The prebuilt CEF process arguments on native Wayland include `--render-node-override=/dev/dri/renderD128`. The same device is the compositor feedback target. The local probe [`gbm-wayland-modifier-probe.c`](gbm-wayland-modifier-probe.c) calls `gbm_bo_create_with_modifiers2` directly for AR24 using scanout+rendering flags. It can be rebuilt and run with:

```sh
cc -O2 evidence/m0/gbm-wayland-modifier-probe.c -o /tmp/gbm-wayland-modifier-probe $(pkg-config --cflags --libs gbm)
/tmp/gbm-wayland-modifier-probe
```

On both `/dev/dri/renderD128` and `/dev/dri/card1`, it successfully allocates each compositor-advertised explicit modifier at 640×360, 960×600, and 1267×1386, including the `0x0100000000000001` Intel X tiled modifier returned by CEF on the X11 path. Results: [`gbm-wayland-modifier-probe.log`](gbm-wayland-modifier-probe.log).

These experiments rule out missing AR24 feedback, a basic GBM format rejection, the tested explicit modifier tuples, the tested sizes, and a missing/incorrectly selected render node as sufficient explanations. They do not reproduce Chromium's full SharedImageFactory capabilities and usage validation, Wayland's modifier filtering, or asynchronous Wayland buffer allocation, so they do **not** prove the complete Chromium allocation path works.

CEF's component logging build did not emit a `Cannot create bo...` diagnostic for this failure, and the release prebuilt does not expose the internal `DLOG` details used by some allocator branches. The error is therefore narrowed to Chromium's complete Wayland SharedImage/native-pixmap path, but its exact failing predicate remains unknown. No system graphics setting was changed; no Chromium/CEF source was built or patched.

## Disposition

**Native Wayland gate: FAIL / unresolved blocker.** The identical CEF 158.0.6 distribution succeeds through X11 Ozone inside the actual native Wayland Rune window, while native Wayland Ozone fails before frame delivery. Revalidated on the dynamic 1267×1386 CEF viewport in [`rune-cef-native-wayland-final.log`](rune-cef-native-wayland-final.log), with process usage in [`rune-cef-native-wayland-final-usage.csv`](rune-cef-native-wayland-final-usage.csv). The independent direct GBM probes pass, so there is not enough evidence to attribute the issue to a particular Chromium regression or to justify switching CEF revisions. Do not infer native Wayland support from the X11 diagnostic path. Viable next experiments for an owner decision are an instrumented Chromium/CEF debug build that logs the exact SharedImageFactory rejection (large compile, deferred) or a minimal upstream-repro issue carrying this prebuilt/runtime/source evidence. The M0 production requirement remains unchanged.
