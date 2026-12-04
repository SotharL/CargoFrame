// The one piece of Node the tests use: reading source files next to the page. The page itself
// never runs under Node, so the real Node types are not pulled in for the whole project.
declare module 'node:fs' {
  export function readFileSync(path: URL, encoding: 'utf8'): string;
  export function readdirSync(path: URL): string[];
}
