chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (message.kind === 'content-script') {
    chrome.storage.local.set({ lastContentUrl: message.url, messageReceived: true });
  }
  sendResponse({ ok: true, kind: message.kind });
  return true;
});
