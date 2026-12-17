import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Setting, Switch, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { FormatterLayout, IndentationSetting, type FormatResponse, type Indentation } from './FormatterLayout';

interface FormatRequest {
  input: string;
  indentation: Indentation;
  newLineOnAttributes: boolean;
}

export default function XmlFormatter({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('XmlFormatter');
  const [indentation, setIndentation] = useToolSetting<Indentation>(toolId, 'indentationMode', 'twoSpaces');
  const [newLineOnAttributes, setNewLineOnAttributes] = useToolSetting(toolId, 'newLineOnAttributes', false);
  const [input, setInput] = useState('');
  const result = useToolOperation<FormatRequest, FormatResponse>(toolId, 'format', { input, indentation, newLineOnAttributes });

  useEffect(() => {
    if (incoming?.dataType === 'Xml') setInput(incoming.data);
  }, [incoming]);

  return (
    <FormatterLayout
      configurationTitle={t('Configuration')}
      settings={
        <>
          <IndentationSetting t={t} value={indentation} onChange={setIndentation} />
          <Setting glyph={''} title={t('NewLineOnAttributes')} description={t('NewLineOnAttributesDescription')}>
            <Switch checked={newLineOnAttributes} onChange={setNewLineOnAttributes} />
          </Setting>
        </>
      }
      language="xml"
      inputTitle={t('Input')}
      input={input}
      onInputChange={setInput}
      outputTitle={t('Output')}
      output={result.data?.output ?? ''}
    />
  );
}
