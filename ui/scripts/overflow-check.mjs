// The overflow check: a real browser (the system's Chrome) opens every Settings page and the
// CargoFrame window with the demo data, at the smallest size the app allows and at a large one,
// light and dark, and fails when something sticks out of the box it sits in, or a page scrolls
// sideways. Layout bugs of that kind (a name box past its card, a list cut by the block under it)
// reached the owner before this; behaviour tests cannot see them.
//
//   node scripts/overflow-check.mjs            # after `npm run build`
//   CHROME=/path/to/chrome node scripts/overflow-check.mjs
//
// A problem is printed as: page, size, theme, the element, the box it should stay in, by how much.
//
// It also fails when a page asks for a file the build does not have (a 404 here): in the app,
// Tauri answers such a request with "ERROR tauri::manager: asset not found" in the log, as
// Windows' web view did for `/favicon.ico` on every window it opened before 0.7.3.
//
// And it runs axe (the WCAG 2.1 A and AA rules) on every view at the small size, light and dark:
// a button without a name, a label that is not the one read aloud, text too faint to read (0.9.4).
import { existsSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { preview } from 'vite';
import { chromium } from 'playwright-core';

const SETTINGS = { w: 960, h: 600 }; // app/src/windowing.rs MIN_SETTINGS_WIDTH/HEIGHT
const CAPTURE = { w: 640, h: 420 }; // the CargoFrame window's minimum size
const LARGE = { w: 1440, h: 900 };

/** Each page and state checked: a path, and the steps that bring the state up. */
const VIEWS = [
  { name: 'Connections', path: 'settings.html?page=connections' },
  // a card open in place, its settings saved as they are typed (#91); Delete at the end of its last row (#101)
  { name: 'Connections, a card open', path: 'settings.html?page=connections/new', steps: [['role', 'button', 'Install Jira']] },
  // two accounts of one service: the tabs of its card, then a third being added (#101)
  { name: 'Connections, two accounts', path: 'settings.html?page=connections&demo=accounts' },
  { name: 'Connections, adding an account', path: 'settings.html?page=connections&demo=accounts', steps: [['role', 'button', 'Edit'], ['role', 'button', 'Add account']] },
  // your own API on one line, the search and the sort, then one list: built in and to download (#99)
  { name: 'New connection', path: 'settings.html?page=connections/new' },
  // a downloaded connector: its row with Uninstall, then its card with its own settings, token and guide
  {
    name: 'Connections, a downloaded connector open',
    path: 'settings.html?page=connections/new',
    steps: [['role', 'button', 'Download'], ['text', 'GitLab is ready'], ['role', 'button', /Opens an issue in the project you pick/]],
  },
  { name: 'Layouts', path: 'settings.html?page=layouts' },
  { name: 'Layout builder', path: 'settings.html?page=layouts', steps: [['role', 'button', 'Start from a template'], ['role', 'button', 'Use']] },
  { name: 'Layout builder, a screenshot\'s tools, two turned off', path: 'settings.html?page=layouts', steps: [['role', 'button', 'Start from a template'], ['role', 'button', 'Use'], ['focus', '[aria-roledescription=block][aria-label^="Screenshot"]'], ['role', 'button', /^Hide/], ['role', 'button', /^Read text/]] },
  // the gear beside the name: how other programs fill this layout, the whole call (#172)
  { name: 'Layout builder, other programs', path: 'settings.html?page=layouts', steps: [['role', 'button', 'Start from a template'], ['role', 'button', 'Use'], ['role', 'button', 'Other programs'], ['text', 'Other programs can fill this layout']] },
  { name: 'Fill a field', path: 'settings.html?page=layouts/fields', steps: [['role', 'button', 'Fill a field']] },
  { name: 'Shortcuts', path: 'settings.html?page=triggers' },
  { name: 'Shortcuts, the sidebar folded to its icons', path: 'settings.html?page=triggers&demo=shortcuts', steps: [['role', 'button', 'Fold the sidebar to its icons']] },
  { name: 'Layouts, a dropdown on a Jira field picked by name', path: 'settings.html?page=layouts&demo=jira', steps: [['pick', 'select', 'Bug report'], ['text', 'Platform'], ['role', 'combobox', 'Field']] },
  // tabs with a block in their top right corner, and a Components box per project: its "Shown" (0.9.3)
  { name: 'Layouts, a box shown for some projects', path: 'settings.html?page=layouts&demo=jira', steps: [['pick', 'select', 'Ticket in tabs'], ['text', 'OOP, KAN']] },
  { name: 'Shortcuts, editing one in its card', path: 'settings.html?page=triggers&demo=shortcuts', steps: [['role', 'button', 'Edit']] },
  { name: 'Shortcuts, a new one', path: 'settings.html?page=triggers&demo=shortcuts', steps: [['role', 'button', 'Add a shortcut']] },
  { name: 'Data parsing', path: 'settings.html?page=rules' },
  { name: 'New value', path: 'settings.html?page=rules', steps: [['role', 'button', 'New value: select it in a file']] },
  // a word clicked in the file: the panel with the value's name, how it is found, what each file gives
  { name: 'New value, a selection', path: 'settings.html?page=rules', steps: [['role', 'button', 'New value: select it in a file'], ['text', 'Spawned']] },
  { name: 'Recording', path: 'settings.html?page=video' },
  { name: 'Preferences', path: 'settings.html?page=preferences' },
  // typing by voice on, one model downloaded, the others to download (#182); the backgrounds' five steps
  { name: 'Preferences, typing by voice on', path: 'settings.html?page=preferences&voice=1', steps: [['text', 'Downloaded']] },
  { name: 'Files & backup', path: 'settings.html?page=files' },
  { name: 'System', path: 'settings.html?page=system' },
  // debug mode on, the bug report set up, this PC checked: the longest System page
  {
    name: 'System, debug mode',
    path: 'settings.html?page=system',
    steps: [['text', 'Describe CargoFrame in a capture of its own windows'], ['role', 'button', 'Set up the bug report'], ['role', 'button', 'Check this PC']],
  },
  // set by an organisation: the chip in place of Edit and Delete, the locked switches
  { name: 'Connections, managed', path: 'settings.html?page=connections&managed=1' },
  { name: 'Shortcuts, managed', path: 'settings.html?page=triggers&managed=1' },
  { name: 'System, managed', path: 'settings.html?page=system&managed=1' },
  { name: 'CargoFrame window', path: 'capture.html', capture: true },
  { name: 'CargoFrame window, hiding a part', path: 'capture.html', capture: true, steps: [['role', 'button', 'Hide']] },
  { name: 'CargoFrame window, selecting marks', path: 'capture.html', capture: true, steps: [['role', 'button', 'Select']] },
  // one press to Jira and Discord, the second failed: the line, both icons, then each one's details (#134, #137)
  { name: 'CargoFrame window, sent to two places, one did not go', path: 'capture.html?also=discord&share=part', capture: true, steps: [['role', 'button', /^Share/], ['role', 'button', 'What did not go']] },
  { name: 'CargoFrame window, what was sent', path: 'capture.html?also=discord,reddit&share=sent', capture: true, steps: [['role', 'button', /^Share/], ['role', 'button', 'What was sent']] },
  // one Jira dropdown for the project, its issue type and the parent (#136)
  { name: 'CargoFrame window, a Jira path', path: 'capture.html?demo=jira-path', capture: true },
  // a value of this capture searched for a formatted text (#168)
  { name: 'CargoFrame window, a value to put in a text', path: 'capture.html', capture: true, steps: [['role', 'button', 'Put a value of this capture in the text']] },
  // a Components box per project: one shown, the other's row taking no room, then the other (0.9.3)
  ...['OOPSIES (OOP)', 'Kanban (KAN)'].map((project) => ({
    name: `CargoFrame window, a box per project, ${project}`,
    path: `capture.html?demo=jira-path&blocks=${encodeURIComponent(JSON.stringify([
      { id: 'proj', type: 'dropdown', rect: { x: 6, y: 0, w: 6, h: 1 }, title: 'Project', source: { type: 'web_api', connection_id: 'jira', options_id: 'projects' }, deeper: [{ list: 'issue_types', field: 'issuetype' }] },
      { id: 'comp-oop', type: 'tags', rect: { x: 6, y: 1, w: 6, h: 1 }, title: 'Components', tags: [], shown_when: { block: 'proj', any_of: ['OOP'] } },
      { id: 'comp-kan', type: 'tags', rect: { x: 6, y: 2, w: 6, h: 1 }, title: 'Components', tags: [], shown_when: { block: 'proj', any_of: ['KAN'] } },
      { id: 'desc', type: 'text', rect: { x: 6, y: 3, w: 6, h: 3 }, title: 'Description', placement: 'above', role: 'plain', default_text: '' },
      { id: 'shot', type: 'screenshot', rect: { x: 0, y: 0, w: 6, h: 6 } },
      { id: 'send', type: 'sharing_button', rect: { x: 6, y: 6, w: 6, h: 1 }, label: 'Send to Jira', connection_id: 'jira', prompt_block_id: null, mappings: [], on_success: 'close_window' },
    ]))}`,
    capture: true,
    steps: [['pick', 'select', project]],
  })),
  // its steps one under the other (#145), and a new parent with the box for its name (#146)
  { name: 'CargoFrame window, a Jira path, stacked', path: 'capture.html?demo=jira-path&stacked=1', capture: true },
  { name: 'CargoFrame window, a new parent to name', path: 'capture.html?demo=jira-path', capture: true, steps: [['role', 'combobox', 'Parent issue'], ['role', 'option', 'New parent issue']] },
  // the button held back: what is missing in the header, its details open (#150)
  // the microphone on, saying a field must be clicked first (#182)
  { name: 'CargoFrame window, typing by voice', path: 'capture.html?voice=1', capture: true, steps: [['role', 'button', 'Type by voice'], ['text', 'Click a field, then speak']] },
  { name: 'CargoFrame window, what is missing', path: 'capture.html?held=1', capture: true, steps: [['role', 'button', 'What is missing']] },
  { name: 'CargoFrame window, a share that failed', path: 'capture.html?share=fail', capture: true, steps: [['role', 'button', /^Share/], ['role', 'button', 'What did not go']] },
  // an error longer than the header: cut on the line, whole in the details, never wider than the window (#153)
  { name: 'CargoFrame window, a long error', path: 'capture.html?share=fail-long', capture: true, steps: [['role', 'button', /^Share/]] },
  { name: 'CargoFrame window, a long error, its details', path: 'capture.html?share=fail-long', capture: true, steps: [['role', 'button', /^Share/], ['role', 'button', 'What did not go']] },
  // two narrow dropdowns side by side in a tab, each with a long warning under it (#144)
  {
    name: 'CargoFrame window, narrow dropdowns with a warning, in a tab',
    path: `capture.html?demo=jira-path&blocks=${encodeURIComponent(JSON.stringify([
      { id: 'tabs', type: 'tabs', rect: { x: 6, y: 0, w: 6, h: 6 }, tabs: [{ name: 'Base', blocks: ['who', 'team'] }, { name: 'Tags', blocks: ['proj'] }] },
      { id: 'who', type: 'dropdown', rect: { x: 6, y: 0, w: 3, h: 1 }, title: 'Assignee', source: { type: 'web_api', connection_id: 'jira', options_id: 'users' } },
      { id: 'team', type: 'dropdown', rect: { x: 9, y: 0, w: 3, h: 1 }, title: 'Team', source: { type: 'web_api', connection_id: 'jira', options_id: 'teams' } },
      { id: 'proj', type: 'dropdown', rect: { x: 6, y: 0, w: 6, h: 3 }, title: 'Project', stacked: true, source: { type: 'web_api', connection_id: 'jira', options_id: 'projects' }, deeper: [{ list: 'issue_types', field: 'issuetype' }, { list: 'parents', field: 'parent' }] },
      { id: 'shot', type: 'screenshot', rect: { x: 0, y: 0, w: 6, h: 6 } },
    ]))}`,
    capture: true,
  },
  // Tags with a list of the service, opened, over a Description block (#55)
  {
    name: 'CargoFrame window, Tags list open',
    path: `capture.html?blocks=${encodeURIComponent(JSON.stringify([
      { id: 'labels', type: 'tags', rect: { x: 0, y: 0, w: 6, h: 2 }, title: 'Labels', tags: ['crash'], suggest: { connection_id: 'jira', options_id: 'labels' } },
      { id: 'note', type: 'text', rect: { x: 0, y: 2, w: 6, h: 3 }, title: 'Description', placement: 'above', role: 'plain', default_text: '' },
      { id: 'shot', type: 'screenshot', rect: { x: 6, y: 0, w: 6, h: 5 } },
    ]))}`,
    capture: true,
    steps: [['focus', '#tags-labels']],
  },
];

/** Run in the page: what sticks out. */
function findOverflow() {
  const out = [];
  const doc = document.documentElement;
  if (doc.scrollWidth > doc.clientWidth + 1) {
    out.push({ what: 'the page', box: 'the window', by: doc.scrollWidth - doc.clientWidth });
  }
  const describe = (el) => {
    const name = el.getAttribute('aria-label') || (el.textContent || '').replace(/\s+/g, ' ').trim().slice(0, 40);
    const cls = typeof el.className === 'string' && el.className ? `.${el.className.trim().split(/\s+/).slice(0, 2).join('.')}` : '';
    return `<${el.tagName.toLowerCase()}${cls}>${name ? ` “${name}”` : ''}`;
  };
  const transparent = (c) => c === 'transparent' || /rgba\(.*,\s*0\)$/.test(c);
  // a box: what the eye reads as the edge something must stay inside
  const isBox = (s) => (parseFloat(s.borderLeftWidth) > 0 && s.borderLeftStyle !== 'none') || !transparent(s.backgroundColor);
  const clips = (s) => s.overflowX !== 'visible';
  const floats = (s) => s.position === 'fixed' || s.position === 'absolute';
  for (const el of document.querySelectorAll('input, button, select, textarea, label, code, h1, h2, h3, h4, p, a, li, .chip')) {
    const r = el.getBoundingClientRect();
    if (r.width === 0 || r.height === 0) continue;
    if (floats(getComputedStyle(el))) continue;
    let box = null;
    for (let p = el.parentElement; p && p !== document.body; p = p.parentElement) {
      const s = getComputedStyle(p);
      if (floats(s)) break; // a list or tooltip over the page: placed on purpose
      if (clips(s)) break; // a box that scrolls or cuts its content: meant
      if (isBox(s)) {
        box = p;
        break;
      }
    }
    if (!box) continue;
    const b = box.getBoundingClientRect();
    const by = Math.max(r.right - b.right, b.left - r.left);
    if (by > 1) out.push({ what: describe(el), box: describe(box), by: Math.round(by) });
  }
  // the CargoFrame window: a block whose content does not fit scrolls, as the Tags block did
  // when its list opened inside it (#55)
  for (const cell of document.querySelectorAll('section.cell')) {
    const over = cell.scrollHeight - cell.clientHeight;
    if (over > 1) out.push({ what: `the content of ${describe(cell.firstElementChild ?? cell)}`, box: 'its block', by: over });
  }
  return out;
}

const chrome =
  process.env.CHROME ||
  ['/usr/bin/google-chrome', '/usr/bin/google-chrome-stable', '/usr/bin/chromium', '/usr/bin/chromium-browser'].find((p) => existsSync(p));
if (!chrome) {
  console.error('overflow check: no Chrome found (set CHROME=/path/to/chrome)');
  process.exit(2);
}

const AXE = readFileSync(createRequire(import.meta.url).resolve('axe-core/axe.min.js'), 'utf8');
/** Run in the page, after axe is loaded: what a screen reader or a weak eye would miss. */
async function findBarriers() {
  const r = await globalThis.axe.run(document, { runOnly: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'] });
  return r.violations.flatMap((v) =>
    v.nodes.map((n) => ({ rule: v.id, what: n.target.join(' '), why: (n.failureSummary ?? '').split('\n')[1]?.trim() ?? v.help })),
  );
}
let checked = 0;

const server = await preview({ preview: { port: 4179, strictPort: true }, logLevel: 'silent' });
const base = 'http://127.0.0.1:4179/';
const browser = await chromium.launch({ executablePath: chrome, args: ['--no-sandbox'] });
let problems = 0;
try {
  for (const view of VIEWS) {
    for (const size of [view.capture ? CAPTURE : SETTINGS, LARGE]) {
      for (const scheme of ['light', 'dark']) {
        const page = await browser.newPage({ viewport: { width: size.w, height: size.h }, colorScheme: scheme });
        const missing = new Set();
        page.on('response', (r) => {
          if (r.url().startsWith(base) && r.status() >= 400) missing.add(new URL(r.url()).pathname);
        });
        await page.addInitScript(() => localStorage.setItem('cargoframe.tour.done', '1'));
        await page.goto(base + view.path);
        await page.waitForLoadState('networkidle');
        for (const [kind, a, b] of view.steps ?? []) {
          if (kind === 'role') await page.getByRole(a, { name: b }).first().click({ timeout: 5000 });
          else if (kind === 'focus') await page.locator(a).first().focus();
          else if (kind === 'pick') await page.locator(a).first().selectOption({ label: b });
          else await page.getByText(a).first().click({ timeout: 5000 });
          await page.waitForTimeout(300);
        }
        await page.waitForTimeout(300);
        for (const p of await page.evaluate(findOverflow)) {
          problems += 1;
          console.log(`✗ ${view.name}, ${size.w}×${size.h}, ${scheme}: ${p.what} sticks out of ${p.box} by ${p.by} px`);
        }
        if (size !== LARGE) {
          await page.addScriptTag({ content: AXE });
          checked += 1;
          for (const b of await page.evaluate(findBarriers)) {
            problems += 1;
            console.log(`✗ ${view.name}, ${scheme}: ${b.rule} on ${b.what}: ${b.why}`);
          }
        }
        for (const path of missing) {
          problems += 1;
          console.log(`✗ ${view.name}, ${size.w}×${size.h}, ${scheme}: asks for ${path}, which the build does not have`);
        }
        await page.close();
      }
    }
  }
} finally {
  await browser.close();
  server.httpServer.close();
}
if (problems) {
  console.log(`overflow check: ${problems} problem(s)`);
  process.exit(1);
}
console.log(`overflow check: ${VIEWS.length} views, 2 sizes, light and dark: nothing sticks out, no file missing; ${checked} pass the accessibility rules`);
