# Extension feasibility checkpoint: supported CEF integration

Date: 2026-12-05  
Scope: pinned CEF `158.0.6+g23f1736` / Chromium `158.0.8127.89`, cef-rs `32107920c9e9a4ffcd30a8a9bd7243f40d875122`, Rune `db60aabee07a81cf388500394b7ba930c1611ea2`.  
Decision status: **F09 remains incomplete. Stop for owner decision; no engine recommendation or M1 start.**

## Decision summary

CEF can run MV3 content scripts, service workers, storage and messaging in the existing accelerated windowless browser. It does not provide Chrome action UI in that Alloy-style browser. A separate browser opened to an extension's `popup.html` shares the extension identity and storage, but is a normal tab/window; it does not become the Chrome action popup and does not make the originating website its active tab. Optional host access is correctly enforced before consent. A real extension grant/deny/revoke workflow has not been demonstrated in the preserved Rune host; the earlier direct-navigation request returned `Could not find an active window`.

Pinned CEF does have a supported Chrome-bootstrap architecture with Chrome-style Views windows and Alloy-style BrowserViews. Upstream documents both styles in one process and Chrome-style windows containing Alloy-style BrowserViews ([CEF #3681](https://github.com/chromiumembedded/cef/issues/3681), [CEF #3685](https://github.com/chromiumembedded/cef/issues/3685)). However, the pinned header says windowless rendering always selects Alloy style, and Chrome extension APIs are supported only on Chrome-style browsers/windows. A mixed Chrome window can contain the existing Alloy browser, but the Alloy child remains outside Chrome's extension action context. The one Chrome-style BrowserView could provide a Chrome-style extension UI context for its own page, but popup/action association and the permission workflow still require runtime validation, and that page would no longer be the current accelerated Rune OSR page. The supported mixed-style APIs therefore do not satisfy F09 while preserving the active Rune/Wayland/OSR surface. No supported integration route meeting both requirements was found in the pinned APIs; this is a documented-path finding, not a claim that no future integration could be devised. No hybrid proof was built because it cannot change the documented style/API boundary without changing the host architecture or patching Chromium.

**Recommendation:** CEF as currently integrated cannot pass the mandatory extension gate without changing the active browser architecture or maintaining a custom Chromium/CEF fork. Keep the current Rune + accelerated CEF prototype and its working extension content-script results, but do not recommend the engine for M0. Stop at the owner decision gate. The owner can decide whether to authorize a separate, visible Chrome-style Views host experiment that moves the active page out of Rune OSR, or to reject that tradeoff and evaluate engines with native extension support. A hidden or duplicate Chrome browser is not an established solution and was not introduced. Do not build a custom CEF/Chromium fork or change engines without a new owner-approved architecture decision. The M0 acceptance criteria are unchanged.

## A. Existing Alloy host with supported extension integration

| Area | Finding |
|---|---|
| MV3 runtime | PASS for startup-loaded unpacked extension: content script, service worker, storage and messaging work. Dark Reader visibly changes the synthetic page background. |
| Separate extension page | A new CEF tab/window on the same runtime/profile retains extension ID, storage and messaging. It sees the source tab in `chrome.tabs.query({})`, while `chrome.tabs.query({active:true,lastFocusedWindow:true})` returns only the extension page in its separate window. It is not an action popup. |
| Optional origin | Before consent, no static content script runs on `http://optional.vyom.test:8766/`; worker `chrome.scripting.executeScript` is rejected with Chrome's “Extension manifest must request permission to access this host” error. This is a real enforcement pass. |
| Permission UI | The prior direct-navigation `chrome.permissions.request()` call returned `Could not find an active window`. The current fixture does not fake this: explicit grant, denial, revocation, and post-revocation enforcement remain untested because no valid user-activated action context was demonstrated in the preserved host. CEF's `CefPermissionHandler::OnShowPermissionPrompt` is for web permission prompts; it does not supply Chrome extension host-permission UI. Its header says Chrome style uses the Chrome prompt and Alloy defaults to IGNORE. |
| Popup and lifecycle | The test deliberately opens `popup.html` in a separate window and closes it, preserving the main page. Storage and messaging pass, origin association/action popup fail. This tests lifecycle mechanics only, not Chrome's automatic popup closure or action behavior. |
| CEF APIs | Pinned CEF headers and pinned cef-rs bindings have no Chrome WebExtensions install/enumerate/remove API. Upstream [CEF issue #3450](https://github.com/chromiumembedded/cef/issues/3450) remains open and its maintainer says the older `CefExtension` / `CefExtensionHandler` API is removed in the #3685 migration. `CefRegisterExtension` is a different V8 binding mechanism, deprecated upstream since M154. Runtime unpacked loading uses `--load-extension`; packaged install, management, and runtime removal are not supplied by CEF's public request-context API. |

Runtime evidence: [two-origin and separate-surface log](vyom-extension-permission-checkpoint-runtime.log); executable, bounded smoke: [cdp-extension-smoke.js](cdp-extension-smoke.js). It uses dynamic extension ID discovery from the service worker, 5-second request bounds, explicit assertions, and status `2` for a reproduced integration blocker. The recorded run ended with status 2 because the original site was not active in the separate extension window. This is not a pass for F09.

## B. Supported Chrome-style / Alloy-style host

CEF's upstream API supports a Chrome bootstrap with Chrome-style and Alloy-style windows/BrowserViews. A Chrome-style window can contain Alloy-style BrowserViews. However:

- Chrome extension action UI requires a Chrome-style browser/window context. A URL-only secondary browser is not sufficient.
- The Rune-owned active page is currently an Alloy-style, windowless CEF browser rendered into the native Rune Wayland surface using accelerated OSR. The pinned CEF header says windowless rendering always uses Alloy style; CEF documents Chrome extension APIs as supported only with Chrome-style browsers/windows ([CEF #3685](https://github.com/chromiumembedded/cef/issues/3685)).
- A Chrome-style Views window may contain Alloy-style BrowserViews, but the child retains its Alloy style and does not gain Chrome extension action APIs. A Chrome-style BrowserView could show the website and Chrome UI context, but action-popup association and permission workflow still need runtime proof; that page would not be the current Rune-rendered OSR page. Passing a `CefRequestContext` shares profile state; it does not change the browser style or active-tab association. Runtime evidence also shows that a separate extension tab has its own active tab/window even while it can enumerate the source tab.
- The CEF permission handler does not bridge extension host permissions into a Rune-native prompt. A working permission workflow must come from the real Chrome-style extension context or another supported upstream mechanism, not a synthetic Rune grant.
- A visible Chrome-style CEF Views window could be evaluated only by moving the active website into that Chrome-style browser context or introducing a more complex visible multi-window architecture. This changes the host/rendering architecture and no longer preserves the current accelerated Rune OSR page. It would also add native window management, focus, shutdown and possibly GPU/process overhead. No measurements exist.

The upstream CEF binary diagnostic showed `chrome://extensions/` rendering in Chrome-style X11 mode, but did not complete install/removal or action popup workflows. CEF issue #3859 explicitly says Chrome UI features such as toolbars are not supported in Alloy browsers and was closed “not planned.” The Linux X11 sample is diagnostic-only and does not establish native Rune Wayland compatibility. The API-style restriction is sufficient to reject a Chrome-parent/Alloy-child action popup as the solution; only moving the actual page to a Chrome-style browser would provide that context, which changes the active surface. No additional hybrid runtime was launched.

## C. Fork or alternate engine implications

| Option | Feasibility for F09 | Security and maintenance | Wayland / runtime cost |
|---|---|---|---|
| Custom CEF/Chromium fork | Could potentially add action, permission, and management integration to Alloy/OSR, but this requires Chromium browser UI code changes plus rebases, builds, tests, and distribution. No source build or fork was started. | Highest ongoing burden. Must keep Chromium security fixes current and preserve sandbox, TLS, extension permission enforcement, and CEF patches. | Can target Rune/OSR in principle, but Wayland behavior and GPU/runtime overhead are unknown until built and measured. Not recommended without explicit owner acceptance of long-term fork ownership. |
| WPE WebKit fallback | WPE exposes WebKit WebExtensions APIs; those are not the Chrome WebExtensions API or extension ecosystem. The M0 requirement names Chrome extensions and requires equivalent Dark Reader, Bitwarden, React DevTools, and SponsorBlock workflows. WPE does not satisfy that requirement by substitution without a new compatibility layer and actual extension-equivalent results. | Lower browser-engine size may be possible, but a compatibility platform would itself require extension API, permission, storage, messaging, popup, and packaging ownership. No such implementation was started. | Designed for embedding and has current Wayland support through WPEPlatform. No comparative Vyom runtime or performance measurement exists. See [WPE developer docs](https://wpewebkit.org/developers/) and [WPE 2.52 release](https://wpewebkit.org/release/wpewebkit-2.52.0.html). |
| Other engine | Qt WebEngine or another Chromium embedder would be a toolkit/architecture change and must meet the same extension workflows; it is not a silent substitute. | Requires a separate M0 feasibility decision and license/security review. | Native Wayland and runtime overhead are not measured here. |

## Representative extension results

- **Dark Reader:** PASS for visible content transformation on a synthetic white page. Existing source-build result is preserved.
- **Bitwarden:** official Chrome Web Store CRX 2026.11.0 and package signature were verified; see [artifact audit](bitwarden-official-artifact-audit.md). It was not executed because Vyom has no demonstrated valid action popup context; directly navigating to popup HTML would not test site association. No login, vault, or credentials were used. The official publisher and source license were checked before any runtime test.
- **React Developer Tools:** PARTIAL. Controlled React app exposes the DevTools hook and renderer; actual Components/Profiler panel attachment remains unproven in Alloy mode.
- **SponsorBlock:** PARTIAL. Worker, content styles and popup load on unsigned YouTube; segment skipping and messaging remain unverified. No repeated build was done.

See the [extension compatibility matrix](extension-compatibility-matrix.md) for per-capability results and attribution. No packaged-install or extension-removal pass is claimed.

## Gemini component extension in runtime logs

Earlier extension runtime logs include the Chrome component extension named `Gemini in Chrome`, ID `admccjkmockfdflocgggjfgdacdodkdf`. [Chromium's matching branch 8127 extension constants](https://chromium.googlesource.com/chromium/src/+/refs/branch-heads/8127/chrome/common/extensions/extension_constants.h) names that ID as the Glic extension, and [its component loader](https://chromium.googlesource.com/chromium/src/+/refs/branch-heads/8127/chrome/browser/extensions/component_loader.cc) adds it as a component behind `IsApiGlicPrivateEnabled()`. [The extension permission feature definitions](https://chromium.googlesource.com/chromium/src/+/refs/branch-heads/8127/chrome/common/extensions/api/_permission_features.json) gate the private API on `ApiGlicPrivate`. It provides Chrome's Gemini/Glic integration through a component-only private API; its target registration proves it was loaded, not that it made network requests or was active. No network-activity inference is made from worker registration. The extension was not enabled explicitly by Vyom's `--load-extension` fixture argument.

The matching Chromium feature gates the component extension on `ApiGlicPrivate`; Chromium's generic `--disable-features=<feature>` switch is the source-supported feature-control mechanism. This switch was not runtime-tested against the cached binary, so whether disabling `ApiGlicPrivate` removes the component target in this CEF build remains unverified. Do not delete files from the CEF bundle or use undocumented extension-blocking switches as a workaround. The extension was absent from the latest fresh isolated fixture target list, so no action was required for the gate.

## Owner-reported V3 results and unresolved non-extension items

The owner's existing [V3 result record](interactive-stabilization-owner-results-2026-12-04-v3.md) is preserved verbatim. It reports PASS for resizing, clicks after resizing, cursor behavior and clipboard; PARTIAL for scroll smoothness, scroll momentum and overall responsiveness; FAIL for YouTube playback. The observation was: “Scroll still doesn't feel smooth. It doesn't feel like 60fps. But it does feel better than last time.” Scrolling/frame pacing remains assigned to the performance checkpoint; configurable 30/60 FPS remains in place. YouTube playback remains unresolved. This checkpoint did not repeat the media diagnostic.

## Owner decision requested

F09 remains a mandatory M0 gate. Before recommending CEF, the existing gate still requires a representative content-script extension and a real popup/action with storage and permission workflow. At this checkpoint the former is demonstrated by Dark Reader; the latter is not. No acceptance criterion was reduced, no engine or production rendering path was changed, no custom fork was introduced, and M1 has not started. The decision needed is whether to authorize a visible Chrome-style Views host experiment that may change the active-browser surface, or to decline that architecture and evaluate alternatives under the same F09 criteria.

## Reproduction and constraints

The test used a fresh isolated profile, synthetic loopback page plus `optional.vyom.test` mapped to loopback, temporary loopback-only remote debugging, CEF sandbox enabled, and no authenticated accounts. The CDP smoke has a 5-second bound on each CDP/HTTP operation. Launch the Rune OSR prototype at 60 FPS with:

```bash
VYOM_CEF_MODE=rune VYOM_CEF_FRAME_RATE=60 ./experiments/cef-rune-osr/run.sh
```

For the two-origin fixture, start a local server and CEF with a fresh profile, loopback-only debugging, and the temporary resolver mapping. Then run the script; an exit status of 2 is the expected blocked result for the current host, not a passing gate:

```bash
python3 -m http.server 8766 --bind 127.0.0.1 \
  --directory experiments/cef-rune-osr/fixtures/extensions/test-page
VYOM_CEF_MODE=rune \
VYOM_CEF_PROFILE="$HOME/.cache/vyom-dev/profiles/m0-extension-permission-checkpoint" \
VYOM_CEF_START_URL=http://127.0.0.1:8766/ \
VYOM_CEF_DEVTOOLS_PORT=19382 \
./experiments/cef-rune-osr/run.sh \
  '--host-resolver-rules=MAP optional.vyom.test 127.0.0.1' \
  --load-extension="$PWD/experiments/cef-rune-osr/fixtures/extensions/minimal-v3"
node evidence/m0/cdp-extension-smoke.js 19382
```

Remote debugging remains disabled by default. Stop the temporary server and browser after the test. Do not use owner profiles or credentials.
