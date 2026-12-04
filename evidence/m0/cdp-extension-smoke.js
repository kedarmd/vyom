#!/usr/bin/env node
// Bounded local CEF extension probe. Never logs query strings or request headers.
const port = Number(process.argv[2] ?? 19380);
const grantedUrl = process.argv[3] ?? 'http://127.0.0.1:8766/';
const expectedName = process.argv[4] ?? 'Vyom Extension Capability Fixture MV3';
const popupPath = process.argv[5] ?? 'popup.html';
const optionalUrl = process.argv[6] ?? 'http://optional.vyom.test:8766/';
const timeoutMs = 5000;
const assert = (condition, message) => { if (!condition) throw new Error(`ASSERTION FAILED: ${message}`); };
const within = (promise, label, ms = timeoutMs) => new Promise((resolve, reject) => {
  const timer = setTimeout(() => reject(new Error(`TIMEOUT after ${ms}ms: ${label}`)), ms);
  promise.then((value) => { clearTimeout(timer); resolve(value); }, (error) => { clearTimeout(timer); reject(error); });
});
const getJson = async (url) => within(fetch(url, { signal: AbortSignal.timeout(timeoutMs) }).then(async (response) => {
  assert(response.ok, `GET ${new URL(url).pathname} returned HTTP ${response.status}`);
  return response.json();
}), url);
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

function connect(url, label) {
  const ws = new WebSocket(url);
  let sequence = 0;
  const pending = new Map();
  const ready = within(new Promise((resolve, reject) => {
    ws.addEventListener('open', resolve, { once: true });
    ws.addEventListener('error', reject, { once: true });
  }), `${label} websocket open`);
  ws.addEventListener('message', (event) => {
    const packet = JSON.parse(event.data);
    const call = pending.get(packet.id);
    if (!call) return;
    pending.delete(packet.id);
    packet.error ? call.reject(new Error(packet.error.message)) : call.resolve(packet.result);
  });
  const send = async (method, params = {}) => {
    await ready;
    return within(new Promise((resolve, reject) => {
      const id = ++sequence;
      pending.set(id, { resolve, reject });
      ws.send(JSON.stringify({ id, method, params }));
    }), `${label} CDP ${method}`);
  };
  return { ws, send };
}

async function waitForTarget(predicate) {
  const until = Date.now() + timeoutMs;
  while (Date.now() < until) {
    const targets = await getJson(`http://127.0.0.1:${port}/json/list`);
    const match = targets.find(predicate);
    if (match) return match;
    await wait(100);
  }
  throw new Error(`TIMEOUT after ${timeoutMs}ms: matching CDP target`);
}

const browserInfo = await getJson(`http://127.0.0.1:${port}/json/version`);
const initialTargets = await getJson(`http://127.0.0.1:${port}/json/list`);
const page = initialTargets.find((target) => target.type === 'page' && target.webSocketDebuggerUrl);
assert(page, 'No CEF page target');
assert(browserInfo.webSocketDebuggerUrl, 'Browser CDP websocket is unavailable');
const main = connect(page.webSocketDebuggerUrl, 'main page');
const browser = connect(browserInfo.webSocketDebuggerUrl, 'browser');
let popup;
let popupTargetId;
let result = 'complete';

try {
  await main.send('Page.enable');
  await main.send('Runtime.enable');
  await main.send('Page.navigate', { url: grantedUrl });
  await wait(700);
  const grantedPage = await main.send('Runtime.evaluate', {
    expression: `({url:location.href,marker:document.documentElement.dataset.vyomExtensionFixture||null})`,
    returnByValue: true,
  });
  console.log(JSON.stringify({ kind: 'required_origin', state: grantedPage.result.value }));
  assert(grantedPage.result.value?.url === grantedUrl, 'required-origin fixture page did not load');
  assert(grantedPage.result.value?.marker === 'mv3-content-script-ran', 'required-origin content script did not run');

  await main.send('Page.navigate', { url: optionalUrl });
  await wait(700);
  const optionalBefore = await main.send('Runtime.evaluate', {
    expression: `({url:location.href,marker:document.documentElement.dataset.vyomExtensionFixture||null,probe:document.documentElement.dataset.vyomOptionalPermissionProbe||null})`,
    returnByValue: true,
  });
  console.log(JSON.stringify({ kind: 'optional_origin_before_consent', state: optionalBefore.result.value }));
  assert(optionalBefore.result.value?.url === optionalUrl, 'optional-origin fixture page did not load');
  assert(optionalBefore.result.value?.marker === null, 'optional-origin static content script ran before consent');

  const extensionTargets = await getJson(`http://127.0.0.1:${port}/json/list`);
  const workers = [];
  for (const target of extensionTargets.filter((item) => /^(background_page|service_worker)$/.test(item.type) && item.webSocketDebuggerUrl)) {
    const worker = connect(target.webSocketDebuggerUrl, 'extension worker');
    try {
      await worker.send('Runtime.enable');
      const info = await worker.send('Runtime.evaluate', {
        expression: `({id:chrome.runtime.id,name:chrome.runtime.getManifest().name,url:location.href})`,
        returnByValue: true,
      });
      workers.push(info.result.value);
    } finally { worker.ws.close(); }
  }
  console.log(JSON.stringify({ kind: 'extension_targets', targets: workers }));
  const fixture = workers.find((item) => item.name === expectedName);
  assert(fixture?.id, `extension service worker named "${expectedName}" not found`);
  console.log(JSON.stringify({ kind: 'fixture_extension_id', id: fixture.id, source: 'runtime service worker' }));

  const popupUrl = `chrome-extension://${fixture.id}/${popupPath.replace(/^\//, '')}`;
  const created = await browser.send('Target.createTarget', { url: popupUrl, newWindow: true, width: 520, height: 360 });
  popupTargetId = created.targetId;
  const popupTarget = await waitForTarget((target) => target.id === popupTargetId && target.type === 'page' && target.webSocketDebuggerUrl);
  popup = connect(popupTarget.webSocketDebuggerUrl, 'secondary extension surface');
  await popup.send('Page.enable');
  await popup.send('Runtime.enable');
  await wait(400);

  const popupState = await popup.send('Runtime.evaluate', {
    expression: `(async()=>({title:document.title,url:location.href,extensionId:chrome.runtime.id,optionalHost:await new Promise(resolve=>chrome.permissions.contains({origins:['http://optional.vyom.test/*']},resolve)),stored:await chrome.storage.local.get(['lastContentUrl','messageReceived','sourceTabId']),activeTabs:await chrome.tabs.query({active:true,lastFocusedWindow:true}),allTabs:await chrome.tabs.query({})}))()`,
    returnByValue: true,
    awaitPromise: true,
  });
  console.log(JSON.stringify({ kind: 'secondary_extension_surface', state: popupState.result.value }));
  assert(popupState.result.value?.extensionId === fixture.id, 'secondary surface does not share the fixture extension identity');
  assert(popupState.result.value?.optionalHost === false, 'optional host permission was already granted');
  assert(popupState.result.value?.stored?.messageReceived === true, 'secondary surface cannot read storage written by the content script');
  assert(popupState.result.value?.stored?.lastContentUrl === grantedUrl, 'optional origin accessed the required origin storage message');
  assert(Number.isInteger(popupState.result.value?.stored?.sourceTabId), 'content script did not identify its originating tab');
  const activeTabs = popupState.result.value?.activeTabs ?? [];
  const allTabs = popupState.result.value?.allTabs ?? [];
  const originalTab = allTabs.find((tab) => tab.id === popupState.result.value?.stored?.sourceTabId);
  console.log(JSON.stringify({ kind: 'secondary_surface_tab_association', activeTabs, allTabs, originalTabVisible: Boolean(originalTab), originatingTabId: popupState.result.value?.stored?.sourceTabId }));
  if (!originalTab || !activeTabs.some((tab) => tab.id === originalTab.id)) process.exitCode = 2;

  const preConsentProbe = await popup.send('Runtime.evaluate', {
    expression: `chrome.runtime.sendMessage({kind:'probe-optional-host'})`,
    returnByValue: true,
    awaitPromise: true,
  });
  const probeState = preConsentProbe.result.value;
  console.log(JSON.stringify({ kind: 'optional_host_access_before_consent', state: probeState }));
  assert(probeState?.ok === false && probeState?.stage === 'injection-denied', 'host access probe was not denied before optional permission consent');

  console.log(JSON.stringify({ kind: 'permission_workflow_status', result: 'NOT_TESTED: CDP-created extension page is not a user-activated action popup; prior Rune Alloy popup request returned Could not find an active window.' }));

  const originalAfterAction = await main.send('Runtime.evaluate', {
    expression: `({url:location.href,marker:document.documentElement.dataset.vyomExtensionFixture||null,probe:document.documentElement.dataset.vyomOptionalPermissionProbe||null})`,
    returnByValue: true,
  });
  console.log(JSON.stringify({ kind: 'originating_page_after_secondary_surface', state: originalAfterAction.result.value }));
  assert(originalAfterAction.result.value?.url === optionalUrl, 'secondary popup surface replaced the active website');

  const action = await popup.send('Runtime.evaluate', {
    expression: `(async()=>{await chrome.storage.local.set({popupAction:'saved'});return await chrome.runtime.sendMessage({kind:'popup-action'})})()`,
    returnByValue: true,
    awaitPromise: true,
  });
  console.log(JSON.stringify({ kind: 'secondary_surface_storage_and_messaging', result: action.result.value }));
  assert(action.result.value?.ok === true && action.result.value?.kind === 'popup-action', 'secondary extension surface storage/messaging workflow failed');
  await browser.send('Target.closeTarget', { targetId: popupTargetId });
  const remaining = await getJson(`http://127.0.0.1:${port}/json/list`);
  assert(!remaining.some((target) => target.id === popupTargetId), 'secondary extension surface did not close');
  console.log(JSON.stringify({ kind: 'secondary_surface_lifecycle', closed: true, mainPagePreserved: true }));
} catch (error) {
  result = `failed: ${error.message}`;
  process.exitCode = 1;
  console.error(JSON.stringify({ kind: 'smoke_error', error: error.message }));
} finally {
  popup?.ws.close();
  browser.ws.close();
  main.ws.close();
  if (process.exitCode === 2) result = 'blocked: separate extension tab did not inherit the originating tab as active';
  console.log(JSON.stringify({ kind: 'smoke_result', result, exitCode: process.exitCode ?? 0 }));
}
