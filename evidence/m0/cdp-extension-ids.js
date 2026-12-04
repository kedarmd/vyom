#!/usr/bin/env node
// Print extension IDs from live service-worker/background targets; do not infer IDs from unpacked paths.
const port = Number(process.argv[2] ?? 19380);
const response = await fetch(`http://127.0.0.1:${port}/json/list`, { signal: AbortSignal.timeout(5000) });
if (!response.ok) throw new Error(`CDP target list returned HTTP ${response.status}`);
const targets = await response.json();
const extensions = targets
  .filter((target) => /^(service_worker|background_page)$/.test(target.type) && target.url?.startsWith('chrome-extension://'))
  .map(({ title, url, type }) => ({ title, id: new URL(url).hostname, type }));
if (extensions.length === 0) {
  console.error(`No extension worker targets found on 127.0.0.1:${port}`);
  process.exitCode = 2;
} else {
  console.log(JSON.stringify(extensions, null, 2));
}
