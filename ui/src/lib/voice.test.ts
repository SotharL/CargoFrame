import { describe, expect, it } from 'vitest';
import { applySaid, canTake, closest, hintsFor, pieces, voiceTarget } from './voice';

describe('the choice closest to what was said (#182)', () => {
  const priorities = ['Highest', 'High', 'Medium', 'Low', 'Lowest'];

  it('finds the choice said alone or inside a sentence, whatever the case and accents', () => {
    expect(closest('high', priorities)).toBe(1);
    expect(closest('Set it to medium please.', priorities)).toBe(2);
    expect(closest('LOWEST', priorities)).toBe(4);
    expect(closest('élevé', ['Eleve', 'Bas'])).toBe(0);
  });

  it('forgives a word spelled a little differently, and says nothing when none is meant', () => {
    expect(closest('in progres', ['To Do', 'In Progress', 'Done'])).toBe(1);
    expect(closest('colour', ['Color', 'Size'])).toBe(0);
    expect(closest('banana', priorities)).toBe(-1);
  });

  it('splits a list said aloud', () => {
    expect(pieces('bug, frontend and urgent.')).toEqual(['bug', 'frontend', 'urgent']);
    expect(pieces('rouge et bleu')).toEqual(['rouge', 'bleu']);
  });
});

describe('putting what was said in the field', () => {
  it('writes at the cursor of a text field, with a space before it', () => {
    const input = document.createElement('input');
    input.value = 'Crash when';
    document.body.append(input);
    input.setSelectionRange(10, 10);
    let told = 0;
    input.addEventListener('input', () => told++);
    expect(canTake(input)).toBe(true);
    expect(applySaid(input, 'saving a file')).toBe(true);
    expect(input.value).toBe('Crash when saving a file');
    expect(told).toBe(1);
    input.remove();
  });

  it('picks the closest choice of a dropdown, or leaves it when none is close', () => {
    const select = document.createElement('select');
    for (const [v, text] of [['', 'Choose…'], ['1', 'Bug'], ['2', 'Story'], ['3', 'Task']]) {
      select.append(new Option(text, v));
    }
    let changed = 0;
    select.addEventListener('change', () => changed++);
    expect(hintsFor(select)).toEqual(['Bug', 'Story', 'Task']);
    expect(applySaid(select, "it's a story")).toBe(true);
    expect(select.value).toBe('2');
    expect(applySaid(select, 'giraffe')).toBe(false);
    expect(select.value).toBe('2');
    expect(changed).toBe(1);
  });

  it('lets a block take it its own way', () => {
    const el = document.createElement('input');
    const got: string[] = [];
    const action = voiceTarget(el, { hints: () => ['a', 'b'], apply: (s) => got.push(s) });
    expect(hintsFor(el)).toEqual(['a', 'b']);
    applySaid(el, 'hello');
    expect(got).toEqual(['hello']);
    action.destroy();
    expect(hintsFor(el)).toEqual([]);
  });

  it('does not write in a field that cannot be changed', () => {
    const el = document.createElement('input');
    el.disabled = true;
    expect(canTake(el)).toBe(false);
    expect(canTake(document.createElement('div'))).toBe(false);
  });
});
