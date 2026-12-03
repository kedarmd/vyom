# Architecture

Status: proposed; M0 validates before production.

    Rune UI (Rust, wgpu, Wayland)
      ↕ commands / state / events
    Browser core (tabs, spaces, profiles, lifecycle)
      ↕ narrow engine adapter
    CEF via cef-rs (conditional; isolated renderers)
      ↕ frames / input / popups / accessibility
    Rune compositor (GPU import candidate)

Rune owns UI and app state. Engine owns untrusted content and rendering. CEF request contexts are candidate profile boundaries. Avoid premature general engine abstractions; derive adapter from evidence.

## Adapter
Page creation/destruction, navigation/history, resize/device scale, pointer/wheel/key/IME, clipboard, drag/drop, popups, cursor, fullscreen, downloads, permissions, crashes, snapshots, extension actions and frame delivery. Explicit thread affinity, shutdown and event ordering; bounded queues, no UI blocking.

## Rendering
Rune Pixels accepts dynamic buffers; NativeSurface imports Linux DMA-BUF video frames. Neither proves browser integration. CPU paint diagnostic only; investigate CEF accelerated paint and compatible DMA-BUF import, formats/modifiers, synchronization, lifetime, damage, color and device loss. At 2560×1440 RGBA 60fps one full copy is ~844 MiB/s. Verify native Wayland rather than environment variables. Validate live input, popup clipping and accessibility.

## State
Proposed SQLite/rusqlite, Serde, TOML; XDG config/data/cache/state. Engine owns cookies/cache; app owns tab/space metadata, history and preferences. Versioned migrations, atomic checkpoints, bounded logs, no passwords in app database. Private sessions ephemeral. Verify separate profile storage, cookies, cache and extensions. No automatic personal-profile import.

Tab states: unloaded → active → background → sleeping → active; explicit crash/error. Visible pages protected; persist metadata and supported navigation state before release, test actual process memory reclamation.

## Security
Sandbox mandatory; certificate errors fail closed; origin and permission checks; no unrestricted IPC/JS bridge; safe download paths, external scheme prompt, extension least privilege. Document patch cadence and dependency audit. MIT covers project-owned code only; review engine/codecs/CDM distribution obligations and preserve notices for reused Search code.

## Alternatives
CEF preferred for compatibility and offscreen rendering; integration, extension UI and DRM unverified. WPE WebKit fallback requires P09 or scope renegotiation. WebKitGTK/Qt comparison only; changing Rune requires owner-approved ADR. Servo not selected for current compatibility goals.

## References
[Rune docs](https://github.com/anomalyco/rune/blob/dev/crates/rune/README.md), [CEF](https://github.com/chromiumembedded/cef), [cef-rs](https://github.com/tauri-apps/cef-rs), [WPE](https://wpewebkit.org/), [Search source](https://github.com/driceroland/Search). Pin revisions in M0/M1.
