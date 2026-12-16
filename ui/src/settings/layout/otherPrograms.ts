import { t } from '../../lib/i18n/index.svelte';
import type { Block } from '../../lib/types';
import { blockName } from './reach';

/** One thing another program can hand this layout, as written on `cargoframe open`. */
export interface Arg {
  arg: string;
  about: string;
}

/**
 * How another program opens this layout (#172): every block it can fill, by its id, the files and
 * the picture when the layout takes them, and the shortcut that opens it (the first, or `TRIGGER`).
 */
export function otherProgramCall(blocks: Block[], triggers: string[]): { command: string; args: Arg[] } {
  const args: Arg[] = [
    {
      arg: `--trigger ${triggers[0] ?? 'TRIGGER'}`,
      about: triggers.length ? t('The shortcut that opens this layout') : t('Add a shortcut for this layout: its name goes here'),
    },
  ];
  for (const b of blocks) {
    if (b.type === 'text' || b.type === 'dropdown' || b.type === 'tags') {
      const example = b.type === 'tags' ? 'crash,gpu' : b.type === 'dropdown' ? 'value' : 'text';
      args.push({ arg: `--set ${b.id}="${example}"`, about: blockName(b) });
    }
  }
  if (blocks.some((b) => b.type === 'files')) {
    args.push({ arg: '--file /full/path/to/a.log', about: t('A file added to the first Files block, ticked (as many as needed)') });
  }
  if (blocks.some((b) => b.type === 'screenshot')) {
    args.push({ arg: '--picture /full/path/to/shot.png', about: t('A PNG used as the screenshot instead of the screen') });
  }
  return { command: ['cargoframe open', ...args.map((a) => a.arg)].join(' '), args };
}
