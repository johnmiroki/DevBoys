import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { FormatterLayout, IndentationSetting, type FormatResponse, type Indentation } from './FormatterLayout';

interface FormatRequest {
  input: string;
  indentation: Indentation;
}

export default function HtmlFormatter({ toolId }: ToolPageProps) {
  const { t } = useTranslation('HtmlFormatter');
  const [indentation, setIndentation] = useToolSetting<Indentation>(toolId, 'indentationMode', 'twoSpaces');
  const [input, setInput] = useState('');
  const result = useToolOperation<FormatRequest, FormatResponse>(toolId, 'format', { input, indentation });

  return (
    <FormatterLayout
      configurationTitle={t('Configuration')}
      settings={<IndentationSetting t={t} value={indentation} onChange={setIndentation} />}
      language="html"
      inputTitle={t('Input')}
      input={input}
      onInputChange={setInput}
      outputTitle={t('Output')}
      output={result.data?.output ?? ''}
    />
  );
}
