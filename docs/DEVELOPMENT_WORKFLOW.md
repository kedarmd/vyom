# Development workflow

## Source-assisted reconstruction
Search is the reference for product design and interaction, not an obligation to reproduce excluded features. Inspect its MIT-licensed source at a pinned commit; record license and preserve applicable notices for any reused portions. No Mac is available. Do not require binary extraction or live macOS capture, or describe this as strict clean-room.

Use Craft Anything (already installed) in an appropriate source-aware mode if supported. First run its documented doctor/help and verify installed CLI/MCP capabilities and Codex compatibility. If unavailable, direct source analysis and Rune testing remain valid; report the tooling gap. Never upload local sensitive data or private browsing profiles to inspection tools.

Evidence record: requirement ID; reference commit/path/lines or public URL/date/timestamp; observed/source-derived/inferred/unknown status; expected behaviour; Linux adaptation; actual test and result; open differences. Screenshots and videos are evidence, not automatically redistributable assets. Store links or authorized captures only.

## Loop
1. Study pinned source and public references; extract design tokens, event/state rules and acceptance tests.
2. Build a small vertical slice in Rust/Rune.
3. Check headless layout/element tree and scripted tests; use real Wayland integration tests for web content.
4. Compare only supported evidence; document uncertain behaviours, seek owner approval for adaptations.
5. Independent review, fix findings, PR with reproducible evidence. Owner approves milestone transition.

## Agent handoff
Codex implements; Craft Anything assists investigation/comparison; Rune tooling validates UI. Pin versions and keep artifact paths/commands in reports. No single similarity score is a substitute for tests. Keep M0 disposable. Never bypass browser sandbox for convenience. No production code before M0 approval.
