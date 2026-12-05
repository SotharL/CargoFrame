// The colour a measured time is shown in, against its target (#95): within it green, over it
// orange, over five times it red; a time with no target in the accent colour.
export type TimingKind = 'ok' | 'warn' | 'err' | 'info';

export function timingKind(ms: number, budget: number | null): TimingKind {
  if (budget === null || budget <= 0) return 'info';
  if (ms <= budget) return 'ok';
  return ms > budget * 5 ? 'err' : 'warn';
}
