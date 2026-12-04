chrome.storage.local.get(['lastContentUrl', 'messageReceived']).then(state => {
  document.querySelector('#result').textContent = JSON.stringify(state);
});
document.querySelector('#grant').addEventListener('click', async () => {
  try {
    const granted = await chrome.permissions.request({ origins: ['http://optional.vyom.test/*'] });
    document.querySelector('#result').textContent = JSON.stringify({ hostPermissionGranted: granted });
  } catch (error) {
    document.querySelector('#result').textContent = JSON.stringify({ permissionError: error.message });
  }
});
document.querySelector('#revoke').addEventListener('click', async () => {
  const removed = await chrome.permissions.remove({ origins: ['http://optional.vyom.test/*'] });
  const granted = await new Promise(resolve => chrome.permissions.contains({ origins: ['http://optional.vyom.test/*'] }, resolve));
  document.querySelector('#result').textContent = JSON.stringify({ optionalOriginRemoved: removed, optionalOriginGranted: granted });
});
document.querySelector('#probe').addEventListener('click', async () => {
  try {
    const result = await chrome.runtime.sendMessage({ kind: 'probe-optional-host' });
    document.querySelector('#result').textContent = JSON.stringify(result);
  } catch (error) {
    document.querySelector('#result').textContent = JSON.stringify({ ok: false, error: error.message });
  }
});
document.querySelector('#save').addEventListener('click', async () => {
  await chrome.storage.local.set({ popupAction: 'saved' });
  const reply = await chrome.runtime.sendMessage({ kind: 'popup-action' });
  document.querySelector('#result').textContent = JSON.stringify({ saved: true, reply });
});
