// The account the iPad app sent to the website to be deleted. Stored, as iOS may close the app
// before its user comes back.
const STORAGE_KEY = 'blokdust.sentToWebsite';
let sent: string | null = null;

/** Tells sign-ins apart without storing the key, which only the native side keeps. */
const keyEnding = (key: string) => key.slice(-6);

export function remember(key: string, id: string): void {
  sent = `${keyEnding(key)} ${id}`;
  try {
    localStorage.setItem(STORAGE_KEY, sent);
  } catch {
    /* storage full or off: remembered until the app closes */
  }
}

function stored(): string | null {
  try {
    return localStorage.getItem(STORAGE_KEY);
  } catch {
    return null;
  }
}

/** The account sent to the website while signed in with `key`. */
export function accountOf(key: string): string | null {
  const [ending, id] = (sent ?? stored() ?? '').split(' ');
  return id && ending === keyEnding(key) ? id : null;
}

export function forget(): void {
  sent = null;
  try {
    localStorage.removeItem(STORAGE_KEY);
  } catch {
    /* nothing was stored */
  }
}
