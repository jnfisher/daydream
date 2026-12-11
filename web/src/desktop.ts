// The desktop app's native dialogs (crates/daydream-server/src/desktop.rs). In the app, the
// server can show a folder picker and a save dialog; in a browser there is neither, and
// saving falls back to the browser's download.

const HEADER = { 'x-daydream-desktop': '1' };

let inApp: Promise<boolean> | null = null;
let known = false;

/** Whether Daydream runs as the desktop app (`/api/health` says `desktop: true`). */
export function isDesktop(): Promise<boolean> {
  inApp ??= fetch('/api/health')
    .then((r) => (r.ok ? r.json() : {}))
    .then((h: { desktop?: boolean }) => (known = h.desktop === true))
    .catch(() => false);
  return inApp;
}

/** The same, at once: false until `/api/health` has answered (asked as this module loads). */
export const inDesktopApp = (): boolean => known;

void isDesktop();

async function answer(res: Response): Promise<string | null> {
  const body = (await res.json().catch(() => ({}))) as { path?: string | null; error?: string };
  if (!res.ok) throw new Error(body.error ?? `${res.status} ${res.statusText}`);
  return body.path ?? null;
}

/** A folder the person picks in the app's folder picker; null when they cancel. */
export async function pickFolder(title = 'Choose a game folder'): Promise<string | null> {
  const res = await fetch(`/api/desktop/pick-folder?title=${encodeURIComponent(title)}`, { method: 'POST', headers: HEADER });
  return answer(res);
}

/**
 * Saves `blob` as a file suggested as `name`: in the app, where the person picks in a save
 * dialog; in a browser, as a download. The path it went to (in the app), `name` (in a
 * browser), or null when the person cancelled.
 */
export async function saveFile(blob: Blob, name: string): Promise<string | null> {
  if (await isDesktop()) {
    const res = await fetch(`/api/desktop/save?name=${encodeURIComponent(name)}`, { method: 'POST', headers: HEADER, body: blob });
    return answer(res);
  }
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = name;
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 10_000);
  return name;
}
