chrome.storage.local.get(['lastContentUrl', 'messageReceived']).then(state => {
  document.querySelector('#result').textContent = JSON.stringify(state);
});
document.querySelector('#grant').addEventListener('click', async () => {
  try {
    const granted = await chrome.permissions.request({ origins: ['http://127.0.0.1/*'] });
    document.querySelector('#result').textContent = JSON.stringify({ hostPermissionGranted: granted });
  } catch (error) {
    document.querySelector('#result').textContent = JSON.stringify({ permissionError: error.message });
  }
});
document.querySelector('#save').addEventListener('click', async () => {
  await chrome.storage.local.set({ popupAction: 'saved' });
  const reply = await chrome.runtime.sendMessage({ kind: 'popup-action' });
  document.querySelector('#result').textContent = JSON.stringify({ saved: true, reply });
});
