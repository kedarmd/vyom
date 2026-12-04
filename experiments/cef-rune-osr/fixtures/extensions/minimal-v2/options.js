chrome.storage.local.get('marker', state => { document.querySelector('#marker').value = state.marker || ''; });
document.querySelector('#save').addEventListener('click', () => chrome.storage.local.set({ marker: document.querySelector('#marker').value }, () => {
  document.querySelector('#result').textContent = 'saved';
}));
