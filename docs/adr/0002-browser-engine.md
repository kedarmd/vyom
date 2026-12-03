# ADR 0002 — Browser engine
Status: proposed, pending M0.
CEF via cef-rs first for Chromium compatibility and offscreen rendering. GPU import, extension workflows, sandbox, tab lifecycle and performance are mandatory gates; DRM optional. WPE WebKit fallback must meet extension scope or obtain owner approval. Qt WebEngine is a toolkit-changing fallback; Servo not selected. Do not build multiple engines prematurely.
