# Owner retest checklist: V3

From the repository root, launch the existing native Wayland Rune + accelerated CEF prototype at 60 FPS:

```bash
VYOM_CEF_MODE=rune VYOM_CEF_FRAME_RATE=60 ./experiments/cef-rune-osr/run.sh
```

To check the opt-in minimal extension action control, launch with the deterministic MV3 fixture and its popup URL:

```bash
VYOM_CEF_MODE=rune \
VYOM_CEF_PROFILE="$HOME/.cache/vyom-dev/profiles/owner-extension-retest" \
VYOM_CEF_EXTENSION_ACTION_URL="chrome-extension://hojifojjnbinebmnplghicbiipbipkbn/popup.html" \
./experiments/cef-rune-osr/run.sh \
  --load-extension="$PWD/experiments/cef-rune-osr/fixtures/extensions/minimal-v3"
```

The `Extension` button navigates the active CEF view to that configured popup page. It is an early workflow control, not a floating popup. The permission request currently reports that Chromium cannot find an active window in this direct-navigation flow.

Check resizing, clicks after resizing, cursor, clipboard, scrolling smoothness/momentum, overall responsiveness and unsigned YouTube playback. Record each PASS/PARTIAL/FAIL separately from earlier owner and agent results; note whether playback crosses 40 seconds and its visible player time on failure. Keep scroll/frame pacing for the performance checkpoint.

For the extension fixture, check whether its popup opens via the Rune button, storage displays the content-script URL, and `Save marker` reports a successful service-worker reply. The separate CDP evidence shows content-script, storage, and messaging functionality. Dark Reader provides the representative content-script result. F09 remains incomplete until an actual popup/action with working storage and permission workflow is demonstrated.
