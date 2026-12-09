// The MCP App view. It speaks the MCP Apps postMessage protocol and frames the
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
  [hidden] { display: none; }
  p { margin: 8px 12px; letter-spacing: .04em; }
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
let hostOpensLinks = false;

function send(message) {
  window.parent.postMessage({ jsonrpc: '2.0', ...message }, '*');
}
function request(method, params) {
  const id = nextId++;
  send({ id, method, params });
  return new Promise((resolve) => pending.set(id, resolve));
}
let sentHeight = 0;
function resize() {
  const height = Math.ceil(document.body.getBoundingClientRect().height);
  if (height === sentHeight) return;
  sentHeight = height;
  send({ method: 'ui/notifications/size-changed', params: { height } });
}
function show(result) {
  const data = result && result.structuredContent;
  if (!data || typeof data.embed !== 'string' || !data.embed.startsWith(SITE + '/embed/')) {
    note.textContent = 'No patch to play.';
    resize();
    return;
  }
  const embed = new URL(data.embed);
  if (hostOpensLinks) embed.searchParams.set('open', 'player');
  player.src = embed.href;
  player.hidden = false;
  note.remove();
  resize();
}

window.addEventListener('message', (event) => {
  if (event.source === player.contentWindow) {
    const url = event.data && event.data.type === 'blokdust:open-link' && event.data.url;
    if (typeof url === 'string' && url.startsWith(SITE + '/')) request('ui/open-link', { url });
    return;
  }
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
}).then((result) => {
  hostOpensLinks = Boolean(result && result.hostCapabilities && result.hostCapabilities.openLinks);
  send({ method: 'ui/notifications/initialized', params: {} });
  resize();
  new ResizeObserver(resize).observe(document.body);
});
</script>
</body>
</html>
`;
}
