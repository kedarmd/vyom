# Agent instructions

Read README, PRD, architecture, roadmap and active milestone before editing. Owner approval gates milestone transitions and scope/architecture changes.

- Rust + Rune selected; CEF conditional. Do not silently switch engine, toolkit, Wayland target or production rendering path.
- Source-assisted reimplementation, not strict clean-room. Use pinned Search source, public documentation, screenshots and videos. No Mac available: distinguish source-derived, publicly observed, inferred, chosen and unknown behaviour. Never claim live reference testing that did not happen.
- Verify upstream license at the pinned revision, retain notices for reused portions, use independent Vyom branding and do not copy assets with unclear rights.
- Craft Anything is installed on the owner's machine. Verify actual CLI/MCP and compatible investigation mode. Codex owns engineering, Rune tooling verifies UI. No invented tool calls, automated comparisons or evidence.
- Pin exact dependency revisions and Rune workspace patches. Keep M0 experiments isolated from production. No placeholder functionality passing real gates.
- Never disable sandbox, TLS validation or isolation to pass a test. No unrestricted privileged bridge, credentials, personal profiles or proprietary DRM binaries in evidence.
- Use branches/PRs; do not merge without owner approval. Report commands, actual results, limitations and independent review. Failed/skipped/blocked tests remain explicit.
- No unsolicited redesign; extract source-supported tokens and interactions first, verify screenshots and live Wayland. Propose platform adaptations explicitly.
