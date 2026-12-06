// Data from files: the values a rule reads and their variable names.
import type { Rule, RuleFind, RuleValue } from '../lib/types';
import { t } from '../lib/i18n/index.svelte';

/** A variable name from what a person calls the value: "OS Name" → `os_name`. */
export function slug(name: string): string {
  const s = name
    .normalize('NFKD')
    .replace(/[̀-ͯ]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '_')
    .replace(/^_+|_+$/g, '')
    .slice(0, 48);
  return s || 'value';
}

/** `wanted`, or `wanted_2`, `wanted_3`… so it is not one of `taken`. */
export function unique(wanted: string, taken: Iterable<string>): string {
  const used = new Set(taken);
  if (!used.has(wanted)) return wanted;
  for (let n = 2; ; n++) {
    const k = `${wanted}_${n}`;
    if (!used.has(k)) return k;
  }
}

/** The values of a rule. */
export function valuesOf(_id: string, r: Rule): RuleValue[] {
  return r.values ?? [];
}

/** A rule with nothing in it. */
export function blankRule(): Rule {
  return {
    name: '', file: '', several: 'newest', add_to_files: false, values: [], log_time: '', max_bytes: 1048576,
  };
}

/** A rule that reads no file: all its values are made from other values. */
export const onlyCombines = (r: Rule) =>
  (r.values ?? []).length > 0 && (r.values ?? []).every((v) => v.find.type === 'combine');

/** A rule with one value made from other values, and no file. */
export function blankCombined(taken: string[]): Rule {
  const r = blankRule();
  r.values = [{ ...newValue(taken), find: { type: 'combine', choices: [{ text: '' }] } }];
  return r;
}

/** A new value, named so its variable does not clash. */
export function newValue(taken: string[]): RuleValue {
  return { key: unique('value', taken), name: '', find: { type: 'pick', lines_with: '' }, which: 'first', fallback: null };
}

/** The sentence a card shows for one value: "after “GPU:”". */
export function describe(find: RuleFind): string {
  switch (find.type) {
    case 'pick':
      return find.lines_with ? t('after “{text}”', { text: find.lines_with }) : t('from the start of a line');
    case 'retired':
      return t('made before CargoFrame 0.5.0 ({was}): select it again', { was: find.was });
    case 'combine':
      return find.choices.length === 1
        ? t('made of {text}', { text: find.choices[0]!.text })
        : t('made of {text}', { text: find.choices.map((c) => c.text).join(t(', or ')) });
  }
}
