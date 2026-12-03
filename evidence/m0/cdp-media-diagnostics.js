#!/usr/bin/env node
// Read-only, local DevTools sampler for a dedicated CEF diagnostic profile.
// URLs are reduced to origin + pathname; request query strings and headers are never written.
const port = Number(process.argv[2] ?? 19378);
const durationSeconds = Number(process.argv[3] ?? 80);
const pages = await fetch(`http://127.0.0.1:${port}/json/list`).then((r) => r.json());
const page = pages.find((target) => target.type === 'page' && target.url.startsWith('https://www.youtube.com/watch'));
if (!page?.webSocketDebuggerUrl) throw new Error('No YouTube page target from the local CEF DevTools endpoint');
const safeUrl = (value) => {
  try { const url = new URL(value); return `${url.origin}${url.pathname}`; }
  catch { return '<invalid-url>'; }
};
const ws = new WebSocket(page.webSocketDebuggerUrl);
let nextId = 1;
const pending = new Map();
const mediaRequests = new Map();
const send = (method, params = {}) => new Promise((resolve, reject) => {
  const id = nextId++;
  pending.set(id, { resolve, reject, method });
  ws.send(JSON.stringify({ id, method, params }));
});
ws.addEventListener('message', (event) => {
  const message = JSON.parse(event.data);
  if (message.id) {
    const call = pending.get(message.id);
    if (call) {
      pending.delete(message.id);
      message.error ? call.reject(new Error(message.error.message)) : call.resolve(message.result);
    }
    return;
  }
  if (message.method === 'Network.requestWillBeSent' && message.params.type === 'Media') {
    mediaRequests.set(message.params.requestId, message.params.request.url);
  } else if (message.method === 'Network.responseReceived' && message.params.type === 'Media') {
    const response = message.params.response;
    console.log(JSON.stringify({ kind: 'media_response', url: safeUrl(response.url), status: response.status, mimeType: response.mimeType }));
  } else if (message.method === 'Network.loadingFailed' && message.params.type === 'Media') {
    console.log(JSON.stringify({ kind: 'media_failure', url: safeUrl(mediaRequests.get(message.params.requestId)), error: message.params.errorText, canceled: message.params.canceled ?? false }));
  }
});
await new Promise((resolve, reject) => {
  ws.addEventListener('open', resolve, { once: true });
  ws.addEventListener('error', reject, { once: true });
});
await send('Runtime.enable');
await send('Network.enable');
const expression = `(() => {
  const v = document.querySelector('video');
  if (!v) return { video: false };
  const q = v.getVideoPlaybackQuality?.();
  const ranges = (r) => Array.from({length:r.length}, (_,i) => [Number(r.start(i).toFixed(2)),Number(r.end(i).toFixed(2))]);
  return { video: true, currentTime:Number(v.currentTime.toFixed(2)), duration:Number.isFinite(v.duration)?Number(v.duration.toFixed(2)):null,
    paused:v.paused, readyState:v.readyState, networkState:v.networkState, videoWidth:v.videoWidth, videoHeight:v.videoHeight,
    error:v.error?{code:v.error.code,message:v.error.message}:null, totalVideoFrames:q?.totalVideoFrames??null,
    droppedVideoFrames:q?.droppedVideoFrames??null, buffered:ranges(v.buffered), seekable:ranges(v.seekable), currentSrcHost:(()=>{try{return new URL(v.currentSrc).host}catch{return ''}})() };
})()`;
const stopAt = Date.now() + durationSeconds * 1000;
try {
  while (Date.now() < stopAt) {
    const result = await send('Runtime.evaluate', { expression, returnByValue: true });
    console.log(JSON.stringify({ kind: 'player', time: new Date().toISOString(), state: result.result.value }));
    await new Promise((resolve) => setTimeout(resolve, 1000));
  }
} finally { ws.close(); }
