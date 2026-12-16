import { describe, expect, it } from 'vitest';
import { otherProgramCall } from './otherPrograms';
import type { Block } from '../../lib/types';

describe('how another program opens a layout (#172)', () => {
  it('names every block it can fill, the files and the picture', () => {
    const blocks = [
      { id: 'shot', type: 'screenshot', rect: { x: 0, y: 0, w: 4, h: 4 } },
      { id: 'summary', type: 'text', title: 'Summary', rect: { x: 0, y: 4, w: 4, h: 1 } },
      { id: 'labels', type: 'tags', title: 'Labels', rect: { x: 0, y: 5, w: 4, h: 1 } },
      { id: 'logs', type: 'files', title: 'Logs', rect: { x: 0, y: 6, w: 4, h: 2 } },
    ] as unknown as Block[];
    const { command, args } = otherProgramCall(blocks, ['bug']);
    expect(command).toBe(
      'cargoframe open --trigger bug --set summary="text" --set labels="crash,gpu" --file /full/path/to/a.log --picture /full/path/to/shot.png',
    );
    expect(args.map((a) => a.about)).toContain('Summary');
    expect(otherProgramCall([], []).command).toBe('cargoframe open --trigger TRIGGER');
  });
});
