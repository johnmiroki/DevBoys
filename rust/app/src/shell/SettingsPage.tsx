import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { openUrl } from '@tauri-apps/plugin-opener';
import { availableLanguages } from '../i18n';
import { Button, formatString, Glyph, Label, Select, Setting, Stack, Switch, TextEditor, TextInput } from '../kit';
import { originalAuthors, originalProjectUrl, productName, repositoryUrl } from '../product';
import { useAppSetting, type EndOfLinePreference, type Theme } from '../settings';
import { McpSetup } from './McpSetup';

const preview = `{
    "name": "DevBoys",
    "description": "A Swiss Army knife for developers",
    "tools": 60
}`;

export function SettingsPage({ version }: { version: string }) {
  const { t } = useTranslation('Settings');
  const [language, setLanguage] = useAppSetting('Language');
  const [theme, setTheme] = useAppSetting('Theme');
  const [compactMode, setCompactMode] = useAppSetting('CompactMode');
  const [smartDetection, setSmartDetection] = useAppSetting('SmartDetection');
  const [smartDetectionPaste, setSmartDetectionPaste] = useAppSetting('SmartDetectionPaste');
  const [recentTools, setRecentTools] = useAppSetting('ShowMostRecentTools');
  const [font, setFont] = useAppSetting('TextEditorFont');
  const [wrap, setWrap] = useAppSetting('TextEditorTextWrapping');
  const [lineNumbers, setLineNumbers] = useAppSetting('TextEditorLineNumbers');
  const [highlightLine, setHighlightLine] = useAppSetting('TextEditorHighlightCurrentLine');
  const [whitespace, setWhitespace] = useAppSetting('TextEditorRenderWhitespace');
  const [endOfLine, setEndOfLine] = useAppSetting('TextEditorEndOfLinePreference');
  const [pasteClearsText, setPasteClearsText] = useAppSetting('TextEditorPasteClearsText');

  const languageOptions = useMemo(() => {
    const names = new Intl.DisplayNames([navigator.language], { type: 'language' });
    return [
      { value: 'default', label: t('DefaultLanguage') },
      ...availableLanguages.map((code) => {
        let label = code;
        try {
          label = names.of(code) ?? code;
        } catch {
          label = code;
        }
        return { value: code, label: `${label} (${code})` };
      }),
    ];
  }, [t]);

  return (
    <div className="page settings-page">
      <h1 className="page-title">{t('ShortDisplayTitle')}</h1>
      <Stack gap={4}>
        <Label variant="subtitle">{t('AiAssistants')}</Label>
        <McpSetup />
        <Label variant="subtitle">{t('Appearance')}</Label>
        <Setting glyph={Glyph.Language} title={t('Language')} description={t('LanguageDescription')}>
          <Select value={language} options={languageOptions} onChange={setLanguage} ariaLabel={t('Language')} />
        </Setting>
        <Setting glyph={Glyph.Theme} title={t('AppTheme')} description={t('AppThemeDescription')}>
          <Select<Theme>
            value={theme}
            onChange={setTheme}
            options={[
              { value: 'Default', label: t('UseSystemSettings') },
              { value: 'Light', label: t('Light') },
              { value: 'Dark', label: t('Dark') },
            ]}
          />
        </Setting>
        <Setting glyph={Glyph.CompactMode} title={t('CompactMode')} description={t('CompactModeDescription')}>
          <Switch checked={compactMode} onChange={setCompactMode} />
        </Setting>

        <Label variant="subtitle">{t('Behaviors')}</Label>
        <Setting glyph={Glyph.SmartDetection} title={t('SmartDetection')} description={t('SmartDetectionDescription')}>
          <Switch checked={smartDetection} onChange={setSmartDetection} />
        </Setting>
        <Setting glyph={Glyph.Paste} title={t('SmartDetectionPaste')}>
          <Switch checked={smartDetectionPaste} onChange={setSmartDetectionPaste} />
        </Setting>
        <Setting glyph={Glyph.Recent} title={t('RecentTools')} description={t('RecentToolsDescription')}>
          <Switch checked={recentTools} onChange={setRecentTools} />
        </Setting>

        <Label variant="subtitle">{t('Editing')}</Label>
        <Setting glyph={Glyph.TextEditor} title={t('Font')}>
          <TextInput value={font} onChange={setFont} />
        </Setting>
        <Setting title={t('WordWrap')}>
          <Switch checked={wrap} onChange={setWrap} />
        </Setting>
        <Setting title={t('LineNumbers')} description={t('LineNumbersDescription')}>
          <Switch checked={lineNumbers} onChange={setLineNumbers} />
        </Setting>
        <Setting title={t('HighlightCurrentLine')} description={t('HighlightCurrentLineDescription')}>
          <Switch checked={highlightLine} onChange={setHighlightLine} />
        </Setting>
        <Setting title={t('RenderWhitespace')}>
          <Switch checked={whitespace} onChange={setWhitespace} />
        </Setting>
        <Setting title={t('EndOfLinePreference')}>
          <Select<EndOfLinePreference>
            value={endOfLine}
            onChange={setEndOfLine}
            options={[
              { value: 'TextDefault', label: t('EndOfLinePreferenceAutomatic') },
              { value: 'LF', label: t('EndOfLinePreferenceLF') },
              { value: 'CRLF', label: t('EndOfLinePreferenceCRLF') },
            ]}
          />
        </Setting>
        <Setting glyph={Glyph.Paste} title={t('PasteClearsText')} description={t('PasteClearsTextDescription')}>
          <Switch checked={pasteClearsText} onChange={setPasteClearsText} />
        </Setting>
        <div style={{ height: 160 }}>
          <TextEditor title={t('TextEditorPreview')} value={preview} language="json" readOnly commandBar={false} extendable={false} />
        </div>

        <Label variant="subtitle">{t('About')}</Label>
        <Setting glyph={Glyph.Info} title={productName} description={formatString(t('Version'), version)}>
          <Stack horizontal gap={4} wrap>
            <Button onClick={() => void openUrl(repositoryUrl)}>{t('UsefulLinksSourceCode')}</Button>
            <Button onClick={() => void openUrl(`${repositoryUrl}/blob/main/LICENSE.md`)}>{t('UsefulLinksLicense')}</Button>
            <Button onClick={() => void openUrl(`${repositoryUrl}/blob/main/rust/THIRD-PARTY-NOTICES.md`)}>
              {t('UsefulLinksThirdPartyLicenses')}
            </Button>
          </Stack>
        </Setting>
        <Setting glyph={Glyph.SupportDevelopment} title={t('SpecialThanks')} description={originalAuthors}>
          <Button onClick={() => void openUrl(originalProjectUrl)}>DevToys</Button>
        </Setting>
      </Stack>
    </div>
  );
}
