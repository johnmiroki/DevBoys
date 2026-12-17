import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from 'react';
import { loadSettings, saveSetting } from './api';

export type Theme = 'Default' | 'Light' | 'Dark';
export type EndOfLinePreference = 'TextDefault' | 'LF' | 'CRLF';

/** The app-wide settings of DevToys (PredefinedSettings), with their defaults. */
export const appSettings = {
  IsFirstStart: true,
  LastVersionRan: '',
  Language: 'default',
  Theme: 'Default' as Theme,
  RecentTool1: '',
  RecentTool2: '',
  RecentTool3: '',
  ShowMostRecentTools: true,
  SmartDetection: true,
  SmartDetectionPaste: true,
  CompactMode: false,
  TextEditorFont: 'Cascadia Mono, Consolas, Menlo, Monaco, monospace',
  TextEditorTextWrapping: false,
  TextEditorLineNumbers: true,
  TextEditorHighlightCurrentLine: true,
  TextEditorRenderWhitespace: false,
  TextEditorEndOfLinePreference: 'TextDefault' as EndOfLinePreference,
  TextEditorPasteClearsText: true,
  FavoriteTools: [] as string[],
};

export type AppSettingKey = keyof typeof appSettings;

interface SettingsContextValue {
  values: Record<string, unknown>;
  set: (key: string, value: unknown) => void;
}

const SettingsContext = createContext<SettingsContextValue | null>(null);

export function SettingsProvider({ children }: { children: ReactNode }) {
  const [values, setValues] = useState<Record<string, unknown> | null>(null);

  useEffect(() => {
    loadSettings()
      .then(setValues)
      .catch(() => setValues({}));
  }, []);

  const set = useCallback((key: string, value: unknown) => {
    setValues((previous) => ({ ...previous, [key]: value }));
    void saveSetting(key, value);
  }, []);

  if (values === null) return null;
  return <SettingsContext.Provider value={{ values, set }}>{children}</SettingsContext.Provider>;
}

function useSettingsContext(): SettingsContextValue {
  const context = useContext(SettingsContext);
  if (!context) throw new Error('useSetting must be used inside SettingsProvider');
  return context;
}

export function useSetting<T>(key: string, defaultValue: T): [T, (value: T) => void] {
  const { values, set } = useSettingsContext();
  const value = key in values ? (values[key] as T) : defaultValue;
  const update = useCallback((next: T) => set(key, next), [key, set]);
  return [value, update];
}

export function useAppSetting<K extends AppSettingKey>(key: K): [(typeof appSettings)[K], (value: (typeof appSettings)[K]) => void] {
  return useSetting(key, appSettings[key]);
}

/** A setting that belongs to one tool, stored as `<toolId>.<key>` like DevToys' SettingDefinition names. */
export function useToolSetting<T>(toolId: string, key: string, defaultValue: T): [T, (value: T) => void] {
  return useSetting(`${toolId}.${key}`, defaultValue);
}
