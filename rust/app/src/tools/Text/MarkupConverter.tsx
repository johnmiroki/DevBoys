import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { InfoBar, Label, Select, Setting, SplitView, Stack, TextEditor, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';

type SourceFormat = 'markdown' | 'html';
type TargetFormat = 'markdown' | 'html' | 'wikitext';

interface ConvertRequest {
  input: string;
  from: SourceFormat;
  to: TargetFormat;
}

interface ConvertResponse {
  output: string;
  error?: string;
}

const editorLanguage: Record<TargetFormat, string> = { markdown: 'markdown', html: 'html', wikitext: 'plaintext' };

export default function MarkupConverter({ toolId }: ToolPageProps) {
  const { t } = useTranslation('MarkupConverter');
  const [from, setFrom] = useToolSetting<SourceFormat>(toolId, 'from', 'markdown');
  const [to, setTo] = useToolSetting<TargetFormat>(toolId, 'to', 'wikitext');
  const [input, setInput] = useState('');
  const result = useToolOperation<ConvertRequest, ConvertResponse>(toolId, 'convert', { input, from, to });

  return (
    <Stack gap={12} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('Configuration')}</Label>
        <Setting glyph={''} title={t('FromTitle')} description={t('FromDescription')}>
          <Select
            value={from}
            onChange={setFrom}
            ariaLabel={t('FromTitle')}
            options={[
              { value: 'markdown', label: t('Markdown') },
              { value: 'html', label: t('Html') },
            ]}
          />
        </Setting>
        <Setting glyph={''} title={t('ToTitle')} description={t('ToDescription')}>
          <Select
            value={to}
            onChange={setTo}
            ariaLabel={t('ToTitle')}
            options={[
              { value: 'markdown', label: t('Markdown') },
              { value: 'html', label: t('Html') },
              { value: 'wikitext', label: t('Wikitext') },
            ]}
          />
        </Setting>
      </Stack>
      {result.data?.error && <InfoBar severity="error" title={t('ConversionFailed')} message={result.data.error} />}
      <div className="fill">
        <SplitView
          first={<TextEditor title={t('InputTitle')} value={input} onChange={setInput} language={editorLanguage[from]} />}
          second={<TextEditor title={t('OutputTitle')} value={result.data?.output ?? ''} readOnly language={editorLanguage[to]} />}
        />
      </div>
    </Stack>
  );
}
