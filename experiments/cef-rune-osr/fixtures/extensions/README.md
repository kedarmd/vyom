# Extension capability fixtures

The self-contained MV2 and MV3 fixtures exercise the planned capability surface: a visible content-script marker on a controlled loopback page, background/event or service-worker message handling, extension storage, a host permission, browser action popup, and settings page.

Run the synthetic site with:

```bash
python -m http.server 8766 --bind 127.0.0.1 \
  --directory experiments/cef-rune-osr/fixtures/extensions/test-page
```

Navigate the test browser to `http://127.0.0.1:8766/`. The fixtures declare `http://127.0.0.1/*` as their content-script match/host access scope.

Unpacked fixture paths are `minimal-v2/` and `minimal-v3/`. Create packaged `.zip` fixtures outside the repository with:

```bash
./experiments/cef-rune-osr/fixtures/extensions/package-fixtures.sh
```

These fixtures are harness material; they are not representative real extensions. The pinned CEF/cef-rs pair has no public CEF extension management API, so loading uses Chromium's startup switch and packaged installation remains untested. No Chrome Web Store or third-party extension code/assets are included.

CEF 158 does load an unpacked MV3 fixture from its startup switch. For the MV3 fixture, the CDP smoke command reports the extension id. To expose its declared popup through the minimal Rune control, launch with:

```bash
VYOM_CEF_MODE=rune \
VYOM_CEF_PROFILE="$HOME/.cache/vyom-dev/profiles/extension-ui-test" \
VYOM_CEF_EXTENSION_ACTION_URL="chrome-extension://EXTENSION_ID/popup.html" \
./experiments/cef-rune-osr/run.sh \
  --load-extension="$PWD/experiments/cef-rune-osr/fixtures/extensions/minimal-v3"
```

The Rune `Extension` button navigates the active CEF view to that configured extension page. In Alloy windowless mode it cannot create a Chrome action popup context. It does not draw a separate toolbar bubble or manage installed extensions. The URL is ignored unless it has a valid `chrome-extension://` origin.

## Retest the source-built extensions on this development machine

Start the synthetic site in one terminal:

```bash
python -m http.server 8766 --bind 127.0.0.1 \
  --directory experiments/cef-rune-osr/fixtures/extensions/test-page
```

In another terminal, run Dark Reader (official source build) against that white test page. Its action page is reachable through the Rune `Extension` button, but will replace the page because CEF Alloy does not supply an action-popup window:

```bash
VYOM_CEF_MODE=rune \
VYOM_CEF_PROFILE="$HOME/.cache/vyom-dev/profiles/dark-reader-retest" \
VYOM_CEF_START_URL="http://127.0.0.1:8766/" \
VYOM_CEF_EXTENSION_ACTION_URL="chrome-extension://pifmopmoconphmpamlhceelilahhbndi/ui/popup/index.html" \
./experiments/cef-rune-osr/run.sh \
  --load-extension="$HOME/.cache/vyom-dev/sources/extensions/darkreader/build/debug/chrome-mv3"
```

The source checkouts and generated builds are outside the repository under `~/.cache/vyom-dev/sources/extensions/`. The same pattern works for SponsorBlock by using its `dist/` directory and `chrome-extension://ipodmdbmnojoochfnbmbihafefjagocl/popup.html`; use the unsigned public YouTube video only. React Developer Tools uses its `packages/react-devtools-extensions/chrome/build/unpacked` directory and the controlled app on port 8767; its DevTools panel cannot attach in this host mode. Do not use a real password vault or signed-in profile; Bitwarden has no completed build in this cache.

## React Developer Tools fixture

The controlled app in `react-app/` renders a React counter with stable component and DOM names. Build it using the React source checkout and its verified `oss-experimental` CI artifact:

```bash
VYOM_REACT_SOURCE_ROOT="$HOME/.cache/vyom-dev/sources/extensions/react" \
./experiments/cef-rune-osr/fixtures/extensions/react-app/build.sh
python -m http.server 8767 --bind 127.0.0.1 \
  --directory "$HOME/.cache/vyom-dev/fixtures/react-app"
```

The app uses React revision `65cb72f3257a847b44b8f318f9d81b275681f294`; `build.sh` checks the React CI artifact's `COMMIT_SHA` before bundling. The generated bundle stays in the development cache.

The React DevTools extension is built from the same pinned React source checkout using `yarn --cwd packages/react-devtools-extensions build:chrome`; its unpacked output remains in that checkout's `packages/react-devtools-extensions/chrome/build/unpacked`. Start Vyom with that path in `--load-extension` and load the controlled app to confirm the DevTools hook and renderer start. In the tested Alloy windowless mode this does not attach the actual Components/Profiler panels; opening the extension's `main.html` as an ordinary tab is not an equivalent test. See [runtime evidence](../../../../evidence/m0/react-devtools-runtime.log) and the [compatibility matrix](../../../../evidence/m0/extension-compatibility-matrix.md).
