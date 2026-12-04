# Diagnostic-only CEF Chrome-style extension probe

Date: 2026-12-04. This is an upstream pinned `cefsimple` diagnostic, not Vyom and not a production-path pass. It used CEF 158.0.6 / cef-rs commit `32107920c9e9a4ffcd30a8a9bd7243f40d875122`, the deterministic MV3 fixture, a local synthetic page, a fresh profile, loopback-only CDP, and X11 Ozone. The normal CEF sandbox feature remained enabled; no `--no-sandbox` argument was used. This diagnostic does not replace the Rune native Wayland + accelerated CEF path or alter acceptance criteria.

## Observations

- The fixture's MV3 content script ran on the synthetic page and visibly inserted “Vyom MV3 content script ran”.
- `chrome.action.openPopup()` resolved without an error, but the subsequent CDP target list contained only the page and extension service worker. No popup target appeared; this is not a demonstrated working popup.
- `chrome://extensions/` rendered and exposed labels for “Load unpacked”, “Pack extension”, the fixture name, and “Remove”. This only establishes that the manager page UI renders in this upstream Chrome-style sample; no install/removal action was performed.
- This sample did not test a permission prompt, options page, packaged install, persistence, or any real extension workflow.

Raw output: [runtime log](cef-chrome-style-extension-runtime.log). Probe: [CDP script](cdp-cef-chrome-style-extension.js). The extension was launched with `--load-extension`; its source and fixture live in the repository's deterministic synthetic fixture. Temporary profile, server and runtime process were removed after capture.

## Interpretation

CEF Chrome-style mode offers an extension manager page context that is absent from the production Alloy windowless host, but the probe did not demonstrate an action popup. It does not establish that Vyom can adopt Chrome-style mode while retaining its Rune Wayland integration and accelerated rendering. The extension UI workflow is still incomplete, and F09 remains **INCOMPLETE** with no engine recommendation.
