/** Is the key going to a box being typed in (a field, a list, a formatted text)? Such a box keeps
 *  its own keys: Escape, Ctrl+Z, the arrows, Delete. */
export function isTyping(e: Event): boolean {
  const el = e.target;
  return el instanceof HTMLElement && (el.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(el.tagName));
}
