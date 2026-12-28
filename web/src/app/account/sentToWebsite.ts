// The account the iPad app sent to the website to be deleted. Stored, as iOS may close the app
// before its user comes back.
const STORAGE_KEY = 'blokdust.sentToWebsite';
let sent: string | null = null;

export function remember(id: string): void {
  sent = id;
  try {
    localStorage.setItem(STORAGE_KEY, id);
  } catch {
    /* storage full or off: remembered until the app closes */
  }
}

export function accountId(): string | null {
  try {
    return sent ?? localStorage.getItem(STORAGE_KEY);
  } catch {
    return sent;
  }
}

export function forget(): void {
  sent = null;
  try {
    localStorage.removeItem(STORAGE_KEY);
  } catch {
    /* nothing was stored */
  }
}
