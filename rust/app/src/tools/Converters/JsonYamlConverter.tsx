import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Label, Select, Setting, SplitView, Stack, TextEditor, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { translateMessage, type Message } from './message';

type Conversion = 'jsonToYaml' | 'yamlToJson';
type Indentation = 'twoSpaces' | 'fourSpaces';

interface ConvertRequest {
  input: string;
  conversion: Conversion;
  indentation: Indentation;
}

interface ConvertResponse {
  output: string;
  error: Message | null;
}

export default function JsonYamlConverter({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('JsonYamlConverter');
  const [conversion, setConversion] = useToolSetting<Conversion>(toolId, 'conversionMode', 'jsonToYaml');
  const [indentation, setIndentation] = useToolSetting<Indentation>(toolId, 'indentationMode', 'twoSpaces');
  const [input, setInput] = useState('');
  const result = useToolOperation<ConvertRequest, ConvertResponse>(toolId, 'convert', { input, conversion, indentation });
  const output = result.data?.error ? translateMessage(t, result.data.error) : (result.data?.output ?? '');
  const [inputLanguage, outputLanguage] = conversion === 'jsonToYaml' ? ['json', 'yaml'] : ['yaml', 'json'];

  useEffect(() => {
    if (!incoming) return;
    if (incoming.dataType === 'Json') setConversion('jsonToYaml');
    else if (incoming.dataType === 'Yaml') setConversion('yamlToJson');
    else return;
    setInput(incoming.data);
  }, [incoming, setConversion]);

  function changeConversion(next: Conversion) {
    setConversion(next);
    setInput(output);
  }

  return (
    <Stack gap={16} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('Configuration')}</Label>
        <Setting glyph={''} title={t('ConversionTitle')} description={t('ConversionDescription')}>
          <Select<Conversion>
            value={conversion}
            onChange={changeConversion}
            options={[
              { value: 'jsonToYaml', label: t('JsonToYaml') },
              { value: 'yamlToJson', label: t('YamlToJson') },
            ]}
            ariaLabel={t('ConversionTitle')}
          />
        </Setting>
        <Setting glyph={''} title={t('Indentation')}>
          <Select<Indentation>
            value={indentation}
            onChange={setIndentation}
            options={[
              { value: 'twoSpaces', label: t('TwoSpaces') },
              { value: 'fourSpaces', label: t('FourSpaces') },
            ]}
            ariaLabel={t('Indentation')}
          />
        </Setting>
      </Stack>
      <div className="fill">
        <SplitView
          first={<TextEditor title={t('Input')} value={input} onChange={setInput} language={inputLanguage} extendable={false} />}
          second={<TextEditor title={t('Output')} value={output} language={outputLanguage} readOnly />}
        />
      </div>
    </Stack>
  );
}
