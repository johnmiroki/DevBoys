import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { InfoBar, Label, Select, Setting, SplitView, Stack, TextEditor, TextInput, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';

type Language = 'typescript' | 'csharp' | 'java' | 'go' | 'rust' | 'python' | 'kotlin';

interface GenerateRequest {
  json: string;
  language: Language;
  rootTypeName: string;
}

interface GenerateResponse {
  output: string;
  error: 'InvalidJson' | null;
}

const languages: { value: Language; label: string }[] = [
  { value: 'typescript', label: 'TypeScript' },
  { value: 'csharp', label: 'C#' },
  { value: 'java', label: 'Java' },
  { value: 'go', label: 'Go' },
  { value: 'rust', label: 'Rust' },
  { value: 'python', label: 'Python' },
  { value: 'kotlin', label: 'Kotlin' },
];

export default function JsonToCodeTypes({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('JsonToCodeTypes');
  const [language, setLanguage] = useToolSetting<Language>(toolId, 'language', 'typescript');
  const [rootTypeName, setRootTypeName] = useToolSetting(toolId, 'rootTypeName', 'Root');
  const [json, setJson] = useState('');
  const result = useToolOperation<GenerateRequest, GenerateResponse>(toolId, 'generate', { json, language, rootTypeName });
  const error = result.data?.error ? t(result.data.error) : result.error;

  useEffect(() => {
    if (incoming) setJson(incoming.data);
  }, [incoming]);

  return (
    <Stack gap={16} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('Configuration')}</Label>
        <Setting glyph={''} title={t('LanguageTitle')} description={t('LanguageDescription')}>
          <Select<Language> value={language} onChange={setLanguage} options={languages} ariaLabel={t('LanguageTitle')} />
        </Setting>
        <Setting glyph={''} title={t('RootTypeNameTitle')} description={t('RootTypeNameDescription')}>
          <TextInput value={rootTypeName} onChange={setRootTypeName} placeholder="Root" />
        </Setting>
        {error && <InfoBar severity="error" message={error} />}
      </Stack>
      <div className="fill">
        <SplitView
          first={<TextEditor title={t('Input')} value={json} onChange={setJson} language="json" extendable={false} />}
          second={<TextEditor title={t('Output')} value={result.data?.output ?? ''} language={language} readOnly />}
        />
      </div>
    </Stack>
  );
}
