// Adds one to anonymous daily totals. Stores no IP address, ID or tax data.
const NAMES = new Set(['open', 'day', 'week', 'month', 'slip', 'pdf']);

export async function onRequestPost({ request, env }) {
  if (request.headers.get('Origin') !== new URL(request.url).origin) return new Response(null, { status: 403 });
  if (Number(request.headers.get('Content-Length') || 0) > 64) return new Response(null, { status: 413 });
  const names = [...new Set((await request.text()).slice(0, 64).split(','))];
  const day = new Date().toISOString().slice(0, 10);
  const add = env.DB.prepare('INSERT INTO counts (day, name, n) VALUES (?1, ?2, 1) ON CONFLICT (day, name) DO UPDATE SET n = n + 1');
  const rows = names.filter((n) => NAMES.has(n)).map((n) => add.bind(day, n));
  if (names.includes('day')) rows.push(add.bind(day, `country:${request.cf?.country || 'XX'}`));
  if (names.includes('beat')) {
    const minute = Math.floor(Date.now() / 60000);
    rows.push(env.DB.prepare('INSERT INTO active (minute, n) VALUES (?1, 1) ON CONFLICT (minute) DO UPDATE SET n = n + 1').bind(minute));
    // Only the last day of activity is kept
    if (minute % 60 === 0) rows.push(env.DB.prepare('DELETE FROM active WHERE minute < ?1').bind(minute - 1440));
  }
  if (rows.length) await env.DB.batch(rows);
  return new Response(null, { status: 204 });
}
