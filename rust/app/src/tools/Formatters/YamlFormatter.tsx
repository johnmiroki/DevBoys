import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { InfoBar, Select, Setting, formatString, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { FormatterLayout } from './FormatterLayout';

type YamlIndentation = 'twoSpaces' | 'fourSpaces';

interface FormatRequest {
  input: string;
  indentation: YamlIndentation;
}

interface YamlError {
  line: number;
  column: number;
  message: string;
}

interface FormatResponse {
  output: string;
  valid: boolean;
  errors: YamlError[];
}

export default function YamlFormatter({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('YamlFormatter');
  const [indentation, setIndentation] = useToolSetting<YamlIndentation>(toolId, 'indentationMode', 'twoSpaces');
  const [input, setInput] = useState('');
  const result = useToolOperation<FormatRequest, FormatResponse>(toolId, 'format', { input, indentation });
  const response = result.data;

  useEffect(() => {
    if (incoming?.dataType === 'Yaml') setInput(incoming.data);
  }, [incoming]);

  const footer =
    response && input.trim() !== '' ? (
      response.valid ? (
        <InfoBar severity="success" message={t('ValidYaml')} />
      ) : (
        <InfoBar
          severity="error"
          title={t('InvalidYaml')}
          message={
            <span style={{ whiteSpace: 'pre-wrap' }}>
              {response.errors.map((error) => formatString(t('ErrorAt'), error.line, error.column, error.message)).join('\n')}
            </span>
          }
        />
      )
    ) : undefined;

  return (
    <FormatterLayout
      configurationTitle={t('Configuration')}
      settings={
        <Setting glyph={''} title={t('Indentation')}>
          <Select<YamlIndentation>
            value={indentation}
            onChange={setIndentation}
            ariaLabel={t('Indentation')}
            options={[
              { value: 'twoSpaces', label: t('TwoSpaces') },
              { value: 'fourSpaces', label: t('FourSpaces') },
            ]}
          />
        </Setting>
      }
      language="yaml"
      inputTitle={t('Input')}
      input={input}
      onInputChange={setInput}
      outputTitle={t('Output')}
      output={response?.output ?? ''}
      footer={footer}
    />
  );
}
