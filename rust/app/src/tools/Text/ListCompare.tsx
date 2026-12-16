import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Label, Select, Setting, SplitView, Stack, Switch, TextEditor, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';

type ComparisonMode = 'aInterB' | 'aUnionB' | 'aOnly' | 'bOnly';

interface CompareRequest {
  listA: string;
  listB: string;
  caseSensitive: boolean;
  comparisonMode: ComparisonMode;
}

interface CompareResponse {
  output: string;
  title: string;
}

export default function ListCompare({ toolId }: ToolPageProps) {
  const { t } = useTranslation('ListCompare');
  const [caseSensitive, setCaseSensitive] = useToolSetting(toolId, 'caseSensitive', false);
  const [comparisonMode, setComparisonMode] = useToolSetting<ComparisonMode>(toolId, 'comparisonMode', 'aInterB');
  const [listA, setListA] = useState('');
  const [listB, setListB] = useState('');
  const result = useToolOperation<CompareRequest, CompareResponse>(toolId, 'compare', { listA, listB, caseSensitive, comparisonMode });

  return (
    <Stack gap={12} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('Configuration')}</Label>
        <Setting glyph={''} title={t('TextCaseSensitiveComparison')}>
          <Switch checked={caseSensitive} onChange={setCaseSensitive} />
        </Setting>
        <Setting glyph={''} title={t('ComparisonOptionTitle')}>
          <Select<ComparisonMode>
            value={comparisonMode}
            onChange={setComparisonMode}
            options={[
              { value: 'aInterB', label: t('AInterB') },
              { value: 'aUnionB', label: t('AUnionB') },
              { value: 'aOnly', label: t('AOnly') },
              { value: 'bOnly', label: t('BOnly') },
            ]}
          />
        </Setting>
      </Stack>
      <div className="fill">
        <SplitView
          vertical
          initialRatio={1 / 3}
          first={
            <SplitView
              first={<TextEditor title={t('ListA')} value={listA} onChange={setListA} />}
              second={<TextEditor title={t('ListB')} value={listB} onChange={setListB} />}
            />
          }
          second={<TextEditor title={result.data ? t(result.data.title) : undefined} value={result.data?.output ?? ''} readOnly />}
        />
      </div>
    </Stack>
  );
}
