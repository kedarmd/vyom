chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (message.kind === 'content-script') {
    chrome.storage.local.set({ lastContentUrl: message.url, messageReceived: true }).then(() => sendResponse({ ok: true }));
    return true;
  }
  sendResponse({ ok: true, kind: message.kind });
});
