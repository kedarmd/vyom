#!/usr/bin/env node
// Bounded inspection of a controlled React page in a fresh CEF extension profile.
const port = Number(process.argv[2] ?? 19384);
const pageUrl = process.argv[3] ?? 'http://127.0.0.1:8767/';
const browserInfo = await fetch(`http://127.0.0.1:${port}/json/version`).then(r => r.json());
const targets = await fetch(`http://127.0.0.1:${port}/json/list`).then(r => r.json());
const appTarget = targets.find(t => t.type === 'page' && t.url.startsWith('http://127.0.0.1:8767/'));
if (!appTarget?.webSocketDebuggerUrl) throw new Error('React fixture page target not found');

function client(url) {
  const ws = new WebSocket(url);
  let sequence = 0;
  const pending = new Map();
  ws.addEventListener('message', event => {
    const packet = JSON.parse(event.data);
    const request = pending.get(packet.id);
    if (!request) return;
    pending.delete(packet.id);
    packet.error ? request.reject(new Error(packet.error.message)) : request.resolve(packet.result);
  });
  const ready = new Promise((resolve, reject) => {
    ws.addEventListener('open', resolve, { once: true });
    ws.addEventListener('error', reject, { once: true });
  });
  const send = async (method, params = {}) => {
    await ready;
    return new Promise((resolve, reject) => {
      const id = ++sequence;
      pending.set(id, { resolve, reject });
      ws.send(JSON.stringify({ id, method, params }));
    });
  };
  return { ws, send };
}

const app = client(appTarget.webSocketDebuggerUrl);
try {
  await app.send('Runtime.enable');
  await app.send('Page.enable');
  await app.send('Page.navigate', { url: pageUrl });
  await new Promise(resolve => setTimeout(resolve, 2500));
  const appResult = await app.send('Runtime.evaluate', {
    expression: `(() => {
      const hook = window.__REACT_DEVTOOLS_GLOBAL_HOOK__;
      const renderers = hook?.renderers instanceof Map
        ? Array.from(hook.renderers, ([id, r]) => ({id, package: r.rendererPackageName, version: r.version}))
        : [];
      return {title: document.title, counter: document.querySelector('#counter-value')?.textContent,
        button: document.querySelector('#increment')?.textContent,
        reactVersion: window.React?.version ?? null, hookPresent: Boolean(hook), renderers};
    })()`,
    returnByValue: true,
  });
  console.log(JSON.stringify({ kind: 'react_app_probe', browser: browserInfo.Browser, state: appResult.result.value }));

  const extensionTargets = await fetch(`http://127.0.0.1:${port}/json/list`).then(r => r.json());
  const extensionSockets = extensionTargets.filter(t => t.webSocketDebuggerUrl && t.url.startsWith('chrome-extension://'));
  const extensionInfo = [];
  for (const target of extensionSockets) {
    const ext = client(target.webSocketDebuggerUrl);
    try {
      await ext.send('Runtime.enable');
      const result = await ext.send('Runtime.evaluate', {
        expression: `({id:chrome.runtime.id,name:chrome.runtime.getManifest().name,url:location.href})`,
        returnByValue: true,
      });
      extensionInfo.push(result.result.value);
    } finally { ext.ws.close(); }
  }
  console.log(JSON.stringify({ kind: 'react_extension_targets', targets: extensionInfo }));
  const reactExtension = extensionInfo.find(t => t.name === 'React Developer Tools');
  if (!reactExtension) throw new Error('React Developer Tools extension target not found');

  const browser = client(browserInfo.webSocketDebuggerUrl);
  let mainTargetId;
  try {
    const created = await browser.send('Target.createTarget', {
      url: `chrome-extension://${reactExtension.id}/main.html`,
      width: 900,
      height: 700,
    });
    mainTargetId = created.targetId;
    await new Promise(resolve => setTimeout(resolve, 1500));
    const pageTargets = await fetch(`http://127.0.0.1:${port}/json/list`).then(r => r.json());
    const mainTarget = pageTargets.find(t => t.id === mainTargetId);
    const main = client(mainTarget.webSocketDebuggerUrl);
    try {
      await main.send('Runtime.enable');
      const probe = await main.send('Runtime.evaluate', {
        expression: `({title:document.title,body:document.body.innerText.slice(0,180),devtoolsApi:typeof chrome.devtools,panelsApi:typeof chrome.devtools?.panels})`,
        returnByValue: true,
      });
      console.log(JSON.stringify({ kind: 'react_extension_page_probe', state: probe.result.value }));
    } finally { main.ws.close(); }
  } finally {
    if (mainTargetId) await browser.send('Target.closeTarget', { targetId: mainTargetId });
    browser.ws.close();
  }
} finally { app.ws.close(); }
