# Owner retest checklist: V3

From the repository root, launch the existing native Wayland Rune + accelerated CEF prototype at 60 FPS:

```bash
VYOM_CEF_MODE=rune VYOM_CEF_FRAME_RATE=60 ./experiments/cef-rune-osr/run.sh
```

To check the deterministic MV3 fixture without relying on an unpacked-path extension ID, start Vyom with the fixture and temporary loopback-only CDP debugging on a fresh profile:

```bash
VYOM_CEF_MODE=rune \
VYOM_CEF_PROFILE="$HOME/.cache/vyom-dev/profiles/owner-extension-retest" \
VYOM_CEF_DEVTOOLS_PORT=19382 \
./experiments/cef-rune-osr/run.sh \
  --load-extension="$PWD/experiments/cef-rune-osr/fixtures/extensions/minimal-v3"
```

In another terminal, start the synthetic test page and run the CDP smoke:

```bash
python3 -m http.server 8766 --bind 127.0.0.1 \
  --directory experiments/cef-rune-osr/fixtures/extensions/test-page
node evidence/m0/cdp-extension-smoke.js 19382
```

The script discovers the extension ID from its service worker and opens the extension page as a separate browser surface. Exit status 2 is the expected blocked result: the page shares storage and messaging but is not a real action popup and does not make the originating tab active in that window. No fixed extension ID should be copied into the launch command. The optional-origin probe must remain denied before consent; the launch needs the temporary `optional.vyom.test` resolver mapping shown in the [decision report](extension-feasibility-decision-v1.md). Stop the local server and CEF process when finished.

Check resizing, clicks after resizing, cursor, clipboard, scrolling smoothness/momentum, overall responsiveness and unsigned YouTube playback. Record each PASS/PARTIAL/FAIL separately from earlier owner and agent results; note whether playback crosses 40 seconds and its visible player time on failure. Keep scroll/frame pacing for the performance checkpoint.

For the extension fixture, check the smoke output for dynamic ID discovery, required-origin script pass, optional-origin pre-consent denial, shared storage/messaging, and separate-window association blocker. The Rune-configured extension button opens a configured URL in the active view; it is not an action popup. Dark Reader provides the representative content-script result. F09 remains incomplete until an actual popup/action with working storage and permission workflow is demonstrated.
