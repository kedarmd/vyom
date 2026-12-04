# Interactive browser feasibility: latest owner validation

Date received: 2026-12-04. Source: owner manual testing of the current Vyom prototype. These results are separate from agent validation and the earlier owner baseline.

| Result | Owner scenarios |
|---|---|
| PASS (10) | Text selection; hover cursor; clipboard shortcuts; native clipboard integration; keyboard input; dropdowns; dynamic content; audio; monitor switching; tab switching. |
| PARTIAL (2) | Scrolling; resizing. |
| FAIL (1) | YouTube playback. |

Owner observations: “The scrolling feels a little janky, and youtube video playback failed after 30-40 secs everytime.”

The owner reproduced the YouTube interruption previously seen during agent testing. This is an owner observation, not yet a diagnosis of the CEF/media/network cause. The latest owner pass on audio is recorded as heard/working; prior agent evidence established digital audio routing to PipeWire but did not claim subjective listening.
