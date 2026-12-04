# Bounded Bitwarden extension build attempts

Source: official `bitwarden/clients` checkout at `269c3f45a2757485a8130508210e4e07eb33a15e` (2026.11.1), OSS browser extension under `apps/browser`. Build artifacts remain in the development cache, not Vyom. No user account, vault, or credentials were used.

## Results

- The official production MV3 build with a 3 GB Node heap failed with out-of-memory.
- The 4 GB production retry was stopped at approximately 4 GB process RSS to keep the laptop responsive.
- A development-mode retry reused the installed dependencies and enabled Webpack filesystem cache, `nice -n 19`, `ionice -c3`, a 3 GB Node heap, and a 240-second timeout:

  ```bash
  cd "$HOME/.cache/vyom-dev/sources/extensions/bitwarden/apps/browser"
  timeout 240s nice -n 19 ionice -c3 env \
    NODE_ENV=development ENV=development BROWSER=chrome MANIFEST_VERSION=3 \
    NODE_OPTIONS=--max-old-space-size=3000 \
    ../../node_modules/.bin/webpack --config webpack.config.js
  ```

- That process exited without producing `apps/browser/build/background.js`. The existing popup output files are incomplete and were not treated as a runnable extension.
- The browser/action popup, dummy-data workflow, extension storage, and permission workflow therefore remain **not tested**. No higher-memory retry was run.

No Bitwarden artifacts or source were copied into the Vyom repository. The pinned source revision's license and build status are recorded in the [extension compatibility matrix](extension-compatibility-matrix.md).
