# Bitwarden official package provenance and license audit

Date: 2026-12-05. This is an artifact inspection only; the extension was not executed.

## Provenance

- Official Bitwarden documentation directs users to browser marketplaces or Bitwarden's downloads page: <https://bitwarden.com/help/getting-started-browserext/>.
- The official Chrome Web Store listing is “Bitwarden Password Manager,” publisher **Bitwarden Inc.**, extension ID `nngceckbapebfimnlniiiahkandclblb`, version `2026.11.0`: <https://chromewebstore.google.com/detail/bitwarden-password-manage/nngceckbapebfimnlniiiahkandclblb>.
- Retrieved the CRX3 directly from Google's `clients2.google.com/service/update2/crx` endpoint using that exact listing ID. The final redirect was on `clients2.googleusercontent.com`; filename was `NNGCECKBAPEBFIMNLNIIIAHKANDCLBLB_2026_11_0_0.crx`.
- Size: 33,753,550 bytes. SHA-256: `5bbfc441c6ab382a8677b133aea3fc3ff2baed7ccfe6eb1b16171b42989373f2`.
- Parsed the CRX3 signed header. Its signed CRX ID bytes were `dd6242a10f4158cdbd88807a0d32b1b1`; the matching embedded RSA public-key hash yields Chrome ID `nngceckbapebfimnlniiiahkandclblb`. Verified the CRX3 signed payload with `openssl dgst -sha256 -verify ... -keyform DER -signature ...`; result: `Verified OK`.
- Inspected (did not run) the embedded `manifest.json`: Manifest V3, version `2026.11.0`, broad standard permissions including `activeTab`, `scripting`, `storage`, `tabs`, and `http://*/*` / `https://*/*` required host permissions. The source build's default license is GPL-3.0 unless a file is marked otherwise; the official repository says Bitwarden-licensed files are under `/bitwarden_license`. Sources: <https://github.com/bitwarden/clients/blob/main/LICENSE.txt>, <https://github.com/bitwarden/clients/blob/269c3f45a2757485a8130508210e4e07eb33a15e/LICENSE_GPL.txt>.

The CRX was stored temporarily at `/tmp/vyom-bitwarden-official.crx`, not added to the repository. No extension code was launched, no profile was given this extension, and no account, vault, or credentials were used. It was not executed because a direct popup URL in the current Alloy host would not provide the actual action context or originating-tab association required by the test. Opening the page directly would produce misleading evidence. A future authorized test can use this verified official artifact with a fresh isolated profile, synthetic website, and dummy-only data after a supported Chrome-style action context is available.

