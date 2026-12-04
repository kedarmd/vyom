#!/usr/bin/env node
// Bounded local CEF extension smoke test. Never logs URLs with query strings.
const port = Number(process.argv[2] ?? 19380);
const origin = process.argv[3] ?? 'http://127.0.0.1:8766/';
const expectedName = process.argv[4] ?? 'Vyom Extension Capability Fixture';
const popupPath = process.argv[5] ?? 'popup.html';
const browserVersion = await fetch(`http://127.0.0.1:${port}/json/version`).then((r) => r.json());
const targets = await fetch(`http://127.0.0.1:${port}/json/list`).then((r) => r.json());
const page = targets.find((target) => target.type === 'page' && target.webSocketDebuggerUrl);
if (!page) throw new Error('No CEF page target');
const ws = new WebSocket(page.webSocketDebuggerUrl);
let nextId = 0;
const pending = new Map();
const send = (method, params = {}) => new Promise((resolve, reject) => {
  const id = ++nextId;
  pending.set(id, { resolve, reject });
  ws.send(JSON.stringify({ id, method, params }));
});
ws.addEventListener('message', (event) => {
  const message = JSON.parse(event.data);
  if (!message.id) return;
  const call = pending.get(message.id);
  if (!call) return;
  pending.delete(message.id);
  message.error ? call.reject(new Error(message.error.message)) : call.resolve(message.result);
});
await new Promise((resolve, reject) => {
  ws.addEventListener('open', resolve, { once: true });
  ws.addEventListener('error', reject, { once: true });
});
try {
  await send('Page.enable');
  await send('Runtime.enable');
  await send('Page.navigate', { url: origin });
  await new Promise((resolve) => setTimeout(resolve, 2500));
  const pageResult = await send('Runtime.evaluate', {
    expression: `({title:document.title,fixtureMarker:document.documentElement.dataset.vyomExtensionFixture||null,visibleMarker:document.querySelector('aside')?.textContent||null,status:document.querySelector('#status')?.textContent||null,bodyBackground:getComputedStyle(document.body).backgroundColor,htmlBackground:getComputedStyle(document.documentElement).backgroundColor,extensionStyles:Array.from(document.querySelectorAll('style')).map(s=>s.id).filter(Boolean)})`,
    returnByValue: true,
  });
  console.log(JSON.stringify({ kind: 'extension_fixture_page', version: browserVersion.Browser, state: pageResult.result.value }));
  const after = await fetch(`http://127.0.0.1:${port}/json/list`).then((r) => r.json());
  const extensionTargets = after.filter((target) => /^(background_page|service_worker)$/.test(target.type) || target.url.startsWith('chrome-extension://'));
  const workerInfo = [];
  for (const target of extensionTargets.filter((item) => /^(service_worker|background_page)$/.test(item.type) && item.webSocketDebuggerUrl)) {
    const worker = new WebSocket(target.webSocketDebuggerUrl);
    let workerId = 0;
    const workerPending = new Map();
    const workerSend = (method, params = {}) => new Promise((resolve, reject) => {
      const id = ++workerId;
      workerPending.set(id, { resolve, reject });
      worker.send(JSON.stringify({ id, method, params }));
    });
    worker.addEventListener('message', (event) => {
      const message = JSON.parse(event.data);
      const call = workerPending.get(message.id);
      if (!call) return;
      workerPending.delete(message.id);
      message.error ? call.reject(new Error(message.error.message)) : call.resolve(message.result);
    });
    await new Promise((resolve, reject) => {
      worker.addEventListener('open', resolve, { once: true });
      worker.addEventListener('error', reject, { once: true });
    });
    await workerSend('Runtime.enable');
    const info = await workerSend('Runtime.evaluate', { expression: `({id:chrome.runtime.id,name:chrome.runtime.getManifest().name,url:location.href})`, returnByValue: true });
    workerInfo.push(info.result.value);
    worker.close();
  }
  console.log(JSON.stringify({ kind: 'extension_targets', targets: workerInfo }));
  const fixtureWorker = workerInfo.find((target) => target.name?.includes(expectedName));
  const id = fixtureWorker?.id;
  console.log(JSON.stringify({ kind: 'fixture_extension_id', found: Boolean(id) }));
  if (id) {
    await send('Page.navigate', { url: `chrome-extension://${id}/${popupPath.replace(/^\//, '')}` });
    await new Promise((resolve) => setTimeout(resolve, 750));
    const popup = await send('Runtime.evaluate', {
      expression: `(async()=>({title:document.title,bodyText:document.body.innerText.slice(0,400),buttons:Array.from(document.querySelectorAll('button')).map(b=>b.innerText.trim()).filter(Boolean).slice(0,12),storage:typeof chrome!=='undefined'&&typeof chrome.storage,permissions:typeof chrome!=='undefined'&&typeof chrome.permissions,extensionId:typeof chrome!=='undefined'&&chrome.runtime?.id||null,permissionState:typeof chrome!=='undefined'&&chrome.permissions?await new Promise(resolve=>chrome.permissions.contains({permissions:['storage'],origins:['http://127.0.0.1/*']},resolve)):null,stored:typeof chrome!=='undefined'&&chrome.storage?await chrome.storage.local.get(['lastContentUrl','messageReceived']):null}))()`,
      returnByValue: true,
      awaitPromise: true,
    });
    console.log(JSON.stringify({ kind: 'extension_popup_probe', state: popup.result.value }));
    const grantButton = await send('Runtime.evaluate', {
      expression: `(() => { const b=document.querySelector('#grant'); if(!b)return null; const r=b.getBoundingClientRect(); return {x:r.x+r.width/2,y:r.y+r.height/2}; })()`,
      returnByValue: true,
    });
    const point = grantButton.result.value;
    if (point) {
      await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y });
      await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: point.x, y: point.y, button: 'left', clickCount: 1 });
      await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: point.x, y: point.y, button: 'left', clickCount: 1 });
      await new Promise((resolve) => setTimeout(resolve, 500));
      const permissionResult = await send('Runtime.evaluate', { expression: `document.querySelector('#result')?.textContent||''`, returnByValue: true });
      console.log(JSON.stringify({ kind: 'extension_permission_request', result: permissionResult.result.value }));
      await send('Page.navigate', { url: origin });
      await new Promise((resolve) => setTimeout(resolve, 750));
      const afterGrant = await send('Runtime.evaluate', { expression: `({fixtureMarker:document.documentElement.dataset.vyomExtensionFixture||null,visibleMarker:document.querySelector('aside')?.textContent||null})`, returnByValue: true });
      console.log(JSON.stringify({ kind: 'extension_page_after_permission_request', state: afterGrant.result.value }));
      await send('Page.navigate', { url: `chrome-extension://${id}/popup.html` });
      await new Promise((resolve) => setTimeout(resolve, 500));
    }
    await send('Runtime.evaluate', { expression: `document.querySelector('#save')?.click()` });
    await new Promise((resolve) => setTimeout(resolve, 250));
    const popupAfterAction = await send('Runtime.evaluate', { expression: `document.querySelector('#result')?.textContent||''`, returnByValue: true });
    console.log(JSON.stringify({ kind: 'extension_popup_action', result: popupAfterAction.result.value }));
  }
} finally {
  ws.close();
}
