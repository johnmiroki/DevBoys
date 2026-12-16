import i18n from 'i18next';
import { initReactI18next } from 'react-i18next';
import en from './locales/en.json';

const localeLoaders = import.meta.glob<{ default: Record<string, Record<string, string>> }>('./locales/*.json');

export const availableLanguages: string[] = Object.keys(localeLoaders)
  .map((path) => path.slice('./locales/'.length, -'.json'.length))
  .sort();

/** Picks the best available locale for a BCP 47 language tag, falling back from region to language to English. */
export function resolveLanguage(tag: string): string {
  if (availableLanguages.includes(tag)) return tag;
  const language = tag.split('-')[0];
  if (language === 'zh') return /Hant|TW|HK|MO/.test(tag) ? 'zh-Hant' : 'zh-Hans';
  return availableLanguages.find((candidate) => candidate.split('-')[0] === language) ?? 'en';
}

export async function changeLanguage(setting: string | undefined): Promise<void> {
  const language = resolveLanguage(!setting || setting === 'default' ? navigator.language : setting);
  if (!i18n.hasResourceBundle(language, 'GlobalStrings') && language !== 'en') {
    const resources = (await localeLoaders[`./locales/${language}.json`]()).default;
    for (const [namespace, strings] of Object.entries(resources)) {
      i18n.addResourceBundle(language, namespace, strings, true, true);
    }
  }
  await i18n.changeLanguage(language);
  document.documentElement.lang = language;
  document.documentElement.dir = i18n.dir(language);
}

void i18n.use(initReactI18next).init({
  resources: { en },
  lng: 'en',
  fallbackLng: 'en',
  ns: Object.keys(en),
  defaultNS: 'GlobalStrings',
  keySeparator: false,
  nsSeparator: false,
  interpolation: { escapeValue: false },
  returnEmptyString: false,
});

export default i18n;
