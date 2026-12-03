# Product requirements

Status: proposed foundation, 2026-12-03.

## Vision
Lightweight, visually faithful Search-inspired daily-driver browser for Linux. Primary environment: CachyOS/Hyprland, including 2K external displays. Native GPU-rendered application chrome, not Electron or HTML UI.

| ID | Required capability | Acceptance |
|---|---|---|
| P01 | Navigation, address/search, history, downloads | Back/forward/reload, URL resolution, download progress/cancel and history on real sites |
| P02 | Vertical/horizontal tabs, pins, groups | Create, close, reorder, move and restore via keyboard/pointer |
| P03 | Spaces and profiles | Organize tabs; isolated cookie/storage; private session leaves no ordinary history |
| P04 | Split view | Two live pages with independent input/focus/resize |
| P05 | Command palette, shortcuts | Keyboard navigation and configurable bindings |
| P06 | Lazy loading and automatic sleeping | Measurable reclamation, safe eligibility, restore on selection |
| P07 | Session recovery | Restore windows/spaces/tab metadata after exit/crash without eager load |
| P08 | Native ad/tracker blocking, per-site CSS, element hiding | Deterministic fixtures and explicit controls |
| P09 | Browser extensions | Useful tested subset of Chrome or Firefox extensions, whichever feasible; permissions, management, persistence, action UI |
| P10 | Design, motion, themes | Source/public-reference fidelity; light/dark and custom themes including Tokyo Night |
| P11 | Privacy/security | Sandbox, isolation, permissions, TLS, engine updates; no telemetry or mandatory account |
| P12 | Platform/accessibility | Native Wayland, scaling, IME, clipboard, keyboard focus, screen reader path and fullscreen |

## Conditional
DRM via legitimate CDM and codecs, using authorized playback. Service-specific results; optional rather than mandatory absent an explicit owner decision. No circumvention or unauthorized redistribution.

## Excluded
AI integration, cloud/iCloud sync, built-in password manager, picture-in-picture, mandatory accounts, telemetry. External password-manager extensions allowed. Linux only initially.

## Sleeping policy
Proposed defaults: 15-minute inactivity; configurable 5/15/30/60 minutes, memory-pressure trigger, site exceptions and manual controls. Protect visible/split tabs, media, capture, active downloads and detectable unsaved work; conservative when detection uncertain. Restore URL/history/scroll where supported; disclose reload and possible loss of arbitrary JS/form state.

## Success
Functional and secure daily driver, measured total process memory and responsiveness versus Zen under identical workloads. Targets in M0 are provisional. No claims of universal extensions or exact macOS parity.
