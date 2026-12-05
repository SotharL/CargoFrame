import { describe, expect, it } from 'vitest';
import { timingKind } from './performance';

describe('the colour of a measured time (#95)', () => {
  it('is green within its target, orange over it, red over five times it, the accent without one', () => {
    expect(timingKind(60, 150)).toBe('ok');
    expect(timingKind(150, 150)).toBe('ok');
    expect(timingKind(151, 150)).toBe('warn');
    expect(timingKind(750, 150)).toBe('warn');
    expect(timingKind(751, 150)).toBe('err');
    expect(timingKind(4250, null)).toBe('info');
  });
});
