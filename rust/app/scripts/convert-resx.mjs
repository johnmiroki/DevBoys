// Converts DevToys .resx resource files into one JSON file per locale: { [namespace]: { [key]: text } }.
// Usage: node scripts/convert-resx.mjs <resx root> [<resx root> ...]
import { mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { XMLParser } from 'fast-xml-parser';

const excludedNamespaces = new Set(['ExtensionsManager', 'Other', 'TaskBar']);
const outputDir = resolve(dirname(fileURLToPath(import.meta.url)), '../src/locales');
const parser = new XMLParser({ ignoreAttributes: false, attributeNamePrefix: '', isArray: (name) => name === 'data' });

function* resxFiles(dir) {
  for (const entry of readdirSync(dir)) {
    const path = join(dir, entry);
    if (entry === 'node_modules' || entry === 'bin' || entry === 'obj' || entry.startsWith('.')) continue;
    if (statSync(path).isDirectory()) yield* resxFiles(path);
    else if (entry.endsWith('.resx')) yield path;
  }
}

function parseName(path) {
  const parts = basename(path, '.resx').split('.');
  return parts.length === 1 ? { namespace: parts[0], locale: 'en' } : { namespace: parts[0], locale: parts.slice(1).join('.') };
}

const roots = process.argv.slice(2);
if (roots.length === 0) {
  console.error('Usage: node scripts/convert-resx.mjs <resx root> [<resx root> ...]');
  process.exit(1);
}

const locales = {};
for (const root of roots) {
  for (const path of resxFiles(resolve(root))) {
    const { namespace, locale } = parseName(path);
    if (excludedNamespaces.has(namespace)) continue;
    const document = parser.parse(readFileSync(path, 'utf8'));
    const strings = {};
    for (const data of document.root?.data ?? []) {
      if (data.type || data.mimetype) continue;
      const value = typeof data.value === 'string' ? data.value : String(data.value ?? '');
      if (value !== '') strings[data.name] = value;
    }
    locales[locale] ??= {};
    locales[locale][namespace] = { ...locales[locale][namespace], ...strings };
  }
}

mkdirSync(outputDir, { recursive: true });
for (const [locale, namespaces] of Object.entries(locales)) {
  const sorted = Object.fromEntries(Object.entries(namespaces).sort(([a], [b]) => a.localeCompare(b)));
  writeFileSync(join(outputDir, `${locale}.json`), JSON.stringify(sorted, null, 1) + '\n');
}
console.log(`Wrote ${Object.keys(locales).length} locales to ${outputDir}`);
