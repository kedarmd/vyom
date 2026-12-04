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

The Rune `Extension` button navigates the active CEF view to that configured action page so its workflow can be exercised. It does not yet draw a separate toolbar bubble or manage installed extensions. The URL is ignored unless it has a valid `chrome-extension://` origin.
