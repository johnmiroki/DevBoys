import { describe, expect, it } from 'vitest';
import { childPath, containerPaths, type JsonTreeNode } from './jsonTree';

// Path syntax as in Goessner's JSONPath article (https://goessner.net/articles/JsonPath/): dot notation for names,
// bracket notation with quotes for other names, and [n] for array indexes.
describe('childPath', () => {
  it('uses dot notation for identifiers', () => {
    expect(childPath('$', 'store')).toBe('$.store');
    expect(childPath('$.store', 'book')).toBe('$.store.book');
  });

  it('uses brackets for indexes and other names', () => {
    expect(childPath('$.store.book', 0)).toBe('$.store.book[0]');
    expect(childPath('$', 'first name')).toBe("$['first name']");
    expect(childPath('$', "it's")).toBe("$['it\\'s']");
    expect(childPath('$', '1st')).toBe("$['1st']");
  });
});

describe('containerPaths', () => {
  it('lists every object and array', () => {
    const tree: JsonTreeNode = {
      kind: 'object',
      children: [
        { key: 'a', node: { kind: 'array', children: [{ key: 0, node: { kind: 'object', children: [] } }] } },
        { key: 'b', node: { kind: 'number', value: '1' } },
      ],
    };
    expect(containerPaths(tree)).toEqual(['$', '$.a', '$.a[0]']);
  });
});
