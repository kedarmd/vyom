# M0 extension compatibility matrix

Date: 2026-12-04. Engine under evaluation: pinned CEF 158.0.6 (`g23f1736`, Chromium 158.0.8127.89) via cef-rs `32107920c9e9a4ffcd30a8a9bd7243f40d875122`; Rune `db60aabee07a81cf388500394b7ba930c1611ea2`.

## Finding

The pinned CEF distribution does not expose a public `CefRequestContext::LoadExtension` or extension management API, and matching cef-rs bindings do not wrap one. However, runtime testing proved that CEF/Chromium 158 loads an unpacked MV3 extension supplied through the ordinary `--load-extension=/absolute/path` command-line switch. The test MV3 content script and service worker ran; its action popup page worked when opened at its `chrome-extension://` URL. Therefore CEF is not fundamentally unable to run extensions: Vyom integration and coverage are incomplete. Packaged installation, extension enumeration/removal/persistence controls, and action-popup invocation from Vyom UI remain unimplemented or unverified.

The official CEF JavaScript integration page describes a different feature named “Extensions”: V8 JavaScript bindings registered with `CefRegisterExtension`; that feature is deprecated in CEF M154 and is not Chrome WebExtensions support. Current CEF docs: [JavaScript integration: Extensions](https://github.com/chromiumembedded/cef/blob/master/docs/javascript_integration.md#extensions). Pinned cef-rs binding source: [x86_64 Linux bindings at the exact revision](https://github.com/tauri-apps/cef-rs/blob/32107920c9e9a4ffcd30a8a9bd7243f40d875122/cef/src/bindings/x86_64_unknown_linux_gnu.rs). Local distribution metadata and header audit are described in [the extension API audit](cef-extension-api-audit.txt).

CEF/Chromium runtime supports startup loading of unpacked MV3 extensions. The current limitation is the absence of a CEF request-context install/management API and incomplete Vyom action and permission integration. The following matrix separates engine capability from Vyom integration status.

| Capability | Pinned CEF 158 / cef-rs evidence | Vyom result |
|---|---|---|
| Manifest V2 | An unpacked MV2 fixture was passed to `--load-extension`; its content marker and extension background target were absent on the controlled page. | FAIL in CEF 158 default runtime; API-based or UI installation unavailable. |
| Manifest V3 | Unpacked MV3 fixture loaded with `--load-extension`; service worker target reported the fixture name. | PASS for this fixture and launch path. |
| Packaged install | No package install workflow exposed in CEF headers/bindings; only unpacked `--load-extension` was exercised. | BLOCKED / unverified. |
| Unpacked install | `--load-extension=/absolute/path` loaded the fixture; no runtime `CefRequestContext::LoadExtension` wrapper. | PASS via Chromium command line; Vyom has no install UI/management integration. |
| Content scripts | Fixture visibly inserted its marker and updated the synthetic page. | PASS for MV3; MV2 test failed. |
| Background service workers | MV3 service worker target resolved through CDP and `chrome.runtime.getManifest()` returned the fixture name. | PASS for MV3. |
| Extension storage | The popup read `lastContentUrl` and `messageReceived`, then wrote `popupAction`. | PASS for MV3 fixture. |
| Extension messaging | Popup action sent `popup-action` to the service worker and received `{ok:true}`. | PASS for MV3 fixture. |
| Host permissions | Fixture popup permission query worked. With an optional loopback host permission, `chrome.permissions.request()` returned `Could not find an active window` when the popup was opened by direct navigation. | PARTIAL; the runtime API exists, but direct popup navigation lacks browser action window context; a permission workflow through Rune UI is not integrated. |
| Browser action popup | Popup content works when directly navigated to its declared extension popup URL. Minimal Rune button can open a configured action URL in the active view. | PARTIAL; configured action page is exposed, but no automatic toolbar enumeration or floating popup surface. |
| Settings/options pages | Options page exists in fixtures but has not been exercised in CEF. | NOT TESTED. |
| Removal and persistence | Isolated diagnostic profiles were discarded; no disable/remove/restart persistence workflow was tested. | NOT TESTED; no CEF/cef-rs manager API. |

## Representative extensions

Official source checkouts are pinned in the local development cache and were not copied into Vyom. Build artifacts stay outside the repository. License inspection at each pinned source revision found:

| Extension | Source revision | License found | Build status |
|---|---|---|---|
| Dark Reader | `darkreader/darkreader` `f75a4919d79e038b90f51ec8baefe2a9fbcd7cb5` (4.9.136) | MIT | MV3 debug extension built successfully. |
| Bitwarden | `bitwarden/clients` `269c3f45a2757485a8130508210e4e07eb33a15e` (2026.11.1) | OSS browser app GPL-3.0; repository has a separate Bitwarden License area excluded by the OSS build. | OSS MV3 webpack build: 3 GB heap attempt failed with OOM; 4 GB retry was stopped at ~4 GB process RSS before completion to keep the laptop responsive. No account or vault used. |
| React Developer Tools | `facebook/react` `65cb72f3257a847b44b8f318f9d81b275681f294` (extension manifest 8.0.0) | MIT | MIT source and lockfile inspected; official `build-for-devtools` failed during the React DOM rollup after initial React packages built (the sparse checkout lacks a full buildable workspace); DevTools extension build/runtime not reached. |
| SponsorBlock | `ajayyy/SponsorBlock` `d6a79c0b0060f8ec2c563fd5ba4c538e94450b77` | GPL-3.0; source also carries an app-store distribution license file and third-party icon notices. | MV3 build succeeded after including tracked `ci/invidiouslist.json` and the two pinned source submodules. |

| Extension | Required meaningful workflow | Result | Attribution / acquisition source |
|---|---|---|---|
| Dark Reader | Visible page transformation by extension content/background logic | PASS on synthetic white page: computed page background became `rgb(24, 26, 27)`; settings popup loaded | [Official project](https://github.com/darkreader/darkreader); source build pinned above. |
| Bitwarden | Supported popup, dummy item/credential workflow, storage and permissions | Not tested; official build failed at heap limit | [Official browser extension source](https://github.com/bitwarden/clients/tree/main/apps/browser); no owner vault/account accessed. |
| React Developer Tools | Inspect controlled React fixture from extension DevTools integration | Not tested; build pending | [Official project](https://github.com/facebook/react/tree/main/packages/react-devtools-extensions); source build pending. |
| SponsorBlock | Content script and extension messaging on public/synthetic page | PARTIAL: official MV3 build succeeded; on unsigned YouTube, extension worker, content styles, and popup loaded. Segment skip and messaging outcome not independently observed | [Official project](https://github.com/ajayyy/SponsorBlock); source build pending. |

## Deterministic fixture

[`fixtures/extensions/minimal-v2`](../../experiments/cef-rune-osr/fixtures/extensions/minimal-v2) and [`minimal-v3`](../../experiments/cef-rune-osr/fixtures/extensions/minimal-v3) cover manifest versions, content scripts, background page/service worker, storage, runtime messaging, host permission, action popup, and options page. They contain no network calls, account flow, credentials, copied third-party code, or assets. The target is a loopback synthetic site at `http://127.0.0.1:8766/`. V2 and V3 runtime evidence: [MV2 smoke](vyom-extension-smoke-v2-runtime.log), [MV3 smoke](vyom-extension-smoke-v3-runtime.log). The MV2 test showed no content marker or background target. The MV3 test showed a visible marker, background service worker, storage read/write and popup messaging. The optional host grant attempt returned `Could not find an active window` because CDP navigated directly to the popup page. Toolbar/action invocation and permission prompt integration remain unproven. See [permission smoke log](vyom-extension-smoke-v3-permissions-runtime.log).

## F09 gate and next decision

F09 remains **INCOMPLETE; no engine recommendation yet**. Dark Reader demonstrates a representative real content-script extension, and the fixture demonstrates popup-page storage and service-worker messaging. The required action popup plus storage and permission workflow is still not demonstrated because the action is opened by direct navigation and `permissions.request()` returns `Could not find an active window`; that browser-action/permission context is not integrated in Vyom. Dark Reader MV3 passed its visible transformation check; see [Dark Reader runtime log](dark-reader-runtime.log) and [SponsorBlock runtime log](sponsorblock-runtime.log). No acceptance criteria were reduced. The user-requested engine decision remains open; this evidence does not authorize a toolkit, rendering path, or engine switch.
