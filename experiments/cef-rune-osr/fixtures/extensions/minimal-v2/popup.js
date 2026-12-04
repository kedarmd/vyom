chrome.storage.local.get(['lastContentUrl', 'messageReceived'], state => {
  document.querySelector('#result').textContent = JSON.stringify(state);
});
document.querySelector('#save').addEventListener('click', () => {
  chrome.storage.local.set({ popupAction: 'saved' }, () => {
    chrome.runtime.sendMessage({ kind: 'popup-action' }, reply => {
      document.querySelector('#result').textContent = JSON.stringify({ saved: true, reply });
    });
  });
});
