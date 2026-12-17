import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { InfoBar, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { FormatterLayout, IndentationSetting, type Indentation } from './FormatterLayout';

interface ConvertRequest {
  input: string;
  indentation: Indentation;
}

interface ConvertResponse {
  output: string;
  error?: string | null;
}

export default function SpExecuteSqlConverter({ toolId }: ToolPageProps) {
  const { t } = useTranslation('SpExecuteSqlConverter');
  const [indentation, setIndentation] = useToolSetting<Indentation>(toolId, 'indentationMode', 'twoSpaces');
  const [input, setInput] = useState('');
  const result = useToolOperation<ConvertRequest, ConvertResponse>(toolId, 'convert', { input, indentation });
  const error = result.data?.error;

  return (
    <FormatterLayout
      configurationTitle={t('Configuration')}
      settings={<IndentationSetting t={t} value={indentation} onChange={setIndentation} />}
      language="sql"
      inputTitle={t('Input')}
      input={input}
      onInputChange={setInput}
      outputTitle={t('Output')}
      output={result.data?.output ?? ''}
      footer={error ? <InfoBar severity="error" message={t(error)} /> : undefined}
    />
  );
}
