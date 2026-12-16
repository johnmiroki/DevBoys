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
