// The how-to guides (docs/how-to, published by .github/workflows/docs.yml). Links to them open
// in a new tab; in the desktop app, the window hands any page that isn't Daydream's own to the
// system's browser (bin/daydream-desktop), so the guides never open inside the editor.

/** The guides' front page. */
export const GUIDE_URL = 'https://jnfisher.github.io/daydream/';

/** The five-minute quick start. */
export const QUICK_START_URL = `${GUIDE_URL}how-to/quick-start`;

/** Opens `url` (one of the above) beside Daydream. */
export function openGuide(url: string = GUIDE_URL): void {
  window.open(url, '_blank', 'noopener');
}
