import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Glyph, Label, Select, Setting, SettingGroup, Stack, Switch, TextEditor, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';

type Conversion = 'encode' | 'decode';
type Encoding = 'utf8' | 'ascii';

interface ConvertRequest {
  input: string;
  conversion: Conversion;
  encoding: Encoding;
  multiline: boolean;
}

interface ConvertResponse {
  output: string;
}

export default function Base64TextEncoderDecoder({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('Base64TextEncoderDecoder');
  const [conversion, setConversion] = useToolSetting<Conversion>(toolId, 'conversionMode', 'encode');
  const [encoding, setEncoding] = useToolSetting<Encoding>(toolId, 'encoder', 'utf8');
  const [multiline, setMultiline] = useToolSetting(toolId, 'multilineMode', false);
  const [input, setInput] = useState('');
  const result = useToolOperation<ConvertRequest, ConvertResponse>(toolId, 'convert', { input, conversion, encoding, multiline });
  const output = (result.data?.output ?? '')
    .split('\n')
    .map((line) => (line === 'InvalidBase64' ? t('InvalidBase64') : line))
    .join('\n');

  useEffect(() => {
    if (!incoming) return;
    setConversion(incoming.dataType === 'Base64Text' ? 'decode' : 'encode');
    setInput(incoming.data);
  }, [incoming, setConversion]);

  function switchConversion(encode: boolean) {
    setConversion(encode ? 'encode' : 'decode');
    setInput(result.data && result.data.output !== 'InvalidBase64' ? result.data.output : '');
  }

  return (
    <Stack gap={12} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('ConfigurationTitle')}</Label>
        <SettingGroup
          glyph={Glyph.Conversion}
          title={t('ConversionTitle')}
          description={t('ConversionDescription')}
          control={<Switch checked={conversion === 'encode'} onChange={switchConversion} onText={t('ConversionEncode')} offText={t('ConversionDecode')} />}
        >
          <Setting title={t('EncodingTitle')} description={t('EncodingDescription')}>
            <Select<Encoding>
              value={encoding}
              onChange={setEncoding}
              options={[
                { value: 'utf8', label: t('Utf8') },
                { value: 'ascii', label: t('Ascii') },
              ]}
            />
          </Setting>
          <Setting title={t('MultilineTitle')} description={t('MultilineOptionDescription')}>
            <Switch checked={multiline} onChange={setMultiline} />
          </Setting>
        </SettingGroup>
      </Stack>
      <div className="fill">
        <TextEditor title={t('InputTitle')} value={input} onChange={setInput} wrap={conversion === 'encode' ? 'auto' : 'always'} />
      </div>
      <div className="fill">
        <TextEditor title={t('OutputTitle')} value={output} readOnly wrap={conversion === 'encode' ? 'always' : 'auto'} />
      </div>
    </Stack>
  );
}
