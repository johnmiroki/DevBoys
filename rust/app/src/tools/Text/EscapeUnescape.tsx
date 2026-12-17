import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Glyph, InfoBar, Label, Select, Setting, Stack, Switch, TextEditor, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';

type Conversion = 'encode' | 'decode';
type Mode = 'text' | 'jsonString';

interface ConvertRequest {
  input: string;
  conversion: Conversion;
  mode: Mode;
}

interface ConvertResponse {
  output: string;
  messageKey?: string;
  message?: string;
}

export default function EscapeUnescape({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('EscapeUnescape');
  const [conversion, setConversion] = useToolSetting<Conversion>(toolId, 'conversionMode', 'encode');
  const [mode, setMode] = useToolSetting<Mode>(toolId, 'mode', 'text');
  const [input, setInput] = useState('');
  const result = useToolOperation<ConvertRequest, ConvertResponse>(toolId, 'convert', { input, conversion, mode });
  const output = result.data?.output ?? '';
  const messageKey = result.data?.messageKey;

  useEffect(() => {
    if (!incoming || incoming.dataType !== 'TextWithEscapedCharacters') return;
    setConversion('decode');
    setMode('text');
    setInput(incoming.data);
  }, [incoming, setConversion, setMode]);

  function switchConversion(escape: boolean) {
    setConversion(escape ? 'encode' : 'decode');
    setInput(output);
  }

  return (
    <Stack gap={12} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('ConfigurationTitle')}</Label>
        <Setting glyph={Glyph.Conversion} title={t('ConversionTitle')} description={t('ConversionDescription')}>
          <Switch checked={conversion === 'encode'} onChange={switchConversion} onText={t('ConversionEncode')} offText={t('ConversionDecode')} />
        </Setting>
        <Setting glyph={'\uE1D5'} title={t('ModeTitle')} description={t('ModeDescription')}>
          <Select
            value={mode}
            onChange={setMode}
            ariaLabel={t('ModeTitle')}
            options={[
              { value: 'text', label: t('ModeText') },
              { value: 'jsonString', label: t('ModeJsonString') },
            ]}
          />
        </Setting>
      </Stack>
      <div className="fill">
        <TextEditor title={t('InputTitle')} value={input} onChange={setInput} language={mode === 'jsonString' && conversion === 'encode' ? 'json' : 'plaintext'} />
      </div>
      {messageKey && <InfoBar severity="error" title={t(messageKey)} message={result.data?.message} />}
      <div className="fill">
        <TextEditor title={t('OutputTitle')} value={output} readOnly language={mode === 'jsonString' && conversion === 'decode' ? 'json' : 'plaintext'} />
      </div>
    </Stack>
  );
}
