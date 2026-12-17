// What the NMR database export calls its file.

/** The world's name made fit for a file name, and the day: `Stock-1.11p-2026-12-17.mdb`. */
export function exportName(world: string, when: Date, ext: string): string {
  const name =
    world
      .trim()
      .replace(/[^A-Za-z0-9._-]+/g, '-')
      .replace(/^[-.]+|[-.]+$/g, '') || 'world';
  const pad = (n: number) => String(n).padStart(2, '0');
  const day = `${when.getFullYear()}-${pad(when.getMonth() + 1)}-${pad(when.getDate())}`;
  return `${name}-${day}.${ext}`;
}
