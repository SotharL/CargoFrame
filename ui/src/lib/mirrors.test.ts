// @vitest-environment node
//
// Lists and limits the window keeps a copy of, read from the Rust source and compared with the
// copy: a value group added on one side only (0.7.2: `system.` and `cargoframe.`, which left
// debug mode's values unread) fails here instead of on the owner's PC. One test per pair; a new
// copy of a Rust list gets its line here, unless it can be generated (limits.json, keys.json).
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { GROUPS } from './valueNames';
import { BLOCK_TYPES } from '../settings/layout/model';
import { groupOf } from '../settings/layout/automation';
import { memoryApi } from './memoryApi';
import { demoNeeds } from './demoReach';
import { FRESH } from './recent';
import { TOOLS_OF } from '../settings/layout/EditTools.svelte';

const rust = (path: string) => readFileSync(new URL(`../../../${path}`, import.meta.url), 'utf8');

/** The strings of a Rust array constant: `const NAME: [&str; N] = ["a", "b"];`. */
function strings(src: string, name: string): string[] {
  const m = new RegExp(`const ${name}: \\[&str; \\d+\\] = \\[([\\s\\S]*?)\\];`).exec(src);
  if (!m) throw new Error(`${name} not found`);
  const out = [...m[1]!.replace(/\/\/[^\n]*/g, '').matchAll(/"([^"]*)"/g)].map((x) => x[1]!);
  if (!out.length) throw new Error(`${name} read as empty`);
  return out;
}

describe('the window’s copies of the program’s lists', () => {
  const model = rust('core/layout/src/model.rs');
  const vars = rust('core/window/src/vars.rs');
  const debug = rust('app/src/debug.rs');

  it('make a new item with the value Jira reads as one (NEW_PARENT, #146)', () => {
    expect(rust('core/connectors/src/jira/mod.rs')).toContain(`pub const NEW_PARENT: &str = "${FRESH}";`);
  });

  it('offer every editing tool a layout can turn off (EditTool), on the block it belongs to', () => {
    const snake = (s: string) => s.replace(/[A-Z]/g, (c, i) => (i ? '_' : '') + c.toLowerCase());
    const tools = /pub enum EditTool \{([\s\S]*?)\n\}/.exec(model)![1]!
      .split('\n')
      .map((l) => /^\s{4}([A-Z]\w*),/.exec(l)?.[1])
      .filter((k): k is string => !!k)
      .map(snake);
    const offered = new Set([...TOOLS_OF.screenshot, ...TOOLS_OF.video].map((x) => x.id));
    expect([...offered].sort()).toEqual([...tools].sort());
  });

  it('stop a window at the rows a layout may have (MAX_ROWS)', async () => {
    const grid = rust('core/layout/src/grid.rs');
    const { MAX_ROWS } = await import('../capture/rows');
    expect(Number(/pub const MAX_ROWS: u32 = (\d+);/.exec(grid)?.[1])).toBe(MAX_ROWS);
  });

  it('offer every kind of block (BlockKind)', () => {
    const kinds = /pub enum BlockKind \{([\s\S]*?)\n\}/.exec(model)![1]!
      .split('\n')
      .map((l) => /^\s{4}([A-Z]\w*)/.exec(l)?.[1])
      .filter((k): k is string => !!k)
      .map((k) => k.replace(/([a-z])([A-Z])/g, '$1_$2').toLowerCase());
    expect(BLOCK_TYPES.map((b) => b.type).sort()).toEqual(kinds.sort());
  });

  it('know every value CargoFrame fills, each in its group (vars.rs, debug.rs)', async () => {
    const names = [...strings(vars, 'NAMES'), ...strings(debug, 'NAMES')];
    for (const n of names) {
      expect(GROUPS.some((g) => n.startsWith(g)), n).toBe(true);
      expect(groupOf(n), n).not.toBe('Other');
    }
    // the demo lists the program's values, so screenshots and tests show what a capture has
    const demo = new Set((await memoryApi().listVariables()).map((v) => v.name));
    for (const n of strings(vars, 'NAMES')) expect(demo.has(n), n).toBe(true);
  });

  it('need the fields each connector marks as required (core/connectors)', () => {
    for (const kind of ['jira', 'github', 'slack', 'discord', 'teams', 'reddit', 'google', 'x', 'bluesky', 'instagram'] as const) {
      const src = rust(`core/connectors/src/${kind}/mod.rs`);
      const found: [string, string | null][] = [];
      // `f("channel", …).required(Some("thread"))` on one line
      for (const m of src.matchAll(/f\("(\w+)"[^\n]*?\)\.required\((?:None|Some\("(\w+)"\))\)/g)) found.push([m[1]!, m[2] ?? null]);
      // `channel.required(Some("thread"))`: a field built over several lines first (Discord)
      for (const m of src.matchAll(/\b(\w+)\.required\((?:None|Some\("(\w+)"\))\)/g)) {
        if (src.includes(`"${m[1]}",`)) found.push([m[1]!, m[2] ?? null]);
      }
      const mine = demoNeeds(kind).map((n): [string, string | null] => [n.field, n.unless]);
      expect(mine.sort(), kind).toEqual(found.sort());
    }
  });
});
