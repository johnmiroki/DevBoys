import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Select, Setting, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { FormatterLayout, IndentationSetting, type FormatResponse, type Indentation } from './FormatterLayout';

type StyleLanguage = 'css' | 'scss' | 'less';

interface FormatRequest {
  input: string;
  language: StyleLanguage;
  indentation: Indentation;
}

const languages: [StyleLanguage, string][] = [
  ['css', 'CSS'],
  ['scss', 'SCSS'],
  ['less', 'Less'],
];

export default function CssFormatter({ toolId }: ToolPageProps) {
  const { t } = useTranslation('CssFormatter');
  const [language, setLanguage] = useToolSetting<StyleLanguage>(toolId, 'styleLanguage', 'css');
  const [indentation, setIndentation] = useToolSetting<Indentation>(toolId, 'indentationMode', 'twoSpaces');
  const [input, setInput] = useState('');
  const result = useToolOperation<FormatRequest, FormatResponse>(toolId, 'format', { input, language, indentation });

  return (
    <FormatterLayout
      configurationTitle={t('Configuration')}
      settings={
        <>
          <Setting glyph={''} title={t('Language')}>
            <Select<StyleLanguage>
              value={language}
              onChange={setLanguage}
              ariaLabel={t('Language')}
              options={languages.map(([value, label]) => ({ value, label }))}
            />
          </Setting>
          <IndentationSetting t={t} value={indentation} onChange={setIndentation} />
        </>
      }
      language={language}
      inputTitle={t('Input')}
      input={input}
      onInputChange={setInput}
      outputTitle={t('Output')}
      output={result.data?.output ?? ''}
    />
  );
}
