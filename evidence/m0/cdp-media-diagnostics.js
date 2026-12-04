#!/usr/bin/env node
// Read-only, local DevTools sampler for a dedicated CEF diagnostic profile.
// URLs are reduced to origin + pathname; request query strings and headers are never written.
const port = Number(process.argv[2] ?? 19378);
const durationSeconds = Number(process.argv[3] ?? 80);
const autoNavigate = process.argv.includes('--navigate');
const pages = await fetch(`http://127.0.0.1:${port}/json/list`).then((r) => r.json());
const page = pages.find((target) => target.type === 'page' && target.url.startsWith('https://www.youtube.com/watch'))
  ?? (autoNavigate ? pages.find((target) => target.type === 'page') : null);
if (!page?.webSocketDebuggerUrl) throw new Error('No YouTube page target from the local CEF DevTools endpoint');
const safeUrl = (value) => {
  try { const url = new URL(value); return `${url.origin}${url.pathname}`; }
  catch { return '<invalid-url>'; }
};
const safeMediaValue = (value) => {
  if (typeof value === 'string') return value.replace(/https?:\/\/[^\s"'<>\\]+/g, (url) => safeUrl(url));
  if (Array.isArray(value)) return value.map(safeMediaValue);
  if (value && typeof value === 'object') return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, safeMediaValue(item)]));
  return value;
};
const ws = new WebSocket(page.webSocketDebuggerUrl);
let nextId = 1;
const pending = new Map();
const requests = new Map();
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
  if (message.method === 'Network.requestWillBeSent' && ['Media', 'XHR', 'Fetch'].includes(message.params.type)) {
    const requestUrl = message.params.request.url;
    const mediaDelivery = message.params.type === 'Media' || /googlevideo\.com|\/videoplayback|youtube\.com\/api\/stats\/(?:playback|qoe|watchtime)/i.test(requestUrl);
    if (!mediaDelivery) return;
    requests.set(message.params.requestId, { url: requestUrl, type: message.params.type, method: message.params.request.method, range: message.params.request.headers?.Range ?? null });
    console.log(JSON.stringify({ kind: 'request', requestType: message.params.type, url: safeUrl(requestUrl), method: message.params.request.method, range: message.params.request.headers?.Range ?? null }));
  } else if (message.method === 'Network.responseReceived' && requests.has(message.params.requestId)) {
    const response = message.params.response;
    console.log(JSON.stringify({ kind: 'response', requestType: requests.get(message.params.requestId).type, url: safeUrl(response.url), status: response.status, mimeType: response.mimeType, protocol: response.protocol, fromDiskCache: response.fromDiskCache, headers: { 'content-length': response.headers['content-length'] ?? null, 'content-range': response.headers['content-range'] ?? null } }));
  } else if (message.method === 'Network.loadingFailed' && requests.has(message.params.requestId)) {
    const req = requests.get(message.params.requestId);
    console.log(JSON.stringify({ kind: 'request_failure', requestType: req.type, url: safeUrl(req.url), method: req.method, error: message.params.errorText, blockedReason: message.params.blockedReason ?? null, canceled: message.params.canceled ?? false }));
  } else if (message.method?.startsWith('Media.')) {
    const params = safeMediaValue(message.params);
    console.log(JSON.stringify({ kind: 'cdp_media_event', method: message.method, playerId: params.playerId ?? null, properties: params.properties ?? null, events: params.events ?? null, messages: params.messages ?? null, errors: params.errors ?? null }));
  }
});
await new Promise((resolve, reject) => {
  ws.addEventListener('open', resolve, { once: true });
  ws.addEventListener('error', reject, { once: true });
});
await send('Runtime.enable');
await send('Network.enable');
await send('Page.enable');
if (!page.url.startsWith('https://www.youtube.com/watch')) {
  await send('Page.navigate', { url: 'https://www.youtube.com/watch?v=aqz-KE-bpKQ' });
  console.log(JSON.stringify({ kind: 'navigation', url: safeUrl('https://www.youtube.com/watch?v=aqz-KE-bpKQ') }));
}
try { await send('Media.enable'); console.log(JSON.stringify({ kind: 'media_domain', enabled: true })); }
catch (error) { console.log(JSON.stringify({ kind: 'media_domain', enabled: false, reason: String(error.message) })); }
const expression = `(() => {
  const v = document.querySelector('video');
  if (!v) return { video: false };
  const q = v.getVideoPlaybackQuality?.();
  const ranges = (r) => Array.from({length:r.length}, (_,i) => [Number(r.start(i).toFixed(2)),Number(r.end(i).toFixed(2))]);
  return { video: true, currentTime:Number(v.currentTime.toFixed(2)), duration:Number.isFinite(v.duration)?Number(v.duration.toFixed(2)):null,
    paused:v.paused, readyState:v.readyState, networkState:v.networkState, videoWidth:v.videoWidth, videoHeight:v.videoHeight,
    error:v.error?{code:v.error.code,message:v.error.message}:null, totalVideoFrames:q?.totalVideoFrames??null,
    droppedVideoFrames:q?.droppedVideoFrames??null, buffered:ranges(v.buffered), seekable:ranges(v.seekable), currentSrcHost:(()=>{try{return new URL(v.currentSrc).host}catch{return ''}})(), currentSrcType:v.currentSrc? v.currentSrc.split('.').pop().split('?')[0]:null,
    videoTracks:v.videoTracks?Array.from(v.videoTracks,t=>({kind:t.kind,label:t.label,selected:t.selected})):null, audioTracks:v.audioTracks?Array.from(v.audioTracks,t=>({kind:t.kind,label:t.label,enabled:t.enabled})):null };
})()`;
const stopAt = Date.now() + durationSeconds * 1000;
let playAttempted = false;
let previousPlayerState = null;
let observedPlaying = false;
try {
  while (Date.now() < stopAt) {
    const result = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
    const state = result.result.value;
    const observedAt = new Date().toISOString();
    if (state?.video && !state.paused) observedPlaying = true;
    if (previousPlayerState?.video && observedPlaying && (state?.error || (state?.paused && previousPlayerState.paused === false))) {
      console.log(JSON.stringify({ kind: 'player_interruption_transition', time: observedAt, before: previousPlayerState, after: state }));
      observedPlaying = false;
    }
    console.log(JSON.stringify({ kind: 'player', time: observedAt, state }));
    previousPlayerState = state;
    if (autoNavigate && !playAttempted && result.result.value?.video) {
      const button = await send('Runtime.evaluate', { expression: `(() => { const b=document.querySelector('.ytp-large-play-button,button[aria-label*="Play"]'); if(!b)return null; const r=b.getBoundingClientRect(); return {x:r.x+r.width/2,y:r.y+r.height/2,width:r.width,height:r.height}; })()`, returnByValue: true });
      const point = button.result.value;
      if (point?.width && point?.height) {
        await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y });
        await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: point.x, y: point.y, button: 'left', clickCount: 1 });
        await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: point.x, y: point.y, button: 'left', clickCount: 1 });
        playAttempted = true;
        console.log(JSON.stringify({ kind: 'play_input', method: 'CDP mouse press/release on visible player button', x: Math.round(point.x), y: Math.round(point.y) }));
      }
    }
    await new Promise((resolve) => setTimeout(resolve, 1000));
  }
} finally { ws.close(); }
