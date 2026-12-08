// SPEC-SHARING-MCP R7: the MCP App view. It speaks the MCP Apps postMessage protocol and frames the
// site's embed player for the patch show_patch returned.
export const PLAYER_URI = 'ui://blokdust/player.html';
const PROTOCOL_VERSION = '2026-01-26';

export function playerHtml(site: string): string {
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>BlokDust player</title>
<style>
  html, body { margin: 0; background: #1a1f21; color: #fff4d6; font: 14px/1.4 system-ui, sans-serif; }
  iframe { display: block; width: 100%; aspect-ratio: 16 / 10; border: 0; }
  p { margin: 8px 12px; letter-spacing: .04em; }
  button { background: none; border: 1px solid #fff4d6; color: #fff4d6; padding: 4px 10px; font: inherit; cursor: pointer; }
</style>
</head>
<body>
<iframe id="player" title="BlokDust patch" allow="autoplay" hidden></iframe>
<p id="note">Loading the patch…</p>
<script>
const SITE = ${JSON.stringify(site)};
const PROTOCOL_VERSION = ${JSON.stringify(PROTOCOL_VERSION)};
const player = document.getElementById('player');
const note = document.getElementById('note');
const pending = new Map();
let nextId = 1;

function send(message) {
  window.parent.postMessage({ jsonrpc: '2.0', ...message }, '*');
}
function request(method, params) {
  const id = nextId++;
  send({ id, method, params });
  return new Promise((resolve) => pending.set(id, resolve));
}
function resize() {
  send({ method: 'ui/notifications/size-changed', params: { height: document.documentElement.scrollHeight } });
}
function show(result) {
  const data = result && result.structuredContent;
  if (!data || typeof data.embed !== 'string' || !data.embed.startsWith(SITE + '/embed/')) {
    note.textContent = 'No patch to play.';
    resize();
    return;
  }
  player.src = data.embed;
  player.hidden = false;
  note.textContent = 'Press play, then open it in BlokDust to change it. ';
  const open = document.createElement('button');
  open.textContent = 'OPEN IN BLOKDUST';
  open.addEventListener('click', () => request('ui/open-link', { url: data.link }));
  note.append(open);
  resize();
}

window.addEventListener('message', (event) => {
  if (event.source !== window.parent) return;
  const message = event.data;
  if (!message || message.jsonrpc !== '2.0') return;
  if (message.method === undefined && pending.has(message.id)) {
    pending.get(message.id)(message.result);
    pending.delete(message.id);
    return;
  }
  if (message.method === 'ui/notifications/tool-result') show(message.params);
  else if (message.id !== undefined && message.method) send({ id: message.id, result: {} });
});

request('ui/initialize', {
  appInfo: { name: 'BlokDust player', version: '1.0.0' },
  appCapabilities: {},
  protocolVersion: PROTOCOL_VERSION,
}).then(() => {
  send({ method: 'ui/notifications/initialized', params: {} });
  resize();
});
</script>
</body>
</html>
`;
}
