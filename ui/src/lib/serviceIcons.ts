// The logos of the program's own services, when src/assets/services/ has one (#104): `jira.svg`
// is the Jira connection's. None is in the repository (see the README there); without one, the
// service shows its initial in its colour.
const files = import.meta.glob<string>('../assets/services/*.svg', { query: '?no-inline', import: 'default', eager: true });

const byKind: Record<string, string> = {};
for (const [path, url] of Object.entries(files)) {
  const kind = path.slice(path.lastIndexOf('/') + 1, -'.svg'.length);
  byKind[kind] = url;
}

/** The address of a service's own logo, or '' when there is none. */
export const serviceIcon = (kind: string): string => byKind[kind] ?? '';
