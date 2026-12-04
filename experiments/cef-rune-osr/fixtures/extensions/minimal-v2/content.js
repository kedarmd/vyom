document.documentElement.dataset.vyomExtensionFixture = 'mv2-content-script-ran';
const marker = document.createElement('aside');
marker.textContent = 'Vyom MV2 content script ran';
marker.style.cssText = 'position:fixed;z-index:2147483647;top:8px;left:8px;padding:8px;background:#173;color:#fff;font:14px sans-serif';
document.documentElement.append(marker);
chrome.runtime.sendMessage({ kind: 'content-script', url: location.href });
