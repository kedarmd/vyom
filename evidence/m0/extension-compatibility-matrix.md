# M0 extension compatibility matrix

Date: 2026-12-04. Engine under evaluation: pinned CEF 158.0.6 (`g23f1736`, Chromium 158.0.8127.89) via cef-rs `32107920c9e9a4ffcd30a8a9bd7243f40d875122`; Rune `db60aabee07a81cf388500394b7ba930c1611ea2`.

## Finding

The pinned CEF distribution does not expose a public `CefRequestContext::LoadExtension` or extension management API, and matching cef-rs bindings do not wrap one. Runtime testing proved that CEF/Chromium 158 loads an unpacked MV3 extension through `--load-extension=/absolute/path`. The important host constraint is that the preserved accelerated windowless browser is Alloy style: the pinned `cef_types_runtime.h` says “Windowless rendering will always use Alloy style,” while CEF maintainers state Chrome extension APIs are supported only with Chrome style browsers/windows ([issue #3685](https://github.com/chromiumembedded/cef/issues/3685)). They separately confirm that toolbars and other Chrome UI extension features are unsupported in Alloy mode ([issue #3859](https://github.com/chromiumembedded/cef/issues/3859)). The test confirms that startup-loaded scripts and workers execute, but the real Chrome browser action, permission prompt, and DevTools-panel contexts do not attach to Vyom's Rune-owned controls/window. This is a concrete limitation of this preserved runtime path, alongside missing Vyom integration; packaged install and management remain unimplemented.

The official CEF JavaScript integration page describes a different feature named “Extensions”: V8 JavaScript bindings registered with `CefRegisterExtension`; that feature is deprecated in CEF M154 and is not Chrome WebExtensions support. Current CEF docs: [JavaScript integration: Extensions](https://github.com/chromiumembedded/cef/blob/master/docs/javascript_integration.md#extensions). Pinned cef-rs binding source: [x86_64 Linux bindings at the exact revision](https://github.com/tauri-apps/cef-rs/blob/32107920c9e9a4ffcd30a8a9bd7243f40d875122/cef/src/bindings/x86_64_unknown_linux_gnu.rs). Local distribution metadata and header audit are described in [the extension API audit](cef-extension-api-audit.txt).

CEF/Chromium runtime supports startup loading of unpacked MV3 extensions. The current limitation includes the absence of a CEF request-context install/management API and an Alloy/windowless host that does not provide Chrome-style extension UI contexts. The following matrix separates CEF runtime behavior from Vyom integration status.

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
| Host permissions | With an optional loopback host permission, `chrome.permissions.request()` returned `Could not find an active window`; the Alloy windowless host provides no Chrome-style active extension window. | FAIL for interactive permission grant in this host mode; no Rune permission mediation exists. |
| Browser action popup | Popup document is reachable at its extension URL, but direct navigation does not create Chrome action-window context. | PARTIAL; Rune button opens a configured URL in the active view; actual action popup behavior is unsupported in the current Alloy host. |
| Settings/options pages | Options page exists in fixtures but has not been exercised in CEF. | NOT TESTED. |
| Removal and persistence | Isolated diagnostic profiles were discarded; no disable/remove/restart persistence workflow was tested. | NOT TESTED; no CEF/cef-rs manager API. |

## Representative extensions

Official source checkouts are pinned in the local development cache and were not copied into Vyom. Build artifacts stay outside the repository. License inspection at each pinned source revision found:

| Extension | Source revision | License found | Build status |
|---|---|---|---|
| Dark Reader | `darkreader/darkreader` `f75a4919d79e038b90f51ec8baefe2a9fbcd7cb5` (4.9.136) | MIT | MV3 debug extension built successfully. |
| Bitwarden | `bitwarden/clients` `269c3f45a2757485a8130508210e4e07eb33a15e` (2026.11.1) | OSS browser app GPL-3.0; repository has a separate Bitwarden License area excluded by the OSS build. | OSS MV3 webpack build: 3 GB heap attempt failed with OOM; 4 GB retry was stopped at ~4 GB process RSS before completion to keep the laptop responsive. No account or vault used. |
| React Developer Tools | `facebook/react` `65cb72f3257a847b44b8f318f9d81b275681f294` (extension manifest 8.0.0) | MIT | Official source and exact-commit CI artifact provenance verified; MV3 extension build succeeded. Controlled React 19 app exposed the DevTools hook and renderer and the extension service worker loaded. DevTools panel attachment was not demonstrated in Alloy windowless mode. |
| SponsorBlock | `ajayyy/SponsorBlock` `d6a79c0b0060f8ec2c563fd5ba4c538e94450b77` | GPL-3.0; source also carries an app-store distribution license file and third-party icon notices. | MV3 build succeeded after including tracked `ci/invidiouslist.json` and the two pinned source submodules; runtime showed worker, content styles, and popup, but not a completed segment-skip/messaging workflow. |

| Extension | Required meaningful workflow | Result | Attribution / acquisition source |
|---|---|---|---|
| Dark Reader | Visible page transformation by extension content/background logic | PASS on synthetic white page: computed page background became `rgb(24, 26, 27)`; settings popup loaded | [Official project](https://github.com/darkreader/darkreader); source build pinned above. |
| Bitwarden | Supported popup, dummy item/credential workflow, storage and permissions | Not tested; official build failed at heap limit | [Official browser extension source](https://github.com/bitwarden/clients/tree/main/apps/browser); no owner vault/account accessed. |
| React Developer Tools | Inspect controlled React fixture from extension DevTools integration | PARTIAL: controlled React app reported React 19.3 experimental renderer and DevTools hook; MV3 service worker loaded. The extension page opened outside DevTools has no `chrome.devtools` API, and no attached Components/Profiler panel was observed. | [Official project](https://github.com/facebook/react/tree/65cb72f3257a847b44b8f318f9d81b275681f294/packages/react-devtools-extensions); source build and exact-commit CI artifact. |
| SponsorBlock | Content script and extension messaging on public/synthetic page | PARTIAL: official MV3 build succeeded; on unsigned YouTube, extension worker, content styles, and popup loaded. Segment skip and messaging outcome not independently observed. | [Official project](https://github.com/ajayyy/SponsorBlock); source build. |

## Deterministic fixture

[`fixtures/extensions/minimal-v2`](../../experiments/cef-rune-osr/fixtures/extensions/minimal-v2) and [`minimal-v3`](../../experiments/cef-rune-osr/fixtures/extensions/minimal-v3) cover manifest versions, content scripts, background page/service worker, storage, runtime messaging, host permission, action popup, and options page. They contain no network calls, account flow, credentials, copied third-party code, or assets. The target is a loopback synthetic site at `http://127.0.0.1:8766/`. V2 and V3 runtime evidence: [MV2 smoke](vyom-extension-smoke-v2-runtime.log), [MV3 smoke](vyom-extension-smoke-v3-runtime.log). The MV2 test showed no content marker or background target. The MV3 test showed a visible marker, background service worker, storage read/write and popup messaging. The optional host grant attempt returned `Could not find an active window` because CDP navigated directly to the popup page. Toolbar/action invocation and permission prompt integration remain unproven. See [permission smoke log](vyom-extension-smoke-v3-permissions-runtime.log).

## F09 gate and next decision

F09 remains **INCOMPLETE; no engine recommendation yet**. Dark Reader demonstrates a representative real content-script extension and visible transformation. The deterministic fixture demonstrates storage and service-worker messaging. The required action popup plus storage and permission workflow is not demonstrated: the Alloy windowless host does not create Chrome extension action/permission contexts, and the opt-in Rune control only navigates the active view to a URL. React's renderer hook is visible but no attached DevTools panel works in the tested host. Bitwarden's official build exceeded the bounded memory budget, so its dummy-data popup workflow remains untested. SponsorBlock's content and worker start, but segment skip/messaging remains unverified. See [Dark Reader](dark-reader-runtime.log), [SponsorBlock](sponsorblock-runtime.log), and [React DevTools](react-devtools-runtime.log) runtime evidence. CEF's current host limitation and missing Vyom integration must both be addressed before recommending this engine; acceptance criteria are unchanged.
