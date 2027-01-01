// The formatted text box shows its marks as they will look: `**word**` is bold, `> ` starts a
// quote, `- ` a bullet. The text stays the marks (the code that sends it writes them the way each
// service wants, core/connectors/src/richtext.rs, which this reads them like); the box only draws
// them. A mark's `**` are never shown (#167): the caret steps over them, and a deletion keeps a
// mark whole or takes it away whole (`deleteIn`), so no stray `**` is left showing.
//
// Every character of the text is in the box, in order, one line per <div>: a place in the text
// and a place in the box are found from each other by counting.
import { valuesIn } from '../../lib/valueNames';
import { msg, t as tx } from '../../lib/i18n/index.svelte';

/** A piece of a line, by where it starts and ends in the whole text. */
export type Piece =
  | { kind: 'text'; s: number; e: number }
  | { kind: 'bold' | 'italic' | 'underline'; s: number; e: number; m: number; inner: Piece[] }
  | { kind: 'code'; s: number; e: number };

export type LineKind = 'plain' | 'quote' | 'bullet' | 'number';

/** A mark is looked for this far ahead and no further (as in richtext.rs). */
const REACH = 2000;
const WORD = /[\p{L}\p{N}]/u;
const isWord = (c: string | undefined) => c !== undefined && WORD.test(c);
const isSpace = (c: string | undefined) => c !== undefined && /\s/.test(c);

function nextTick(s: string, from: number, to: number): number {
  const stop = Math.min(to, from + REACH);
  for (let i = from; i < stop; i++) if (s[i] === '`') return i;
  return -1;
}

function findClose(s: string, from: number, to: number, marker: string): number {
  let i = from;
  while (i < to && i - from <= REACH) {
    if (s[i] === '`') {
      const t = nextTick(s, i + 1, to);
      if (t < 0) return -1;
      i = t + 1;
      continue;
    }
    if (i > from && i + marker.length <= to && s.startsWith(marker, i)) {
      const after = i + marker.length < to ? s[i + marker.length] : undefined;
      const before = s[i - 1];
      const partOfLonger = marker.length === 1 && (after === marker || before === marker);
      if (!partOfLonger && !isSpace(before) && !isWord(after)) return i;
    }
    i += 1;
  }
  return -1;
}

/** The marks of `s` between `from` and `to`, read the way the code that sends them reads them. */
export function parse(s: string, from = 0, to = s.length): Piece[] {
  const out: Piece[] = [];
  let plain = -1;
  const flush = (at: number) => {
    if (plain >= 0 && at > plain) out.push({ kind: 'text', s: plain, e: at });
    plain = -1;
  };
  let i = from;
  while (i < to) {
    const c = s[i];
    const atEdge = i === from || !isWord(s[i - 1]);
    const next = i + 1 < to ? s[i + 1] : undefined;
    if (c === '`') {
      const close = nextTick(s, i + 1, to);
      if (close > i + 1) {
        flush(i);
        out.push({ kind: 'code', s: i, e: close + 1 });
        i = close + 1;
        continue;
      }
    } else if (atEdge && (c === '*' || c === '_') && next === c) {
      const inner = i + 2;
      if (inner < to && !isSpace(s[inner])) {
        const end = findClose(s, inner, to, c + c);
        if (end >= 0) {
          flush(i);
          out.push({ kind: c === '*' ? 'bold' : 'underline', s: i, e: end + 2, m: 2, inner: parse(s, inner, end) });
          i = end + 2;
          continue;
        }
      }
    } else if (atEdge && c === '*' && next !== undefined && !isSpace(next) && next !== '*') {
      const end = findClose(s, i + 1, to, '*');
      if (end >= 0) {
        flush(i);
        out.push({ kind: 'italic', s: i, e: end + 1, m: 1, inner: parse(s, i + 1, end) });
        i = end + 1;
        continue;
      }
    }
    if (plain < 0) plain = i;
    i += 1;
  }
  flush(to);
  return out;
}

/** What a line is, and how long the mark at its start is (with the spaces before it). */
export function classify(line: string): { kind: LineKind; mark: number } {
  const lead = line.length - line.trimStart().length;
  const t = line.slice(lead);
  const hasRest = (n: number) => t.slice(n).trim() !== '';
  if (t.startsWith('> ')) return { kind: 'quote', mark: lead + 2 };
  if ((t.startsWith('- ') || t.startsWith('* ')) && hasRest(2)) return { kind: 'bullet', mark: lead + 2 };
  const digits = /^\d{1,9}(?=[.)] )/.exec(t)?.[0].length ?? 0;
  if (digits > 0 && hasRest(digits + 2)) return { kind: 'number', mark: lead + digits + 2 };
  return { kind: 'plain', mark: 0 };
}

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
/** What the share puts in place of these values: shown by that name, as one piece. */
const PLACED: Record<string, string> = {
  'capture.screenshot': msg('Screenshot'),
  'capture.recording': msg('Recording'),
};

/** Plain text, with each value (`{map}`, `{{rule.gpu}}`) shown as one; a picture or a clip the
 *  share puts there shows by its name, a piece the caret goes around. */
function withVars(s: string): string {
  let out = '';
  let at = 0;
  for (const v of valuesIn(s)) {
    const named = PLACED[v.name];
    const attrs = named ? ` contenteditable="false" data-label="${escAttr(tx(named))}"` : '';
    out += `${esc(s.slice(at, v.start))}<span class="var${named ? ' placed' : ''}"${attrs}>${esc(s.slice(v.start, v.end))}</span>`;
    at = v.end;
  }
  return out + esc(s.slice(at));
}

function pieces(text: string, list: Piece[]): string {
  let out = '';
  for (const p of list) {
    if (p.kind === 'text') {
      out += withVars(text.slice(p.s, p.e));
    } else if (p.kind === 'code') {
      out += `<span class="m code"><span class="mk">\`</span><code>${esc(text.slice(p.s + 1, p.e - 1))}</code><span class="mk">\`</span></span>`;
    } else {
      const m = esc(text.slice(p.s, p.s + p.m));
      out += `<span class="m ${p.kind}"><span class="mk">${m}</span>${pieces(text, p.inner)}<span class="mk">${m}</span></span>`;
    }
  }
  return out;
}

/** The places of the text that are not shown: the `**`, `*`, `__` and backticks of its marks. */
export function hiddenAt(text: string): Set<number> {
  const out = new Set<number>();
  const walk = (list: Piece[]) => {
    for (const p of list) {
      if (p.kind === 'text') continue;
      const m = p.kind === 'code' ? 1 : p.m;
      for (let k = 0; k < m; k++) {
        out.add(p.s + k);
        out.add(p.e - 1 - k);
      }
      if (p.kind !== 'code') walk(p.inner);
    }
  };
  const lines = text.split('\n');
  let start = 0;
  for (const l of lines) {
    const { mark } = classify(l);
    walk(parse(text, start + mark, start + l.length));
    start += l.length + 1;
  }
  return out;
}

/** The marks of the text, each by its whole span and its inner part. */
function marksOf(text: string): { s: number; e: number; m: number }[] {
  const out: { s: number; e: number; m: number }[] = [];
  const walk = (list: Piece[]) => {
    for (const p of list) {
      if (p.kind === 'text') continue;
      out.push({ s: p.s, e: p.e, m: p.kind === 'code' ? 1 : p.m });
      if (p.kind !== 'code') walk(p.inner);
    }
  };
  let start = 0;
  for (const l of text.split('\n')) {
    walk(parse(text, start + classify(l).mark, start + l.length));
    start += l.length + 1;
  }
  return out;
}

/**
 * Delete between `a` and `b` (a place: one character before it, or after it with `forward`), the
 * way the box shows the text: the hidden marks are stepped over, a mark whose words all go goes
 * with them, a mark cut in two keeps its ends, and a value (`{{capture.screenshot}}`) goes whole.
 */
export function deleteIn(text: string, a: number, b: number, forward = false): { text: string; at: number } {
  const hidden = hiddenAt(text);
  if (a === b) {
    // the next shown character in that direction
    let i = forward ? a : a - 1;
    while (i >= 0 && i < text.length && hidden.has(i)) i += forward ? 1 : -1;
    if (i < 0 || i >= text.length) return { text, at: a };
    let j = i + 1;
    // a character in two halves (an emoji) goes whole
    if (/[\uDC00-\uDFFF]/.test(text[i]!) && i > 0) i -= 1;
    else if (/[\uD800-\uDBFF]/.test(text[i]!)) j += 1;
    [a, b] = [i, j];
  }
  // a value touched goes whole
  for (const v of valuesIn(text)) {
    if (v.start < b && v.end > a) {
      a = Math.min(a, v.start);
      b = Math.max(b, v.end);
    }
  }
  const gone = new Set<number>();
  for (let i = a; i < b; i++) if (!hidden.has(i)) gone.add(i);
  for (const k of marksOf(text)) {
    let inner = 0;
    let left = 0;
    for (let i = k.s + k.m; i < k.e - k.m; i++) {
      if (hidden.has(i)) continue;
      inner += 1;
      if (!gone.has(i)) left += 1;
    }
    // nothing of it is left to show: its marks go too
    if (inner > 0 && left === 0) for (let x = 0; x < k.m; x++) gone.add(k.s + x), gone.add(k.e - 1 - x);
  }
  let out = '';
  // the place is where the deletion was, counted in what is left
  let at = a;
  for (let i = 0; i < text.length; i++) {
    if (!gone.has(i)) out += text[i];
    else if (i < a) at -= 1;
  }
  return { text: out, at };
}

/** A table: its head and its rows, each a list of cells (as `core/connectors/src/richtext.rs` reads it). */
export interface Table {
  head: string[];
  rows: string[][];
}

/** The cells of a table line `| a | b |` (a `\|` stays a bar inside a cell). */
function cellsOf(line: string): string[] {
  let t = line.trim();
  if (t.startsWith('|')) t = t.slice(1);
  if (t.endsWith('|') && !t.endsWith('\\|')) t = t.slice(0, -1);
  const out: string[] = [];
  let cur = '';
  for (let i = 0; i < t.length; i++) {
    if (t[i] === '\\' && t[i + 1] === '|') {
      cur += '|';
      i++;
    } else if (t[i] === '|') {
      out.push(cur);
      cur = '';
    } else cur += t[i];
  }
  out.push(cur);
  return out.map((c) => c.trim());
}

/** `| --- | :---: |`: the line under a table's head. */
export const isRule = (line: string) => {
  const t = line.trim();
  return t.startsWith('|') && t.includes('-') && /^[|\-: ]+$/.test(t);
};

/** A table written back as text. */
export function tableText(t: Table): string {
  const cell = (c: string) => c.replace(/\n/g, ' ').replace(/\|/g, '\\|').trim();
  const line = (r: string[]) => `| ${t.head.map((_, i) => cell(r[i] ?? '')).join(' | ')} |`;
  return [line(t.head), `| ${t.head.map(() => '---').join(' | ')} |`, ...t.rows.map(line)].join('\n');
}

/**
 * The table after its × of `what` was pressed: column `n`, line `n` of the body, or the header
 * line (the next line takes its place). Null when nothing would be left: the last column or the
 * last line takes the table away, the same way as any other.
 */
export function removeFromTable(t: Table, what: 'col' | 'row' | 'head', n: number): Table | null {
  switch (what) {
    case 'col': {
      if (t.head.length <= 1) return null;
      return { head: t.head.filter((_, k) => k !== n), rows: t.rows.map((r) => r.filter((_, k) => k !== n)) };
    }
    case 'row':
      return { head: [...t.head], rows: t.rows.filter((_, i) => i !== n) };
    case 'head': {
      const [next, ...rest] = t.rows;
      return next ? { head: [...next], rows: rest } : null;
    }
  }
}

/** The table that `lines` (the head, the rule, the rows) are. */
export function tableOf(lines: string[]): Table {
  const head = cellsOf(lines[0] ?? '');
  const rows = lines.slice(2).map((l) => {
    const r = cellsOf(l);
    return head.map((_, i) => r[i] ?? '');
  });
  return { head, rows };
}

/** What each line is: part of a code block, part of a table (by the table's first line), or a line. */
type Block = { kind: 'line'; line: number } | { kind: 'code'; from: number; to: number } | { kind: 'table'; from: number; to: number };

export function blocksOf(lines: string[]): Block[] {
  const out: Block[] = [];
  let i = 0;
  while (i < lines.length) {
    const t = lines[i]!.trimStart();
    if (t.startsWith('```')) {
      let j = i + 1;
      while (j < lines.length && !lines[j]!.trimStart().startsWith('```')) j++;
      const to = Math.min(j, lines.length - 1);
      out.push({ kind: 'code', from: i, to });
      i = to + 1;
      continue;
    }
    if (t.startsWith('|') && i + 1 < lines.length && isRule(lines[i + 1]!)) {
      let j = i + 2;
      while (j < lines.length && lines[j]!.trimStart().startsWith('|')) j++;
      out.push({ kind: 'table', from: i, to: j - 1 });
      i = j;
      continue;
    }
    out.push({ kind: 'line', line: i });
    i++;
  }
  return out;
}

const escAttr = (s: string) => esc(s).replace(/"/g, '&quot;');

/** A table as a grid to type in, with buttons to add and remove rows and columns. */
function tableHtml(t: Table, raw: string): string {
  const cell = (c: string, r: number, k: number) =>
    `<span class="tw-cell" contenteditable="true" data-r="${r}" data-c="${k}" spellcheck="true">${withVars(c)}</span>`;
  const x = (act: string, n: number, title: string) =>
    `<button type="button" class="tw-x" data-act="${act}" data-n="${n}" title="${title}" aria-label="${title}" tabindex="-1">×</button>`;
  // every column and every line has its ×, the last ones too (they take the table away)
  const tops = t.head.map((_, k) => `<th class="tw-top">${x('col', k, tx('Remove column {n}', { n: k + 1 }))}</th>`).join('');
  const addCol = `<button type="button" class="tw-add" data-act="addcol" title="${tx('Add a column')}" aria-label="${tx('Add a column')}" tabindex="-1">+</button>`;
  const head = t.head.map((c, k) => `<th>${cell(c, 0, k)}</th>`).join('');
  const rows = t.rows
    .map((r, ri) => `<tr>${r.map((c, k) => `<td>${cell(c, ri + 1, k)}</td>`).join('')}<td class="tw-side">${x('row', ri, tx('Remove row {n}', { n: ri + 1 }))}</td></tr>`)
    .join('');
  return (
    `<div class="ln tw" contenteditable="false" data-text="${escAttr(raw)}">` +
    `<table><thead><tr>${tops}<th class="tw-side">${addCol}</th></tr><tr>${head}<td class="tw-side">${x('head', 0, tx('Remove the header row'))}</td></tr></thead>` +
    `<tbody>${rows}</tbody></table>` +
    `<button type="button" class="tw-add row" data-act="addrow" title="${tx('Add a row')}" aria-label="${tx('Add a row')}" tabindex="-1">+</button>` +
    `</div>`
  );
}

/** The box's content for `text`: each mark drawn, its `**` kept but not shown. */
export function toHtml(text: string): string {
  const lines = text.split('\n');
  const starts: number[] = [];
  let at = 0;
  for (const l of lines) {
    starts.push(at);
    at += l.length + 1;
  }
  const line = (i: number) => {
    const ln = lines[i]!;
    const start = starts[i]!;
    if (ln === '') return '<div class="ln"><br></div>';
    const { kind, mark } = classify(ln);
    const head = mark > 0 ? `<span class="lm">${esc(ln.slice(0, mark))}</span>` : '';
    // the marks are read on the whole text, so their places are places in the whole text
    const body = pieces(text, parse(text, start + mark, start + ln.length));
    return `<div class="ln ${kind}">${head}${body}</div>`;
  };
  return blocksOf(lines)
    .map((b) => {
      if (b.kind === 'line') return line(b.line);
      if (b.kind === 'code') {
        // a code block: its lines as they are, the fences quiet
        return lines
          .slice(b.from, b.to + 1)
          .map((l, n) => {
            const fence = (n === 0 || n === b.to - b.from) && l.trimStart().startsWith('```');
            return `<div class="ln ${fence ? 'fence' : 'codeln'}">${l === '' ? '<br>' : esc(l)}</div>`;
          })
          .join('');
      }
      const raw = lines.slice(b.from, b.to + 1);
      return tableHtml(tableOf(raw), raw.join('\n'));
    })
    .join('');
}

const isTable = (n: Node): n is HTMLElement => n instanceof HTMLElement && n.classList.contains('tw');
/** The text a node stands for: a table its text, anything else what it shows. */
const textOfNode = (n: Node) => (isTable(n) ? (n.dataset.text ?? '') : (n.textContent ?? ''));

/** The box's lines: each <div>, or a run of loose text the browser left outside one. */
function linesOf(root: HTMLElement): Node[][] {
  const out: Node[][] = [];
  let loose: Node[] | null = null;
  for (const n of Array.from(root.childNodes)) {
    const isLine = n instanceof HTMLElement && (n.tagName === 'DIV' || n.tagName === 'P');
    if (isLine) {
      loose = null;
      out.push([n]);
    } else if (n instanceof HTMLElement && n.tagName === 'BR') {
      if (!loose) out.push([]);
      loose = null;
    } else {
      if (!loose) {
        loose = [];
        out.push(loose);
      }
      loose.push(n);
    }
  }
  return out;
}

const lengthOf = (nodes: Node[]) => nodes.reduce((n, x) => n + textOfNode(x).length, 0);

/** The text in the box, whatever the browser did to it. */
export function readText(root: HTMLElement): string {
  const lines = linesOf(root);
  if (lines.length === 0) return '';
  return lines.map((l) => l.map(textOfNode).join('')).join('\n');
}

/** The place in the text of a place in the box. */
export function offsetOf(root: HTMLElement, node: Node, offset: number): number {
  const lines = linesOf(root);
  let before = 0;
  // a place between the box's own children
  if (node === root) {
    const child = root.childNodes[offset];
    for (const l of lines) {
      if (child && l.includes(child)) return before;
      before += lengthOf(l) + 1;
    }
    return Math.max(0, before - 1);
  }
  for (const l of lines) {
    const top = l.find((n) => n === node || n.contains(node));
    // a place in a table is the table's start: its cells are edited on their own
    if (top && isTable(top)) return before + lengthOf(l.slice(0, l.indexOf(top)));
    if (top) {
      let inLine = lengthOf(l.slice(0, l.indexOf(top)));
      const r = document.createRange();
      r.setStart(top, 0);
      r.setEnd(node, offset);
      inLine += r.toString().length;
      return before + inLine;
    }
    before += lengthOf(l) + 1;
  }
  return before > 0 ? before - 1 : 0;
}

/** The place in the box of a place in the text (the box holding what toHtml made). */
export function pointAt(root: HTMLElement, offset: number): [Node, number] {
  const lines = Array.from(root.children);
  let left = offset;
  for (const [i, line] of lines.entries()) {
    const len = textOfNode(line).length;
    if (isTable(line)) {
      // before the table, or (at its end) after it
      if (left === 0) return [root, i];
      if (left <= len) return [root, i + 1];
      left -= len + 1;
      continue;
    }
    if (left <= len || i === lines.length - 1) {
      // the caret never goes into what is not shown (a mark's `**`, a value shown by its name):
      // in front of a mark it stays after what comes before, inside one after its opening
      const walk = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
      let t = walk.nextNode() as Text | null;
      /** The place right after the last thing shown that was passed. */
      let end: [Node, number] | null = null;
      while (t) {
        const hid = t.parentElement?.closest<HTMLElement>('.mk, .placed');
        if (hid && line.contains(hid)) {
          if (hid.classList.contains('placed')) {
            if (left === 0) return end ?? [line, 0];
            // inside it or right after it: after it
            left = Math.max(0, left - t.length);
            end = [hid.parentNode!, Array.prototype.indexOf.call(hid.parentNode!.childNodes, hid) + 1];
          } else if (left < t.length) {
            const opening = hid.previousSibling === null;
            if (!opening || (left === 0 && end)) return end ?? [line, 0];
            left = 0;
          } else {
            left -= t.length;
          }
          t = walk.nextNode() as Text | null;
          continue;
        }
        if (left <= t.length) return [t, left];
        left -= t.length;
        end = [t, t.length];
        t = walk.nextNode() as Text | null;
      }
      return end ?? [line, 0];
    }
    left -= len + 1;
  }
  return [root, 0];
}

/** Where the selection is in the text, if it is in the box. */
export function selectionIn(root: HTMLElement): [number, number] | null {
  const sel = root.ownerDocument.getSelection();
  if (!sel || sel.rangeCount === 0) return null;
  const r = sel.getRangeAt(0);
  if (!root.contains(r.startContainer) || !root.contains(r.endContainer)) return null;
  const a = offsetOf(root, r.startContainer, r.startOffset);
  const b = offsetOf(root, r.endContainer, r.endOffset);
  return a <= b ? [a, b] : [b, a];
}

/** Put the selection at these places in the text. */
export function select(root: HTMLElement, start: number, end: number): void {
  const sel = root.ownerDocument.getSelection();
  if (!sel) return;
  const [n1, o1] = pointAt(root, start);
  const [n2, o2] = start === end ? [n1, o1] : pointAt(root, end);
  const r = root.ownerDocument.createRange();
  r.setStart(n1, o1);
  r.setEnd(n2, o2);
  sel.removeAllRanges();
  sel.addRange(r);
}


/** What Enter adds: a new line, which goes on with the list or quote the line is in. */
export function newLine(text: string, start: number, end: number): { text: string; at: number } {
  if (end !== start) {
    // what is selected goes first, as a deletion does: a mark cut in two keeps its ends
    const cut = deleteIn(text, start, end);
    ({ text } = cut);
    start = end = cut.at;
  }
  // a mark reaches over one line only (#174): at its first or last letter the break goes outside it,
  // inside it the mark is closed before the break and opened again after, so its words stay formatted
  let at = start;
  let inside: { s: number; e: number; m: number }[] = [];
  for (let moved = true; moved; ) {
    moved = false;
    inside = marksOf(text).filter((k) => at >= k.s + k.m && at <= k.e - k.m);
    for (const k of inside) {
      if (at === k.s + k.m) at = k.s;
      else if (at === k.e - k.m) at = k.e;
      else continue;
      moved = true;
      break;
    }
  }
  inside.sort((x, y) => x.s - y.s);
  const closers = inside.map((k) => text.slice(k.e - k.m, k.e)).reverse().join('');
  const openers = inside.map((k) => text.slice(k.s, k.s + k.m)).join('');
  if (at !== start || inside.length) {
    // a mark cannot end after a space or start before one: the spaces at the break stay outside it
    const before = text.slice(0, at);
    const after = text.slice(at);
    const left = before.trimEnd();
    const right = after.trimStart();
    const lead = listLead(text, at);
    const head = `${left}${closers}${before.slice(left.length)}\n${lead}${after.slice(0, after.length - right.length)}${openers}`;
    return { text: head + right, at: head.length };
  }
  const first = text.lastIndexOf('\n', start - 1) + 1;
  const stop = text.indexOf('\n', start);
  const line = text.slice(first, stop < 0 ? text.length : stop);
  const lead = /^(\s*)(> |[-*] |(\d{1,9})([.)]) )/.exec(line);
  if (lead && start >= first + lead[0].length) {
    // Enter on an empty item ends the list
    if (line.slice(lead[0].length).trim() === '' && end === start) {
      const bare = text.slice(0, first) + text.slice(first + lead[0].length);
      return { text: bare, at: first };
    }
    const ins = '\n' + listLead(text, start);
    return { text: text.slice(0, start) + ins + text.slice(end), at: start + ins.length };
  }
  return { text: text.slice(0, start) + '\n' + text.slice(end), at: start + 1 };
}

/** What a new line after `at` starts with: the next item of the list or quote `at` is in, or nothing. */
function listLead(text: string, at: number): string {
  const first = text.lastIndexOf('\n', at - 1) + 1;
  const stop = text.indexOf('\n', at);
  const lead = /^(\s*)(> |[-*] |(\d{1,9})([.)]) )/.exec(text.slice(first, stop < 0 ? text.length : stop));
  if (!lead || at < first + lead[0].length) return '';
  return lead[3] ? `${lead[1]}${Number(lead[3]) + 1}${lead[4]} ` : lead[0];
}
