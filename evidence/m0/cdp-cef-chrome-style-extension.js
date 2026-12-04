#!/usr/bin/env node
// Diagnostic-only CEF Chrome-style extension probe. Never logs query strings.
const port = Number(process.argv[2] ?? 19383);
const origin = process.argv[3] ?? 'http://127.0.0.1:8766/';

async function targetList() {
  return fetch(`http://127.0.0.1:${port}/json/list`).then((response) => response.json());
}

async function cdp(target, commands) {
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  let nextId = 0;
  const pending = new Map();
  ws.addEventListener('message', (event) => {
    const message = JSON.parse(event.data);
    const call = pending.get(message.id);
    if (!call) return;
    pending.delete(message.id);
    call.resolve(message);
  });
  await new Promise((resolve, reject) => {
    ws.addEventListener('open', resolve, { once: true });
    ws.addEventListener('error', reject, { once: true });
  });
  const send = (method, params = {}) => new Promise((resolve) => {
    const id = ++nextId;
    pending.set(id, { resolve });
    ws.send(JSON.stringify({ id, method, params }));
  });
  const results = [];
  try {
    for (const [method, params] of commands) results.push(await send(method, params));
  } finally {
    ws.close();
  }
  return results;
}

const page = (await targetList()).find((target) => target.type === 'page' && target.webSocketDebuggerUrl);
if (!page) throw new Error('No CEF page target');
await cdp(page, [['Page.enable'], ['Runtime.enable']]);
await cdp(page, [['Page.navigate', { url: origin }]]);
await new Promise((resolve) => setTimeout(resolve, 2500));
const [pageProbe] = await cdp(page, [['Runtime.evaluate', {
  expression: `({title:document.title,marker:document.documentElement.dataset.vyomExtensionFixture||null,visibleMarker:document.querySelector('aside')?.textContent||null})`,
  returnByValue: true,
}]]);
console.log(JSON.stringify({ kind: 'chrome_style_content_script', state: pageProbe.result.result.value }));

let targets = await targetList();
const worker = targets.find((target) => target.type === 'service_worker' && target.webSocketDebuggerUrl);
if (!worker) throw new Error('Extension service worker not found');
const [openPopup] = await cdp(worker, [['Runtime.enable'], ['Runtime.evaluate', {
  expression: `(async()=>{try{return {ok:true,result:await chrome.action.openPopup()}}catch(e){return {ok:false,name:e.name,message:e.message}}})()`,
  returnByValue: true,
  awaitPromise: true,
}]]);
console.log(JSON.stringify({ kind: 'chrome_style_action_open_popup', result: openPopup.result?.result?.value ?? openPopup }));
await new Promise((resolve) => setTimeout(resolve, 500));
console.log(JSON.stringify({ kind: 'chrome_style_targets_after_open_popup', targets: (await targetList()).map(({ type, url, title }) => ({ type, url, title })) }));

targets = await targetList();
const extensions = targets.find((target) => target.type === 'page' && target.webSocketDebuggerUrl);
await cdp(extensions, [['Page.enable'], ['Runtime.enable'], ['Page.navigate', { url: 'chrome://extensions/' }]]);
await new Promise((resolve) => setTimeout(resolve, 1200));
const [managementPage] = await cdp(extensions, [['Runtime.evaluate', {
  expression: `(()=>{const labels=[];const walk=root=>{for(const n of root.querySelectorAll('*')){if(n.shadowRoot)walk(n.shadowRoot);if(n.childElementCount===0&&n.textContent.trim())labels.push(n.textContent.trim())}};walk(document);return {url:location.href,title:document.title,labels:labels.filter(x=>/Load unpacked|Pack extension|Remove|Pin new extensions|Vyom Extension Capability Fixture/.test(x)).slice(0,20)}})()`,
  returnByValue: true,
}]]);
console.log(JSON.stringify({ kind: 'chrome_style_extensions_page', state: managementPage.result.result.value }));
