import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
  CopyButton,
  Glyph,
  Label,
  Select,
  Setting,
  SplitView,
  Stack,
  TextEditor,
  WebView,
  useResolvedTheme,
  useToolOperation,
  useToolSetting,
  type ToolPageProps,
} from '../../kit';

type Theme = 'dark' | 'light';

interface RenderRequest {
  markdown: string;
  theme: Theme;
}

interface RenderResponse {
  html: string;
}

export default function MarkdownPreview({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('MarkdownPreview');
  const appTheme = useResolvedTheme();
  const [theme, setTheme] = useToolSetting<Theme>(toolId, 'theme', appTheme);
  const [markdown, setMarkdown] = useState('');
  const result = useToolOperation<RenderRequest, RenderResponse>(toolId, 'render', { markdown, theme });

  useEffect(() => {
    setTheme(appTheme);
  }, [appTheme, setTheme]);

  useEffect(() => {
    if (incoming?.dataType === 'Markdown') setMarkdown(incoming.data);
  }, [incoming]);

  return (
    <Stack gap={12} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('Configuration')}</Label>
        <Setting glyph={Glyph.Theme} title={t('ThemeTitle')} description={t('ThemeDescription')}>
          <Select<Theme>
            value={theme}
            onChange={setTheme}
            options={[
              { value: 'dark', label: t('DarkTheme') },
              { value: 'light', label: t('LightTheme') },
            ]}
          />
        </Setting>
      </Stack>
      <div className="fill">
        <SplitView
          first={<TextEditor title={t('Input')} value={markdown} onChange={setMarkdown} language="markdown" actions={<CopyButton text={markdown} />} />}
          second={<WebView title={t('Output')} html={result.data?.html ?? ''} />}
        />
      </div>
    </Stack>
  );
}
