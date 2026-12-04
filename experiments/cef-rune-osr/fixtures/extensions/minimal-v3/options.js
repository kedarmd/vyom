chrome.storage.local.get('marker').then(state => { document.querySelector('#marker').value = state.marker || ''; });
document.querySelector('#save').addEventListener('click', async () => {
  await chrome.storage.local.set({ marker: document.querySelector('#marker').value });
  document.querySelector('#result').textContent = 'saved';
});
