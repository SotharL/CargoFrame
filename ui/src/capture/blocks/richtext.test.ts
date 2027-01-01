import { describe, expect, it } from 'vitest';
import { blocksOf, classify, deleteIn, hiddenAt, isRule, newLine, offsetOf, parse, pointAt, readText, removeFromTable, tableOf, tableText, toHtml } from './richtext';

const kinds = (s: string) => parse(s).map((p) => `${p.kind}:${s.slice(p.s, p.e)}`);

describe('the formatted box reads marks as the code that sends them does', () => {
  it('finds bold, italic, underline and code', () => {
    expect(kinds('a **b** *c* __d__ `e`')).toEqual(['text:a ', 'bold:**b**', 'text: ', 'italic:*c*', 'text: ', 'underline:__d__', 'text: ', 'code:`e`']);
  });

  it('counts a mark only at the edge of a word, and leaves one never closed as typed', () => {
    expect(kinds('2*3*4')).toEqual(['text:2*3*4']);
    expect(kinds('snake__case__name')).toEqual(['text:snake__case__name']);
    expect(kinds('**open')).toEqual(['text:**open']);
    expect(kinds('`a **b** c`')).toEqual(['code:`a **b** c`']);
  });

  it('knows a quote, a bullet and a numbered line, like richtext.rs', () => {
    expect(classify('> said')).toEqual({ kind: 'quote', mark: 2 });
    expect(classify('- item')).toEqual({ kind: 'bullet', mark: 2 });
    expect(classify('- ')).toEqual({ kind: 'plain', mark: 0 });
    expect(classify('12) item')).toEqual({ kind: 'number', mark: 4 });
    expect(classify('2024. was')).toEqual({ kind: 'number', mark: 6 });
  });

  it('keeps every character, so nothing is lost when it is drawn', () => {
    const html = toHtml('x <b> & **y**\n\n> q');
    const div = document.createElement('div');
    div.innerHTML = html;
    expect(Array.from(div.children).map((c) => c.textContent).join('\n')).toBe('x <b> & **y**\n\n> q');
  });

  it('Enter goes on with the list it is in', () => {
    expect(newLine('- a', 3, 3)).toEqual({ text: '- a\n- ', at: 6 });
    expect(newLine('9. a', 4, 4)).toEqual({ text: '9. a\n10. ', at: 9 });
    expect(newLine('> a', 3, 3)).toEqual({ text: '> a\n> ', at: 6 });
    expect(newLine('a\n- ', 4, 4)).toEqual({ text: 'a\n', at: 2 });
    expect(newLine('plain', 2, 2)).toEqual({ text: 'pl\nain', at: 3 });
  });
});

describe('tables and code blocks in the formatted box', () => {
  const T = '| Steps | Seen |\n| --- | --- |\n| open a \\| b | crash |';

  it('reads a table as richtext.rs does: its head, its rows, a bar kept with a backslash', () => {
    expect(tableOf(T.split('\n'))).toEqual({ head: ['Steps', 'Seen'], rows: [['open a | b', 'crash']] });
    expect(isRule('| :--- | ---: |')).toBe(true);
    expect(isRule('| a | b |')).toBe(false);
    expect(tableText({ head: ['A', 'B'], rows: [['x|y', 'z\nw']] })).toBe('| A | B |\n| --- | --- |\n| x\\|y | z w |');
  });

  it('cuts the text into lines, code blocks and tables', () => {
    const lines = ['a', '```', '**not bold**', '```', T.split('\n'), 'b', '| lonely |'].flat();
    expect(blocksOf(lines).map((b) => b.kind)).toEqual(['line', 'code', 'table', 'line', 'line']);
  });

  it('draws a table as a grid that stands for its text, and code lines as they are', () => {
    const text = `before\n${T}\n\`\`\`\nx **y**\n\`\`\`\nafter`;
    const div = document.createElement('div');
    div.innerHTML = toHtml(text);
    const grid = div.querySelector<HTMLElement>('.tw')!;
    expect(grid.getAttribute('contenteditable')).toBe('false');
    expect(Array.from(grid.querySelectorAll('.tw-cell')).map((c) => c.textContent)).toEqual(['Steps', 'Seen', 'open a | b', 'crash']);
    expect(grid.querySelector('[data-act="addrow"]')).toBeTruthy();
    expect(grid.querySelectorAll('[data-act="col"]').length).toBe(2);
    // inside a code block nothing is a mark
    expect(div.querySelector('.ln.codeln')?.textContent).toBe('x **y**');
    expect(div.querySelector('.m')).toBeNull();
    expect(div.querySelectorAll('.ln.fence').length).toBe(2);
    // the text read back is the text, the table's included
    expect(readText(div)).toBe(text);
  });

  it('counts a table as its text when finding places, and puts a place in it at its start', () => {
    const text = `ab\n${T}\ncd`;
    const div = document.createElement('div');
    div.innerHTML = toHtml(text);
    document.body.append(div);
    const cell = div.querySelectorAll('.tw-cell')[2]!.firstChild!;
    expect(offsetOf(div, cell, 3)).toBe(3);
    const end = text.indexOf('cd');
    const [n, o] = pointAt(div, end + 1);
    expect(offsetOf(div, n, o)).toBe(end + 1);
    expect(pointAt(div, 3)).toEqual([div, 1]);
    div.remove();
  });
});

describe('removeFromTable', () => {
  const t = { head: ['A', 'B'], rows: [['1', '2'], ['3', '4']] };
  it('takes out a column or a line, the next line becoming the header', () => {
    expect(removeFromTable(t, 'col', 0)).toEqual({ head: ['B'], rows: [['2'], ['4']] });
    expect(removeFromTable(t, 'row', 1)).toEqual({ head: ['A', 'B'], rows: [['1', '2']] });
    expect(removeFromTable(t, 'head', 0)).toEqual({ head: ['1', '2'], rows: [['3', '4']] });
  });
  it('leaves nothing when the last column or the last line goes', () => {
    expect(removeFromTable({ head: ['A'], rows: [['1']] }, 'col', 0)).toBeNull();
    expect(removeFromTable({ head: ['A', 'B'], rows: [] }, 'head', 0)).toBeNull();
  });
});

describe('marks never shown (#167)', () => {
  const S = 'Seen in `app.exe` **(Robot)** on *Monday*.';
  it('hides the marks of bold, italic and code, and nothing else', () => {
    const hidden = hiddenAt(S);
    const shown = [...S].filter((_, i) => !hidden.has(i)).join('');
    expect(shown).toBe('Seen in app.exe (Robot) on Monday.');
    // a lone star or a star between spaces is text
    expect(hiddenAt('2 * 3 * 4').size).toBe(0);
  });

  it('deletes what is shown: the marks are stepped over, kept, or go with their last letter', () => {
    // Backspace right after a bold word takes its last letter, not a star
    const end = S.indexOf(')**') + 3;
    expect(deleteIn(S, end, end)).toEqual({ text: S.replace('(Robot)**', '(Robot**'), at: end - 3 });
    // the whole word of a mark gone: its marks go too
    const a = S.indexOf('Monday');
    expect(deleteIn(S, a, a + 6).text).toBe('Seen in `app.exe` **(Robot)** on .');
    // a selection across a mark's end keeps the mark on what is left of it
    const r = S.indexOf('bot');
    expect(deleteIn(S, r, S.indexOf(' on') + 3).text).toBe('Seen in `app.exe` **(Ro** *Monday*.');
    // forward from just before a mark takes its first letter
    expect(deleteIn('a **b**', 2, 2, true).text).toBe('a ');
  });

  it('takes a value away whole', () => {
    const t = 'see {{capture.screenshot}} here';
    const after = t.indexOf(' here');
    expect(deleteIn(t, after, after)).toEqual({ text: 'see  here', at: 4 });
  });

  it('never puts the caret inside hidden marks', () => {
    const div = document.createElement('div');
    div.innerHTML = toHtml('a **b** c');
    document.body.append(div);
    for (let i = 0; i <= 9; i++) {
      const [n] = pointAt(div, i);
      expect((n.parentElement as HTMLElement | null)?.classList.contains('mk') ?? false, `at ${i}`).toBe(false);
    }
    // after the closing marks with text after: outside the bold
    const [n, o] = pointAt(div, 7);
    expect(n.textContent).toBe(' c');
    expect(o).toBe(0);
    // a value shown by its name gets its label and stays one piece
    div.innerHTML = toHtml('x {{capture.screenshot}}');
    const placed = div.querySelector<HTMLElement>('.placed')!;
    expect(placed.getAttribute('contenteditable')).toBe('false');
    expect(placed.dataset.label).toBe('Screenshot');
    div.remove();
  });
});

describe('Enter keeps the formatting on its words (#174)', () => {
  const B = '**What happened:**';
  it('after or before a mark, the break goes outside it', () => {
    expect(newLine(B, B.length - 2, B.length - 2)).toEqual({ text: `${B}\n`, at: B.length + 1 });
    expect(newLine(B, 2, 2)).toEqual({ text: `\n${B}`, at: 1 });
    expect(newLine(`x ${B}`, 2, 2).text).toBe(`x \n${B}`);
  });
  it('inside a mark, it is closed before the break and opened after', () => {
    expect(newLine(B, 6, 6)).toEqual({ text: '**What**\n **happened:**', at: 12 });
    expect(newLine(B, 7, 7).text).toBe('**What** \n**happened:**');
    // what it gives is still bold on both lines
    for (const line of newLine(B, 6, 6).text.split('\n')) expect(hiddenAt(line).size).toBe(4);
    // nested: the inner closes first and opens last
    expect(newLine('**a *bc* d**', 6, 6).text).toBe('**a *b***\n***c* d**');
    // in a list, the next item comes between
    expect(newLine('- **ab**', 5, 5).text).toBe('- **a**\n- **b**');
  });
  it('a selection inside a mark is taken out first', () => {
    expect(newLine('**abcd**', 3, 5).text).toBe('**a**\n**d**');
  });
});

describe('values in a table (#180)', () => {
  it('are drawn in a cell as in the text around it', () => {
    const div = document.createElement('div');
    div.innerHTML = toHtml('{capture.screenshot} and {app.exe}\n| Shot |\n| --- |\n| {capture.screenshot} |');
    const cell = div.querySelector('.tw-cell[data-r="1"]')!;
    expect(cell.querySelector('.var.placed')?.getAttribute('data-label')).toBe('Screenshot');
    expect(div.querySelectorAll('.var.placed')).toHaveLength(2);
    // the cell still reads as its text
    expect(cell.textContent).toBe('{capture.screenshot}');
  });
});
