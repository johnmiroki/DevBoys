import { describe, expect, it } from 'vitest';
import { formatBytes, formatString } from './format';

describe('formatString', () => {
  it('fills positional placeholders', () => {
    expect(formatString('File {0} is not {1}', 'a.txt', 'supported')).toBe('File a.txt is not supported');
  });

  it('leaves placeholders without arguments untouched', () => {
    expect(formatString('{0} and {1}', 'x')).toBe('x and {1}');
  });
});

describe('formatBytes', () => {
  const t = (key: string) => key;

  it('keeps small sizes in bytes', () => {
    expect(formatBytes(512, t)).toBe('512 Bytes');
  });

  it('scales to larger units', () => {
    expect(formatBytes(1536, t)).toBe('1.50 Kilobytes');
    expect(formatBytes(5 * 1024 * 1024, t)).toBe('5.00 Megabytes');
  });
});
