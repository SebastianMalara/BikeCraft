import init from '/pilot-generated.js';
// Only the sleeve experiment consumes Studio's large-text preference; its
// document and language remain independent. Denied or malformed storage is safe.
if (location.pathname === '/pilot-seat-sleeve') {
  const applyLargeText = () => {
    let enabled = false;
    try {
      const saved = JSON.parse(localStorage.getItem('bikecraft:preferences:v1'));
      enabled = saved !== null && !Array.isArray(saved) && typeof saved === 'object' &&
        saved.preferences_version === 1 && saved.large_text === true;
    } catch { /* Use the ordinary size if storage cannot be read. */ }
    document.documentElement.dataset.largeText = String(enabled);
  };
  applyLargeText();
  addEventListener('storage', event => {
    if (event.key === 'bikecraft:preferences:v1' || event.key === null) applyLargeText();
  });
}
init().catch(() => { document.body.textContent = 'Il prototipo non è disponibile. Ricompila e ricarica.'; });
