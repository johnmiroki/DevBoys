import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Select, Setting, Switch, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { FormatterLayout, IndentationSetting, type FormatResponse, type Indentation } from './FormatterLayout';

type SqlLanguage = 'sql' | 'tsql' | 'spark' | 'redShift' | 'postgreSql' | 'plSql' | 'n1ql' | 'mySql' | 'mariaDb' | 'db2';

interface FormatRequest {
  input: string;
  language: SqlLanguage;
  indentation: Indentation;
  useLeadingComma: boolean;
}

const languages: [SqlLanguage, string][] = [
  ['db2', 'Db2'],
  ['mariaDb', 'MariaDb'],
  ['mySql', 'MySql'],
  ['n1ql', 'N1ql'],
  ['plSql', 'PlSql'],
  ['postgreSql', 'PostgreSql'],
  ['redShift', 'RedShift'],
  ['spark', 'SparkSql'],
  ['sql', 'StandardSql'],
  ['tsql', 'TransactSql'],
];

export default function SqlFormatter({ toolId }: ToolPageProps) {
  const { t } = useTranslation('SqlFormatter');
  const [language, setLanguage] = useToolSetting<SqlLanguage>(toolId, 'sqlLanguage', 'sql');
  const [storedIndentation, setIndentation] = useToolSetting<Indentation>(toolId, 'indentationMode', 'twoSpaces');
  const [useLeadingComma, setUseLeadingComma] = useToolSetting(toolId, 'useLeadingComma', false);
  const [input, setInput] = useState('');
  const indentation = storedIndentation === 'minified' ? 'twoSpaces' : storedIndentation;
  const result = useToolOperation<FormatRequest, FormatResponse>(toolId, 'format', { input, language, indentation, useLeadingComma });

  return (
    <FormatterLayout
      configurationTitle={t('Configuration')}
      settings={
        <>
          <Setting glyph={''} title={t('SqlLanguage')}>
            <Select<SqlLanguage>
              value={language}
              onChange={setLanguage}
              ariaLabel={t('SqlLanguage')}
              options={languages.map(([value, key]) => ({ value, label: t(key) }))}
            />
          </Setting>
          <IndentationSetting t={t} value={indentation} onChange={setIndentation} minified={false} />
          <Setting glyph={''} title={t('LeadingComma')}>
            <Switch checked={useLeadingComma} onChange={setUseLeadingComma} />
          </Setting>
        </>
      }
      language="sql"
      inputTitle={t('Input')}
      input={input}
      onInputChange={setInput}
      outputTitle={t('Output')}
      output={result.data?.output ?? ''}
    />
  );
}
