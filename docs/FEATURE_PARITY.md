# Feature parity inventory

Planning inventory only; no completed audit or live Mac verification. M1 must pin upstream revision, attach source file/line links and public evidence (URL/date/video timestamp), and distinguish verified implementation, public observation, inference and unknowns.

| Feature | Decision | Evidence target | ID |
|---|---|---|---|
| Layout, typography, motion | Include | Swift UI tokens, public screenshots/video | P10 |
| Address/search/navigation | Include | URL parsing, navigation and commands | P01 |
| Tabs/groups/pins/layouts | Include | State transitions, gestures, shortcuts | P02 |
| Spaces and profiles | Include | Models, persistence, isolation | P03 |
| Split view | Include | Layout, focus, resize | P04 |
| Command palette | Include | Commands, filtering, bindings | P05 |
| Lazy load/sleep/wake | Include | Eligibility, timers, snapshots | P06 |
| Session recovery | Include | Startup and persistence | P07 |
| Ad blocking, CSS, element hiding | Include | Rules, controls, permissions | P08 |
| Extensions | Include; engine-specific | Supported APIs/workflows | P09 |
| Themes/accessibility | Include/adapt | Tokens, scaling, focus | P10/P12 |
| DRM | Conditional | Legitimate engine/CDM tests | Optional |
| AI, iCloud, built-in password manager, PiP | Exclude | Do not port | Excluded |

[Source](https://github.com/driceroland/Search) · [Product site](https://searchbrowser.app/) · [Previous Linux experiment](https://github.com/driceroland/Search/pull/197) (background reference, not chosen implementation). Verify current upstream license and revision. Do not use original branding.
