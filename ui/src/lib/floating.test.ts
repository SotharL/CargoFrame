import { describe, expect, it } from 'vitest';
import { placeUnder, fixedOrigin } from './floating';

const box = (top: number, left = 20, width = 200) => ({ top, bottom: top + 30, left, width });

describe('a list that opens under a box', () => {
  it('opens under it, at least wide enough to read', () => {
    expect(placeUnder(box(100), 1000, 800)).toEqual({ left: 20, top: 132, width: 260, maxH: 240, up: false });
  });

  it('opens over it near the bottom of the window, and stays on screen', () => {
    const p = placeUnder(box(700, 900), 1000, 800);
    expect(p.up).toBe(true);
    expect(p.top).toBe(698);
    expect(p.left + p.width).toBeLessThanOrEqual(992);
  });
});

describe('where a fixed list starts', () => {
  it('from an ancestor that is transformed, not the window', () => {
    const cell = document.createElement('div');
    cell.style.transform = 'translateX(1px)';
    const list = document.createElement('ul');
    cell.append(list);
    document.body.append(cell);
    cell.getBoundingClientRect = () => ({ left: 30, top: 400, right: 330, bottom: 600, width: 300, height: 200, x: 30, y: 400, toJSON: () => ({}) });
    expect(fixedOrigin(list)).toEqual({ left: 30, top: 400 });
    cell.style.transform = 'none';
    expect(fixedOrigin(list)).toEqual({ left: 0, top: 0 });
    cell.remove();
  });
});

describe('floatUnder', () => {
  it('takes the list out of the flow before measuring the box it opens under (#87)', async () => {
    const { floatUnder } = await import('./floating');
    const wrap = document.createElement('div');
    const list = document.createElement('ul');
    wrap.append(list);
    document.body.append(wrap);
    let positionWhenMeasured = '';
    wrap.getBoundingClientRect = () => {
      positionWhenMeasured = list.style.position;
      return { left: 10, top: 100, right: 210, bottom: 130, width: 200, height: 30, x: 10, y: 100, toJSON: () => ({}) };
    };
    const action = floatUnder(list, wrap);
    expect(positionWhenMeasured).toBe('fixed');
    expect(list.style.top).toBe('132px');
    action.destroy();
    wrap.remove();
  });
});
