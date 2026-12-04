# MV3 startup loading and profile restart check

Date: 2026-12-04. Pinned CEF 158.0.6 / Chromium 158.0.8127.89, Rune native Wayland path, isolated profile `~/.cache/vyom-dev/profiles/extension-persistence-diagnostic-20261204`, local synthetic page only.

## First launch with the MV3 fixture

The loopback fixture server was run at port 8766. Vyom was launched with the fixture startup switch and temporary loopback-only CDP port 19381:

```bash
VYOM_CEF_MODE=rune \
VYOM_CEF_PROFILE="$HOME/.cache/vyom-dev/profiles/extension-persistence-diagnostic-20261204" \
VYOM_CEF_START_URL="http://127.0.0.1:8766/" \
VYOM_CEF_DEVTOOLS_PORT=19381 \
CARGO_BUILD_JOBS=1 \
./experiments/cef-rune-osr/run.sh \
  --load-extension="$PWD/experiments/cef-rune-osr/fixtures/extensions/minimal-v3"
```

Then the existing bounded smoke script was run:

```bash
node evidence/m0/cdp-extension-smoke.js 19381 \
  http://127.0.0.1:8766/ 'Vyom Extension Capability Fixture' popup.html
```

The content marker and service worker were present. The fixture popup page read `lastContentUrl` and `messageReceived`, then wrote storage and received `{ok:true}` from the worker. The optional loopback host grant failed with `Could not find an active window`.

## Restart without the startup switch

CEF was closed, then the same profile and start URL were reused without `--load-extension` and with a separate temporary CDP port:

```bash
VYOM_CEF_MODE=rune \
VYOM_CEF_PROFILE="$HOME/.cache/vyom-dev/profiles/extension-persistence-diagnostic-20261204" \
VYOM_CEF_START_URL="http://127.0.0.1:8766/" \
VYOM_CEF_DEVTOOLS_PORT=19382 \
CARGO_BUILD_JOBS=1 \
./experiments/cef-rune-osr/run.sh
```

The same CDP smoke script then reported no fixture content marker and no extension targets. Thus startup-loaded MV3 extensions do not persist across relaunch unless the startup switch is supplied again. CEF exposes no supported extension removal manager in this pinned API, and no Vyom removal control exists; removal was not tested.

Raw evidence: [first launch](vyom-extension-persistence-first-runtime.log), [restart](vyom-extension-persistence-restart-runtime.log). Both diagnostic ports were loopback-only and removed from the process on shutdown. The isolated profile and local server were removed after the capture.
