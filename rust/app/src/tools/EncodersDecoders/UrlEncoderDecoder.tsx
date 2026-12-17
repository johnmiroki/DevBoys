import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Glyph, Label, Setting, Stack, Switch, TextEditor, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';

type Conversion = 'encode' | 'decode';

interface ConvertRequest {
  input: string;
  conversion: Conversion;
  multiline: boolean;
}

interface ConvertResponse {
  output: string;
}

export default function UrlEncoderDecoder({ toolId }: ToolPageProps) {
  const { t } = useTranslation('UrlEncoderDecoder');
  const [conversion, setConversion] = useToolSetting<Conversion>(toolId, 'conversionMode', 'encode');
  const [multiline, setMultiline] = useToolSetting(toolId, 'multilineMode', false);
  const [input, setInput] = useState('');
  const result = useToolOperation<ConvertRequest, ConvertResponse>(toolId, 'convert', { input, conversion, multiline });
  const output = result.data?.output ?? '';

  function switchConversion(encode: boolean) {
    setConversion(encode ? 'encode' : 'decode');
    setInput(output);
  }

  return (
    <Stack gap={12} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('ConfigurationTitle')}</Label>
        <Setting glyph={Glyph.Conversion} title={t('ConversionTitle')} description={t('ConversionDescription')}>
          <Switch checked={conversion === 'encode'} onChange={switchConversion} onText={t('ConversionEncode')} offText={t('ConversionDecode')} />
        </Setting>
        <Setting glyph={Glyph.Conversion} title={t('MultilineTitle')} description={t('MultilineDescription')}>
          <Switch checked={multiline} onChange={setMultiline} />
        </Setting>
      </Stack>
      <div className="fill">
        <TextEditor title={t('InputTitle')} value={input} onChange={setInput} wrap={conversion === 'encode' ? 'auto' : 'always'} extendable={false} />
      </div>
      <div className="fill">
        <TextEditor title={t('OutputTitle')} value={output} readOnly wrap={conversion === 'encode' ? 'always' : 'auto'} />
      </div>
    </Stack>
  );
}
