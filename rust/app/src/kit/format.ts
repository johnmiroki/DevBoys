/** Fills .NET-style `{0}`, `{1}` placeholders used by the original resource strings. */
export function formatString(template: string, ...args: unknown[]): string {
  return template.replace(/\{(\d+)\}/g, (match, index: string) => (Number(index) < args.length ? String(args[Number(index)]) : match));
}

const sizeUnits = ['Bytes', 'Kilobytes', 'Megabytes', 'Gigabytes', 'Terabytes'] as const;

/** Formats a byte count with the localized unit names from GlobalStrings. */
export function formatBytes(bytes: number, t: (key: string) => string): string {
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < sizeUnits.length - 1) {
    value /= 1024;
    unit++;
  }
  return `${unit === 0 ? value : value.toFixed(2)} ${t(sizeUnits[unit])}`;
}
