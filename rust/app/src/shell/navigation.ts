export type Route =
  | { kind: 'all' }
  | { kind: 'favorites' }
  | { kind: 'group'; id: string }
  | { kind: 'tool'; id: string }
  | { kind: 'search'; query: string }
  | { kind: 'settings' }
  | { kind: 'support' };

export function sameRoute(a: Route, b: Route): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}
