# M0 — technical feasibility

Status: in progress. The Rune + accelerated CEF feasibility prototype is running on CachyOS/Hyprland. The interactive stabilization checkpoint is documented in [the checkpoint report](../../evidence/m0/interactive-stabilization-report.md); it does not close M0 gates or authorize a milestone transition. Goal: prove or falsify Rune + CEF on actual CachyOS/Hyprland before building the product. Use a disposable experiment branch and test profile; do not promote prototype code by default.

## Setup
Record OS/kernel/compositor, GPU/driver, resolution/scale, Rust toolchain, Rune commit and matching patches, cef-rs/CEF/Chromium version, sandbox configuration, build/runtime commands. Verify Craft Anything CLI/MCP and source-aware workflow separately; no original Mac runtime available. Pin versions; avoid unsafe system-wide changes. Use synthetic test pages and isolated profiles.

## Gates
| ID | Test | Proposed measurable exit criterion |
|---|---|---|
| F01 | Build and launch | Reproducible release build; actual live HTTPS and local fixtures inside Rune window |
| F02 | Wayland | Native Wayland verified by protocol/compositor evidence; resize, scale, fullscreen, dual display |
| F03 | Rendering | Prove GPU-backed frame import and synchronization; report copy path, modifiers, latency and GPU/CPU usage; CPU-copy diagnostic is not a pass |
| F04 | Input | Mouse, wheel, keyboard, IME, focus, text selection, clipboard, cursor, popup/menu and drag/drop; no coordinate errors at tested scales |
| F05 | Security | Renderer sandbox and process isolation verified, invalid TLS rejected, permission denial honored; no insecure launch flags |
| F06 | Pages/profiles | Two independently interactive split surfaces, isolated cookies/storage, clean close/crash recovery |
| F07 | Sleep | 20 loaded fixture/site tabs, 19 eligible sleeping; restore active page metadata/history/scroll where supported; report protected work/media and state loss |
| F08 | Media | 1080p video 5 min with dropped frames, CPU/GPU and decode path measured; proposed <1% drops under stable conditions |
| F09 | Extensions | Real packaged/unpacked installation where supported, action/popup, permissions, storage and removal; test representative extensions Bitwarden, Dark Reader, React DevTools, SponsorBlock with dummy accounts/data only |
| F10 | Performance | Compare Zen on same machine, URLs, profile state, window size and workload; 3+ runs, median/range; total PSS or explicitly documented alternative, cold start, idle, 20 tabs, sleeping and wake, frame timing |
| F11 | Optional DRM | Legitimately available CDM/codecs; authorized service playback test; record unsupported/blocked without bypass or unauthorized redistribution |

Proposed initial budgets for owner review: 60Hz scrolling at 2K with p95 frame interval <= 25ms on stable fixture; >=50% total PSS reduction in loaded-to-sleeping fixture; median cold start and idle PSS no worse than Zen under matched conditions. These are targets, not measured claims; adjust only by documented owner decision. Measure GPU/CPU and all subprocesses, avoid RSS double counting, report raw data and reproducible scripts. Record cold/warm cache distinctions and site variability.

## Extension gate detail
CEF offscreen extension APIs do not guarantee Chrome UI parity. Test each extension's meaningful workflow, not just installation. At least one representative content-script extension and one popup/action + storage/permission workflow must work before recommending CEF; document coverage and gaps, and obtain owner approval of supported subset. No universal compatibility claims.

## Deliverables and decision
Prototype, reproducible test harness, environment manifest, raw measurements, evidence/report, known limitations, license/distribution risks, reviewer findings. Mark each gate PASS/FAIL/BLOCKED with links and exact commands. F01–F10 mandatory (owner must explicitly approve any scope change); F11 optional. If mandatory gate fails, fix or evaluate WPE with same protocol and extension requirement. Qt fallback changes UI decision and needs approval. Do not start M1/production until owner approves go/no-go.

## Initial Codex prompt
Read AGENTS.md and all foundation docs. Work on M0 only, in a disposable experiment branch. Verify Craft Anything installation and available source-aware tools; do not require a Mac. Pin and inspect Rune/cef-rs/CEF APIs, then implement the smallest real Rune-hosted browser integration. Prioritize F01–F05, then complete remaining gates; use actual Wayland on the owner's laptop and sandbox enabled. Run reproducible tests, collect raw evidence, and submit a report and PR. Do not implement the production shell, silently switch engine, bypass security, or claim tests passed without evidence. Stop at the M0 review gate.
