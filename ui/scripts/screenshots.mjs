// The pictures of the README and the design doc (docs/images), taken from the demo data in a real
// browser, so they can be made again in one go when the windows change:
//
//   npm run build && node scripts/screenshots.mjs          # all of them
//   node scripts/screenshots.mjs connections               # only the ones whose name has a word
//
// The pictures are dark, as most people see CargoFrame, but the window's light one for the README's
// light theme. Each picture: its file, the window size, the theme, the address and the steps that bring the
// state up (the steps of overflow-check.mjs: click a role and name, or a text). capture-recording.png
// is not among them: a headless browser cannot play the clip, so it was taken from the app itself.
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { preview } from 'vite';
import { chromium } from 'playwright-core';

const OUT = fileURLToPath(new URL('../../docs/images/', import.meta.url));

const SHOTS = [
  {
    // New connection: one list, like a store (#99), with a starred service and a downloaded one
    file: 'connections.png', w: 1100, h: 900, scheme: 'dark', path: 'settings.html?page=connections/new',
    steps: [['role', 'button', 'Add Jira to favourites'], ['role', 'button', 'Download'], ['text', 'GitLab is ready']],
  },
  // two accounts of one service, the second open (#101)
  {
    file: 'connections-accounts.png', w: 1100, h: 820, scheme: 'dark', path: 'settings.html?page=connections&demo=accounts',
    steps: [['role', 'tab', 'Studio'], ['role', 'button', 'Edit']],
  },
  { file: 'preferences.png', w: 1100, h: 720, scheme: 'dark', path: 'settings.html?page=preferences' },
  { file: 'settings-dark.png', w: 1100, h: 720, scheme: 'dark', path: 'settings.html?page=system' },
  {
    file: 'layout-builder.png', w: 1760, h: 860, scheme: 'dark', path: 'settings.html?page=layouts',
    steps: [['role', 'button', 'Start from a template'], ['role', 'button', 'Use']],
  },
  { file: 'trigger-form.png', w: 1100, h: 760, scheme: 'dark', path: 'settings.html?page=triggers', steps: [['role', 'button', 'Add a shortcut']] },
  {
    file: 'data-values.png', w: 1140, h: 860, scheme: 'dark', path: 'settings.html?page=rules',
    steps: [['role', 'button', 'New value: select it in a file'], ['text', 'Spawned']],
  },
  {
    file: 'check-this-pc.png', w: 1100, h: 1000, scheme: 'dark', path: 'settings.html?page=system',
    steps: [['text', 'Describe CargoFrame in a capture of its own windows'], ['role', 'button', 'Set up the bug report'], ['role', 'button', 'Check this PC'], ['top', 'Debug mode']],
  },
  { file: 'capture-light.png', w: 1280, h: 800, scheme: 'light', path: 'capture.html' },
  { file: 'capture-dark.png', w: 1280, h: 800, scheme: 'dark', path: 'capture.html' },
];

const only = process.argv.slice(2);
const chrome =
  process.env.CHROME ||
  ['/usr/bin/google-chrome', '/usr/bin/google-chrome-stable', '/usr/bin/chromium', '/usr/bin/chromium-browser'].find((p) => existsSync(p));
if (!chrome) {
  console.error('screenshots: no Chrome found (set CHROME=/path/to/chrome)');
  process.exit(2);
}
const server = await preview({ preview: { port: 4183, strictPort: true }, logLevel: 'silent' });
const base = 'http://127.0.0.1:4183/';
const browser = await chromium.launch({ executablePath: chrome, args: ['--no-sandbox'] });
try {
  for (const s of SHOTS) {
    if (only.length && !only.some((w) => s.file.includes(w))) continue;
    const page = await browser.newPage({ viewport: { width: s.w, height: s.h }, colorScheme: s.scheme });
    await page.addInitScript(() => localStorage.setItem('cargoframe.tour.done', '1'));
    await page.goto(base + s.path);
    await page.waitForLoadState('networkidle');
    await page.waitForTimeout(400);
    for (const [kind, a, b] of s.steps ?? []) {
      if (kind === 'role') await page.getByRole(a, { name: b }).first().click({ timeout: 5000 });
      else if (kind === 'top') await page.getByText(a, { exact: true }).first().evaluate((e) => e.scrollIntoView({ block: 'start' }));
      else await page.getByText(a).first().click({ timeout: 5000 });
      await page.waitForTimeout(400);
    }
    // nothing focused or hovered in a picture
    await page.mouse.move(0, 0);
    await page.evaluate(() => document.activeElement instanceof HTMLElement && document.activeElement.blur());
    await page.waitForTimeout(300);
    await page.screenshot({ path: OUT + s.file });
    console.log(`docs/images/${s.file}`);
    await page.close();
  }
} finally {
  await browser.close();
  server.httpServer.close();
}
