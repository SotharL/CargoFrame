/** How many changes back Ctrl+Z can go. */
export const HISTORY_LIMIT = 50;

/**
 * The states something went through, for Ctrl+Z and Ctrl+Shift+Z. Each state is a string (a
 * JSON snapshot), so a state recorded twice in a row is one, and a state is never shared with
 * the thing it was taken from.
 */
export function createHistory(start: string, limit = HISTORY_LIMIT) {
  let past = $state<string[]>([]);
  let future = $state<string[]>([]);
  let present = start;

  return {
    get canUndo() { return past.length > 0; },
    get canRedo() { return future.length > 0; },
    get present() { return present; },
    /** A new state: what was undone can no longer be redone. False when nothing changed. */
    record(next: string): boolean {
      if (next === present) return false;
      past = [...past, present].slice(-limit);
      future = [];
      present = next;
      return true;
    },
    /** The same state written another way (a new id): no step of its own. */
    rebase(next: string) {
      present = next;
    },
    /** The state before, or null when there is none. */
    undo(): string | null {
      const before = past.at(-1);
      if (before === undefined) return null;
      past = past.slice(0, -1);
      future = [present, ...future];
      present = before;
      return before;
    },
    /** The state undone last, or null. */
    redo(): string | null {
      const after = future[0];
      if (after === undefined) return null;
      future = future.slice(1);
      past = [...past, present].slice(-limit);
      present = after;
      return after;
    },
  };
}

export type History = ReturnType<typeof createHistory>;
