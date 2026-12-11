// Daydream's documentation site: the Markdown in docs/ built by VitePress and published to
// GitHub Pages by .github/workflows/docs.yml. The pages stay plain Markdown, so they read the
// same on GitHub and in a release's docs/ folder. Run it locally: cd docs && npm ci && npm run dev.
import path from 'node:path';
import { defineConfig } from 'vitepress';

const REPO = 'https://github.com/jnfisher/daydream';

/** A link out of docs/ (the README, a script, UPSTREAM.md) goes to that file on GitHub. */
function outOfDocs(href: string, page: string): string | null {
  if (/^[a-z]+:|^#|^\//i.test(href)) return null;
  const [file, hash] = href.split('#');
  const target = path.posix.normalize(path.posix.join(path.posix.dirname(page), file));
  if (!target.startsWith('../')) return null;
  return `${REPO}/blob/main/${target.slice(3)}${hash ? `#${hash}` : ''}`;
}

export default defineConfig({
  title: 'Daydream',
  description: 'How to build and change MajorMUD 1.11p worlds with Daydream, step by step.',
  lang: 'en-US',
  base: '/daydream/',
  cleanUrls: true,
  lastUpdated: true,
  // notes for whoever works on Daydream itself, not for builders
  srcExclude: ['approach.md', 'dat-writer.md', 'overnight-summary.md', 'tele-arena-area-retro.md', 'README.md'],
  // links out of docs/ are sent to GitHub by the markdown rule below
  ignoreDeadLinks: [/(^|\/)\.\.\//],
  markdown: {
    config: (md) => {
      md.core.ruler.push('links-out-of-docs', (state) => {
        const page: string = state.env.relativePath ?? '';
        for (const t of state.tokens)
          for (const c of t.children ?? [])
            if (c.type === 'link_open') {
              const out = outOfDocs(c.attrGet('href') ?? '', page);
              if (out) c.attrSet('href', out);
            }
      });
    },
  },
  head: [['link', { rel: 'icon', href: '/daydream/reverie.svg' }]],
  themeConfig: {
    logo: '/reverie.svg',
    nav: [
      { text: 'How-to guides', link: '/how-to/' },
      { text: 'Reference', link: '/guide' },
      { text: 'Download', link: 'https://github.com/jnfisher/daydream/releases/latest' },
    ],
    sidebar: [
      {
        text: 'How-to guides',
        items: [
          { text: 'All guides', link: '/how-to/' },
          { text: 'Quick start', link: '/how-to/quick-start' },
          { text: 'Experience and gold', link: '/how-to/experience-and-gold' },
          { text: 'Make a new item', link: '/how-to/new-item' },
          { text: 'Change classes and races', link: '/how-to/classes-and-races' },
          { text: 'Build a new area', link: '/how-to/build-area' },
          { text: 'Add a monster', link: '/how-to/add-monster' },
          { text: 'Groups and indexes', link: '/how-to/groups-and-indexes' },
        ],
      },
      {
        text: 'Reference',
        items: [
          { text: 'The full guide', link: '/guide' },
          { text: 'The test stack', link: '/stack' },
          { text: 'Reach it over Tailscale', link: '/deploy-tailnet' },
          { text: 'Reach it from the internet', link: '/deploy-funnel' },
          { text: 'Working on Daydream', link: '/development' },
        ],
      },
    ],
    socialLinks: [{ icon: 'github', link: 'https://github.com/jnfisher/daydream' }],
    search: { provider: 'local' },
    editLink: { pattern: 'https://github.com/jnfisher/daydream/edit/main/docs/:path', text: 'Change this page on GitHub' },
    outline: { level: [2, 3] },
    footer: { message: 'MIT licensed. Made for MajorMUD 1.11p builders.' },
  },
});
