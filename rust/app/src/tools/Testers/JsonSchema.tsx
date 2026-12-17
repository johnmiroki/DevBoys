import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, DataGrid, InfoBar, Label, Select, Setting, SplitView, Stack, TextEditor, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';

type Mode = 'infer' | 'validate';

interface InferResponse {
  schema: string;
  error?: string;
}

interface SchemaError {
  instancePath: string;
  schemaPath: string;
  keyword: string;
  message: string;
}

interface ValidateResponse {
  valid: boolean;
  errors: SchemaError[];
  schemaError?: string;
  jsonError?: string;
}

export default function JsonSchema({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('JsonSchema');
  const [mode, setMode] = useToolSetting<Mode>(toolId, 'mode', 'infer');
  const [json, setJson] = useState('');
  const [schema, setSchema] = useState('');
  const hasJson = json.trim() !== '';
  const inferred = useToolOperation<{ json: string }, InferResponse>(toolId, 'infer', mode === 'infer' && hasJson ? { json } : null);
  const validation = useToolOperation<{ schema: string; json: string }, ValidateResponse>(
    toolId,
    'validate',
    mode === 'validate' && hasJson && schema.trim() !== '' ? { schema, json } : null,
  );
  const result = validation.data;
  const errors = result?.errors ?? [];

  useEffect(() => {
    if (incoming?.dataType === 'Json') setJson(incoming.data);
  }, [incoming]);

  function applyInferredSchema() {
    if (inferred.data?.schema) setSchema(inferred.data.schema);
    setMode('validate');
  }

  const configuration = (
    <Stack gap={4}>
      <Label>{t('Configuration')}</Label>
      <Setting glyph={''} title={t('ModeTitle')} description={t('ModeDescription')}>
        <Select
          value={mode}
          onChange={setMode}
          ariaLabel={t('ModeTitle')}
          options={[
            { value: 'infer', label: t('ModeInfer') },
            { value: 'validate', label: t('ModeValidate') },
          ]}
        />
      </Setting>
    </Stack>
  );

  if (mode === 'infer') {
    return (
      <Stack gap={12} style={{ height: '100%' }}>
        {configuration}
        {inferred.data?.error && <InfoBar severity="error" title={t('InvalidJson')} message={inferred.data.error} />}
        <div className="fill">
          <SplitView
            first={<TextEditor title={t('SampleJson')} value={json} onChange={setJson} language="json" />}
            second={
              <TextEditor
                title={t('InferredSchema')}
                value={hasJson ? (inferred.data?.schema ?? '') : ''}
                readOnly
                language="json"
                actions={
                  <Button onClick={applyInferredSchema} disabled={!inferred.data?.schema}>
                    {t('ValidateWithSchema')}
                  </Button>
                }
              />
            }
          />
        </div>
      </Stack>
    );
  }

  return (
    <Stack gap={12} style={{ height: '100%' }}>
      {configuration}
      <div className="fill">
        <SplitView
          vertical
          first={
            <SplitView
              first={<TextEditor title={t('Schema')} value={schema} onChange={setSchema} language="json" />}
              second={<TextEditor title={t('Json')} value={json} onChange={setJson} language="json" />}
            />
          }
          second={
            <Stack gap={8} style={{ height: '100%' }}>
              {result?.schemaError && <InfoBar severity="error" title={t('InvalidSchema')} message={result.schemaError} />}
              {result?.jsonError && <InfoBar severity="error" title={t('InvalidJson')} message={result.jsonError} />}
              {result && !result.schemaError && !result.jsonError && (
                <InfoBar severity={result.valid ? 'success' : 'error'} message={result.valid ? t('Valid') : t('Invalid')} />
              )}
              <div className="fill">
                <DataGrid
                  title={t('Errors')}
                  columns={[t('InstancePath'), t('Keyword'), t('Message'), t('SchemaPath')]}
                  rows={errors.map((e) => [<code>{e.instancePath === '' ? '/' : e.instancePath}</code>, e.keyword, e.message, <code>{e.schemaPath}</code>])}
                  copyRows={errors.map((e) => [e.instancePath, e.keyword, e.message, e.schemaPath])}
                />
              </div>
            </Stack>
          }
        />
      </div>
    </Stack>
  );
}
