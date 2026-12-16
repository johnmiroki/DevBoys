import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Glyph, Label, Setting, Stack, Switch, TextEditor, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';

type Conversion = 'encode' | 'decode';

interface ConvertRequest {
  input: string;
  conversion: Conversion;
}

interface ConvertResponse {
  output: string;
}

export default function EscapeUnescape({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('EscapeUnescape');
  const [conversion, setConversion] = useToolSetting<Conversion>(toolId, 'conversionMode', 'encode');
  const [input, setInput] = useState('');
  const result = useToolOperation<ConvertRequest, ConvertResponse>(toolId, 'convert', { input, conversion });
  const output = result.data?.output ?? '';

  useEffect(() => {
    if (!incoming || incoming.dataType !== 'TextWithEscapedCharacters') return;
    setConversion('decode');
    setInput(incoming.data);
  }, [incoming, setConversion]);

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
      </Stack>
      <div className="fill">
        <TextEditor title={t('InputTitle')} value={input} onChange={setInput} />
      </div>
      <div className="fill">
        <TextEditor title={t('OutputTitle')} value={output} readOnly />
      </div>
    </Stack>
  );
}
