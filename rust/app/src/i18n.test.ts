import { describe, expect, it } from 'vitest';
import { availableLanguages, resolveLanguage } from './i18n';

describe('resolveLanguage', () => {
  it('lists every converted locale', () => {
    expect(availableLanguages).toContain('en');
    expect(availableLanguages).toContain('fr-FR');
    expect(availableLanguages.length).toBeGreaterThan(40);
  });

  it('matches exact locales', () => {
    expect(resolveLanguage('de-DE')).toBe('de-DE');
  });

  it('falls back from a region to a locale with the same language', () => {
    expect(resolveLanguage('fr-CA')).toBe('fr-FR');
    expect(resolveLanguage('ja')).toBe('ja-JP');
  });

  it('maps Chinese scripts and regions', () => {
    expect(resolveLanguage('zh-TW')).toBe('zh-Hant');
    expect(resolveLanguage('zh-CN')).toBe('zh-Hans');
  });

  it('falls back to English', () => {
    expect(resolveLanguage('xx-YY')).toBe('en');
  });
});

type Strings = Record<string, Record<string, string>>;

const locales = Object.fromEntries(
  Object.entries(import.meta.glob<Strings>('./locales/*.json', { eager: true, import: 'default' })).map(([path, strings]) => [
    path.slice('./locales/'.length, -'.json'.length),
    strings,
  ]),
);
const english = locales.en;
const placeholders = (text: string) => [...text.matchAll(/\{(\d+)(?::[^}]*)?\}/g)].map((match) => match[1]).sort();
const escapes = (text: string) => (text.match(/\\[nrt]/g) ?? []).sort();
const creditKeys = new Set(['FirstStartDialog/PortDescription', 'Settings/OriginalAuthors']);

describe.each(Object.keys(locales).filter((locale) => locale !== 'en'))('%s translations', (locale) => {
  const strings = locales[locale];

  it('translate every English string', () => {
    const missing = Object.entries(english).flatMap(([namespace, keys]) =>
      Object.keys(keys)
        .filter((key) => !strings[namespace]?.[key]?.trim())
        .map((key) => `${namespace}/${key}`),
    );
    expect(missing).toEqual([]);
  });

  it('keep the placeholders and escape sequences of the English strings', () => {
    const mismatched = Object.entries(english).flatMap(([namespace, keys]) =>
      Object.entries(keys)
        .filter(
          ([key, text]) =>
            strings[namespace]?.[key] &&
            (placeholders(strings[namespace][key]).join() !== placeholders(text).join() ||
              escapes(strings[namespace][key]).join() !== escapes(text).join()),
        )
        .map(([key]) => `${namespace}/${key}`),
    );
    expect(mismatched).toEqual([]);
  });
});

describe.each(Object.keys(locales))('%s strings', (locale) => {
  it('name DevToys only in the credit', () => {
    const naming = Object.entries(locales[locale]).flatMap(([namespace, keys]) =>
      Object.entries(keys)
        .filter(([key, text]) => /Dev ?Toys?/i.test(text) && !creditKeys.has(`${namespace}/${key}`))
        .map(([key]) => `${namespace}/${key}`),
    );
    expect(naming).toEqual([]);
  });
});
