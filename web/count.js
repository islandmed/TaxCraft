// Anonymous visit counts: adds one to a daily total. No ID, no cookie, nothing from the return.
// The only thing kept in the browser is the date of the last visit, so one person isn't counted twice.
if (/(^|\.)taxcraft\.app$/.test(location.hostname) && !navigator.globalPrivacyControl && navigator.doNotTrack !== '1') {
  const count = (names) => fetch('/api/count', { method: 'POST', body: names, keepalive: true }).catch(() => {});
  const now = new Date(), day = now.toISOString().slice(0, 10);
  const monday = new Date(now - ((now.getUTCDay() + 6) % 7) * 864e5).toISOString().slice(0, 10);
  // "open" means the tax app itself was opened, not only the front page
  const names = location.pathname.startsWith('/app') ? ['open'] : [];
  try {
    const last = localStorage.getItem('tc_last_visit') || '';
    if (last < day) names.push('day');
    if (last < monday) names.push('week');
    if (last.slice(0, 7) < day.slice(0, 7)) names.push('month');
    localStorage.setItem('tc_last_visit', day);
  } catch { /* storage blocked: count the visit only */ }
  if (names.length) count(names.join(','));
  const beat = () => { if (document.visibilityState === 'visible') count('beat'); };
  beat();
  setInterval(beat, 60000);
  addEventListener('tc-slip', () => count('slip'));
  addEventListener('tc-pdf', () => count('pdf'));
}
