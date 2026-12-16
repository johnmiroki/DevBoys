import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Setting, Switch, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { FormatterLayout, IndentationSetting, type FormatResponse, type Indentation } from './FormatterLayout';

interface FormatRequest {
  input: string;
  indentation: Indentation;
  sortProperties: boolean;
}

export default function JsonFormatter({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('JsonFormatter');
  const [indentation, setIndentation] = useToolSetting<Indentation>(toolId, 'indentationMode', 'twoSpaces');
  const [sortProperties, setSortProperties] = useToolSetting(toolId, 'sortProperties', false);
  const [input, setInput] = useState('');
  const result = useToolOperation<FormatRequest, FormatResponse>(toolId, 'format', { input, indentation, sortProperties });

  useEffect(() => {
    if (incoming?.dataType === 'Json') setInput(incoming.data);
  }, [incoming]);

  return (
    <FormatterLayout
      configurationTitle={t('Configuration')}
      settings={
        <>
          <IndentationSetting t={t} value={indentation} onChange={setIndentation} />
          <Setting glyph={''} title={t('SortProperties')}>
            <Switch checked={sortProperties} onChange={setSortProperties} />
          </Setting>
        </>
      }
      language="json"
      inputTitle={t('Input')}
      input={input}
      onInputChange={setInput}
      outputTitle={t('Output')}
      output={result.data?.output ?? ''}
    />
  );
}
