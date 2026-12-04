chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (message.kind === 'content-script') {
    chrome.storage.local.set({ lastContentUrl: message.url, sourceTabId: sender.tab?.id ?? null, messageReceived: true }).then(() => sendResponse({ ok: true }));
    return true;
  }
  if (message.kind === 'probe-optional-host') {
    chrome.storage.local.get('sourceTabId').then(({ sourceTabId }) => {
      if (!Number.isInteger(sourceTabId)) {
        sendResponse({ ok: false, stage: 'setup', error: 'No source tab ID recorded by the required-origin content script' });
        return;
      }
      chrome.scripting.executeScript({
        target: { tabId: sourceTabId },
        func: () => {
          document.documentElement.dataset.vyomOptionalPermissionProbe = 'executed';
          return location.href;
        },
      }).then((results) => sendResponse({ ok: true, stage: 'injected', result: results[0]?.result ?? null }))
        .catch((error) => sendResponse({ ok: false, stage: 'injection-denied', error: error.message }));
    });
    return true;
  }
  sendResponse({ ok: true, kind: message.kind });
});
