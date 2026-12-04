# Interactive functionality: owner-reported baseline

Date recorded: 2026-12-03. Source: owner manual testing on the target CachyOS/Hyprland laptop, before this stabilization work. These are owner observations, not agent-executed validation.

| # | Scenario | Owner result |
|---:|---|---|
| 1 | Wikipedia navigation using the address bar | PASS |
| 2 | Clicking website links | PASS |
| 3 | Back, Forward and Reload | PASS |
| 4 | Address-bar search | PASS |
| 5 | Slow and fast touchpad scrolling functionality | PASS |
| 6 | Uppercase letters, numbers and special characters | PASS |
| 7 | Switching focus between address bar and website fields | PASS |
| 8 | Different websites in both tabs | PASS |
| 9 | Rapid tab switching | PASS |
| 10 | Retained scroll positions | PASS |
| 11 | Keyboard input reaching the correct tab | PASS |
| 12 | Maximise and restore | PASS |
| 13 | Moving between laptop and external monitor | PASS |
| 14 | Accurate clicks after resizing | PASS |
| 15 | Scrolling smoothness | PARTIAL |
| 16 | Typing into Google's search field | PARTIAL |
| 17 | Window resizing | PARTIAL |
| 18 | Mouse-drag text selection | FAIL |
| 19 | Cursor changes when hovering over links | FAIL |
| 20 | Ctrl+A, Ctrl+C and Ctrl+V | FAIL |
| 21 | YouTube playback | FAIL |
| 22 | Video and audio playback | FAIL |
| 23 | Dynamic content and animations without user interaction | FAIL |

The implementation review identified plausible contributing limitations for drag selection, cursor changes, editing shortcuts, stalled animation frames, and geometry drift. These are hypotheses until the matching local and target-laptop checks demonstrate the connection. YouTube and general media failures may involve distinct codec, decoder, audio routing, autoplay-policy or frame-scheduling causes; no single cause is established by the owner report.

## Owner-reported exploratory resource baseline

These were owner-provided development-build observations, not controlled benchmarks. Browsing activity was not recorded.

- Sample 1: process-tree PSS about 469–473 MiB; 13 processes; idle CPU sample 0%; peak sampled CPU 51.9% of one core.
- Sample 2: initial PSS about 448 MiB; maximum about 689 MiB; final about 667 MiB; 13–15 processes; peak sampled CPU 247.8% relative to one core.
