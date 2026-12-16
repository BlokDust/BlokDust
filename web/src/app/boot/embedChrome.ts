import { track, flushAnalytics } from '../../analytics/client.ts';
import { overlay } from '../engine/snapshots.ts';
import { afterStart } from '../model/engineLink.ts';
import { scene } from '../scene/scene.ts';
import { begun } from './startAudio.ts';

const OPEN_LINK_MESSAGE = 'blokdust:open-link';
const opensThroughPlayer = new URLSearchParams(location.search).get('open') === 'player';
let pauseRequestedWhileStarting = false;
let pausePlaying = (): void => {
  if (begun) pauseRequestedWhileStarting = true;
};

// Embed player chrome (SHARING-0002): a play overlay and a link to the full app, over the stage.
export function setupEmbedChrome(id: string, title: string): void {
  const base =
    document.querySelector<HTMLMetaElement>('meta[name="blokdust-base"]')?.content ??
    new URL('.', document.baseURI).href.replace(/\/$/, '');
  const overlay = document.getElementById('start');
  if (overlay) overlay.style.background = 'rgb(26 31 33 / 0.6)';
  if (overlay)
    overlay.innerHTML = `<span style="display:grid;place-items:center;gap:10px;transform:translateY(10px)"><svg width="56" height="56" viewBox="0 0 56 56" aria-hidden="true"><circle cx="28" cy="28" r="27" fill="none" stroke="currentColor" stroke-width="2"/><path d="M22 17 L40 28 L22 39 Z" fill="currentColor"/></svg><span style="font:300 18px Dosis, system-ui, sans-serif;letter-spacing:.12em">${title ? title.toUpperCase().replace(/[<&>]/g, '') : 'PLAY'}</span></span>`;
  const link = document.createElement('a');
  link.href = `${base}/?c=${id}${title ? `&t=${encodeURI(title)}` : ''}`;
  link.target = '_blank';
  link.rel = 'noopener';
  link.textContent = 'OPEN IN BLOKDUST ↗';
  link.id = 'open-in-blokdust';
  link.addEventListener('click', (event) => {
    pausePlaying();
    track('embed_opened_full');
    flushAnalytics(true);
    if (!opensThroughPlayer) return;
    event.preventDefault();
    window.parent.postMessage({ type: OPEN_LINK_MESSAGE, url: link.href }, '*');
  });
  link.style.cssText =
    'position:fixed;right:10px;bottom:8px;z-index:4;color:#fff4d6;opacity:.75;font:400 11px Dosis, system-ui, sans-serif;letter-spacing:.1em;text-decoration:none';
  const larger = document.createElement('style');
  larger.textContent =
    '@media (min-width:600px){#open-in-blokdust{right:14px!important;bottom:13px!important;font-size:15px!important}#pause-blokdust{left:11px!important;bottom:11px!important}#pause-blokdust svg{width:15px;height:15px}}';
  document.head.appendChild(larger);
  document.body.appendChild(link);
  afterStart.push(setupPause);
}

function setupPause(): void {
  const pauseButton = pauseIcon();
  let paused = false;
  const play = () => {
    paused = false;
    overlay.remove();
    scene.setWorldPower(true);
    document.body.appendChild(pauseButton);
  };
  const pause = () => {
    paused = true;
    scene.setWorldPower(false);
    pauseButton.remove();
    document.getElementById('stage')?.after(overlay);
  };
  pausePlaying = () => {
    if (!paused) pause();
  };
  pauseButton.addEventListener('click', pause);
  overlay.addEventListener('click', () => {
    if (paused) play();
  });
  window.addEventListener(
    'keydown',
    (event) => {
      if (event.code !== 'Space' || event.repeat || event.metaKey || event.ctrlKey) return;
      event.preventDefault();
      event.stopPropagation();
      if (paused) play();
      else pause();
    },
    true,
  );
  if (pauseRequestedWhileStarting) pause();
  else document.body.appendChild(pauseButton);
}

function pauseIcon(): HTMLButtonElement {
  const button = document.createElement('button');
  button.id = 'pause-blokdust';
  button.title = 'Pause';
  button.setAttribute('aria-label', 'Pause');
  button.innerHTML =
    '<svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M2 0V10M8 0V10" stroke="currentColor" stroke-width="2"/></svg>';
  button.style.cssText =
    'position:fixed;left:6px;bottom:6px;z-index:4;padding:4px;border:0;background:none;color:#fff4d6;opacity:.75;cursor:pointer;line-height:0;transition:transform .1s';
  button.addEventListener('pointerenter', () => (button.style.transform = 'scale(1.2)'));
  button.addEventListener('pointerleave', () => (button.style.transform = ''));
  return button;
}
