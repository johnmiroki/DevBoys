import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { DataGrid, Label, SplitView, Stack, TextEditor, TextInput, useToolOperation, type ToolPageProps } from '../../kit';

interface TestRequest {
  json: string;
  jsonPath: string;
}

interface TestResponse {
  output?: string;
  messageKey?: string;
}

const cheatSheet: [string, string][] = [
  ['$', 'CheatSheetRootObjectElement'],
  ['@', 'CheatSheetCurrentObjectElement'],
  ['object.property', 'CheatSheetDotNotedChildOperator'],
  ["['object'].['property']", 'CheatSheetBracketNotedChildOperator'],
  ['..property', 'CheatSheetRecursiveDescent'],
  ['*', 'CheatSheetWildcard'],
  ['[n]', 'CheatSheetSubscriptOperator'],
  ['[n1,n2]', 'CheatSheetUnionOperator'],
  ['[start:end:step]', 'CheatSheetArraySliceOperator'],
  ['?(expression)', 'CheatSheetFilterExpression'],
  ['(expression)', 'CheatSheetScriptExpression'],
];

export default function JSONPathTester({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('JsonPathTester');
  const [json, setJson] = useState('');
  const [jsonPath, setJsonPath] = useState('');
  const result = useToolOperation<TestRequest, TestResponse>(toolId, 'test', { json, jsonPath });
  const output = result.data ? (result.data.messageKey ? t(result.data.messageKey) : (result.data.output ?? '')) : '';

  useEffect(() => {
    if (incoming?.dataType === 'Json') setJson(incoming.data);
  }, [incoming]);

  return (
    <SplitView
      first={<TextEditor title={t('InputTitle')} value={json} onChange={setJson} language="json" extendable={false} />}
      second={
        <SplitView
          vertical
          first={
            <Stack gap={8} style={{ height: '100%' }}>
              <TextInput title={t('InputJsonPathTitle')} value={jsonPath} onChange={setJsonPath} monospace />
              <div className="fill">
                <TextEditor title={t('Output')} value={output} language="json" readOnly />
              </div>
            </Stack>
          }
          second={
            <DataGrid
              title={t('CheatSheetTitle')}
              columns={[t('CheatSheetSyntax'), t('CheatSheetDescription')]}
              rows={cheatSheet.map(([syntax, description]) => [
                <Label variant="body" style={{ fontWeight: 600, whiteSpace: 'nowrap' }}>
                  {syntax}
                </Label>,
                t(description),
              ])}
              copyRows={cheatSheet.map(([syntax, description]) => [syntax, t(description)])}
            />
          }
        />
      }
    />
  );
}
