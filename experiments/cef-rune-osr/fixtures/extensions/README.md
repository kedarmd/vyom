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

In another terminal, start the official Dark Reader build with temporary loopback-only CDP debugging and discover its unpacked ID from the running service-worker target:

```bash
VYOM_CEF_MODE=rune \
VYOM_CEF_PROFILE="$HOME/.cache/vyom-dev/profiles/dark-reader-id-discovery" \
VYOM_CEF_START_URL="http://127.0.0.1:8766/" \
VYOM_CEF_DEVTOOLS_PORT=19380 \
./experiments/cef-rune-osr/run.sh \
  --load-extension="$HOME/.cache/vyom-dev/sources/extensions/darkreader/build/debug/chrome-mv3"
```

In a third terminal, list IDs by runtime extension target, then stop the first run and relaunch it with the discovered ID if you want to navigate to the settings page:

```bash
node evidence/m0/cdp-extension-ids.js 19380
# Copy the ID for Dark Reader from the output:
export EXTENSION_ID='<copied runtime-discovered ID>'
VYOM_CEF_MODE=rune \
VYOM_CEF_PROFILE="$HOME/.cache/vyom-dev/profiles/dark-reader-retest" \
VYOM_CEF_START_URL="http://127.0.0.1:8766/" \
VYOM_CEF_DEVTOOLS_PORT=19380 \
VYOM_CEF_EXTENSION_ACTION_URL="chrome-extension://${EXTENSION_ID}/ui/popup/index.html" \
./experiments/cef-rune-osr/run.sh \
  --load-extension="$HOME/.cache/vyom-dev/sources/extensions/darkreader/build/debug/chrome-mv3"
```

The Rune `Extension` button navigates the active CEF view to the configured settings URL; it replaces the active page and is not a floating action popup. CEF Alloy does not supply Chrome's action context. The source checkouts and generated builds are outside the repository under `~/.cache/vyom-dev/sources/extensions/`. Do not hardcode IDs for unpacked extensions: discover the loaded extension's ID from its `service_worker`/`background_page` target via CDP, then form the extension URL. `evidence/m0/cdp-extension-smoke.js` does this for the deterministic fixture. The same pattern applies to SponsorBlock's `dist/` directory; use only the unsigned public YouTube video. React Developer Tools uses its `packages/react-devtools-extensions/chrome/build/unpacked` directory and the controlled app on port 8767; its DevTools panel cannot attach in this host mode. Do not use a real password vault or signed-in profile; Bitwarden's official artifact has been provenance checked but not run because this host has no demonstrated actual action context.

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
