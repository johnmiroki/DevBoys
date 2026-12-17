export type JsonNodeKind = 'object' | 'array' | 'string' | 'number' | 'boolean' | 'null' | 'undefined';

/** A value of the formatted JSON, as the JsonFormatter `tree` operation returns it. */
export interface JsonTreeNode {
  kind: JsonNodeKind;
  value?: string;
  children?: JsonTreeChild[];
}

export interface JsonTreeChild {
  key: string | number;
  node: JsonTreeNode;
}

const identifier = /^[A-Za-z_$][A-Za-z0-9_$]*$/;

/** Appends a member to a JSONPath: `.name` for identifiers, `['other name']` otherwise and `[3]` for array indexes. */
export function childPath(parent: string, key: string | number): string {
  if (typeof key === 'number') return `${parent}[${key}]`;
  if (identifier.test(key)) return `${parent}.${key}`;
  return `${parent}['${key.replace(/\\/g, '\\\\').replace(/'/g, "\\'")}']`;
}

/** The paths of every object and array in the tree, root included. */
export function containerPaths(node: JsonTreeNode, path = '$', into: string[] = []): string[] {
  if (!node.children) return into;
  into.push(path);
  for (const child of node.children) containerPaths(child.node, childPath(path, child.key), into);
  return into;
}
