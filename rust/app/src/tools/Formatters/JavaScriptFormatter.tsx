import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Select, Setting, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { FormatterLayout, IndentationSetting, type FormatResponse, type Indentation } from './FormatterLayout';

type ScriptLanguage = 'javaScript' | 'typeScript';

interface FormatRequest {
  input: string;
  language: ScriptLanguage;
  indentation: Indentation;
}

export default function JavaScriptFormatter({ toolId }: ToolPageProps) {
  const { t } = useTranslation('JavaScriptFormatter');
  const [language, setLanguage] = useToolSetting<ScriptLanguage>(toolId, 'scriptLanguage', 'javaScript');
  const [indentation, setIndentation] = useToolSetting<Indentation>(toolId, 'indentationMode', 'twoSpaces');
  const [input, setInput] = useState('');
  const result = useToolOperation<FormatRequest, FormatResponse>(toolId, 'format', { input, language, indentation });

  return (
    <FormatterLayout
      configurationTitle={t('Configuration')}
      settings={
        <>
          <Setting glyph={''} title={t('Language')}>
            <Select<ScriptLanguage>
              value={language}
              onChange={setLanguage}
              ariaLabel={t('Language')}
              options={[
                { value: 'javaScript', label: 'JavaScript' },
                { value: 'typeScript', label: 'TypeScript' },
              ]}
            />
          </Setting>
          <IndentationSetting t={t} value={indentation} onChange={setIndentation} />
        </>
      }
      language={language === 'typeScript' ? 'typescript' : 'javascript'}
      inputTitle={t('Input')}
      input={input}
      onInputChange={setInput}
      outputTitle={t('Output')}
      output={result.data?.output ?? ''}
    />
  );
}
