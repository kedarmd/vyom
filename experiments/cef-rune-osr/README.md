# CEF OSR prototype base

Pinned dependencies: Rune `db60aabee07a81cf388500394b7ba930c1611ea2`, cef-rs `32107920c9e9a4ffcd30a8a9bd7243f40d875122`, CEF 158.0.6 (`g23f1736`, Chromium 158.0.8127.89). CEF's Linux implementation is in the matching source checkout at `tests/shared/browser/osr_renderer_gl_linux.cc`; it validates DMA-BUF planes, imports EGL images, then copies into an application-owned texture before callback return.

Use the persistent cache at `~/.cache/vyom-dev/{sources,cef,target,profiles,logs}`. The repository Cargo config limits builds to two jobs and places artifacts in the cache. Run resource-heavy commands at lower priority with `nice -n 10 ionice -c2 -n7`. Set `CEF_PATH=$HOME/.cache/vyom-dev/cef/cef_binary_158.0.6`. Reduce jobs to one if memory pressure remains high. Do not use `no-sandbox`.

This checked-in example currently mirrors cef-rs's upstream OSR renderer and is not yet a Rune-integrated or runtime-validated Vyom application.

## Runtime evidence (2026-12-03)

- CPU diagnostic build: PASS. Command: `CEF_PATH="$HOME/.cache/vyom-dev/cef/cef_binary_158.0.6" CARGO_TARGET_DIR="$HOME/.cache/vyom-dev/target/vyom-osr" cargo build --manifest-path experiments/cef-rune-osr/Cargo.toml --no-default-features`.
- CPU OSR launch: PASS for `OnPaint`; log reports `CEF_CPU_PAINT type=PaintElementType(PET_VIEW) size=1267x688`. Captured the live Wayland desktop at `evidence/m0/cef-osr-cpu-paint.png`; local fixture text is visible in the OSR window. Runtime log: `evidence/m0/cef-osr-cpu.log`.
- Accelerated launch: FAIL to produce visible frame or callback. The window remained black; no `CEF_ACCELERATED_PAINT` line appeared. CEF logged `Unable to allocate frame for first frame capture: OOM?`. Sandbox remains enabled, and the sample's TLS/security bypass flags have been removed. Screenshot: `evidence/m0/cef-osr-accelerated-attempt.png`.

This verifies CEF CPU-painted content in a Wayland-hosted OSR sample, not Rune integration or accelerated rendering. The M0 GPU gate is still unpassed.

Run CPU diagnostics with `VYOM_CEF_MODE=cpu experiments/cef-rune-osr/run.sh`; accelerated mode is the default. Runtime logs are kept in the host cache, not committed.
