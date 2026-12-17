import { useTranslation } from 'react-i18next';
import { useState } from 'react';
import { DataGrid, InfoBar, Label, Setting, SplitView, Stack, Switch, TextEditor, formatString, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';

interface CompareRequest {
  left: string;
  right: string;
  ignoreArrayOrder: boolean;
  keysOnly: boolean;
}

type DifferenceKind = 'onlyInLeft' | 'onlyInRight' | 'valueChanged' | 'typeChanged';

interface Difference {
  kind: DifferenceKind;
  path: string;
  leftValue?: string;
  rightValue?: string;
  leftType?: string;
  rightType?: string;
}

interface CompareResponse {
  differences: Difference[];
  leftError?: string;
  rightError?: string;
}

const kindKeys: Record<DifferenceKind, string> = {
  onlyInLeft: 'KindOnlyInLeft',
  onlyInRight: 'KindOnlyInRight',
  valueChanged: 'KindValueChanged',
  typeChanged: 'KindTypeChanged',
};

export default function JsonDiff({ toolId }: ToolPageProps) {
  const { t } = useTranslation('JsonDiff');
  const [ignoreArrayOrder, setIgnoreArrayOrder] = useToolSetting(toolId, 'ignoreArrayOrder', false);
  const [keysOnly, setKeysOnly] = useToolSetting(toolId, 'keysOnly', false);
  const [left, setLeft] = useState('');
  const [right, setRight] = useState('');
  const ready = left.trim() !== '' && right.trim() !== '';
  const result = useToolOperation<CompareRequest, CompareResponse>(toolId, 'compare', ready ? { left, right, ignoreArrayOrder, keysOnly } : null);
  const response = ready ? result.data : undefined;
  const differences = response?.differences ?? [];

  const describe = (difference: Difference) =>
    difference.kind === 'typeChanged' ? formatString(t('KindTypeChangedFormat'), difference.leftType ?? '', difference.rightType ?? '') : t(kindKeys[difference.kind]);
  const copyRows = differences.map((d) => [d.path, describe(d), d.leftValue ?? '', d.rightValue ?? '']);

  return (
    <Stack gap={12} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('Configuration')}</Label>
        <Setting glyph={'\uEF36'} title={t('IgnoreArrayOrderTitle')} description={t('IgnoreArrayOrderDescription')}>
          <Switch checked={ignoreArrayOrder} onChange={setIgnoreArrayOrder} />
        </Setting>
        <Setting glyph={'\uF4B6'} title={t('KeysOnlyTitle')} description={t('KeysOnlyDescription')}>
          <Switch checked={keysOnly} onChange={setKeysOnly} />
        </Setting>
      </Stack>
      <div className="fill">
        <SplitView
          vertical
          first={
            <SplitView
              first={<TextEditor title={t('LeftTitle')} value={left} onChange={setLeft} language="json" />}
              second={<TextEditor title={t('RightTitle')} value={right} onChange={setRight} language="json" />}
            />
          }
          second={
            <Stack gap={8} style={{ height: '100%' }}>
              {response?.leftError && <InfoBar severity="error" title={t('LeftInvalid')} message={response.leftError} />}
              {response?.rightError && <InfoBar severity="error" title={t('RightInvalid')} message={response.rightError} />}
              {response && !response.leftError && !response.rightError && differences.length === 0 && (
                <InfoBar severity="success" message={t('NoDifferences')} />
              )}
              <div className="fill">
                <DataGrid
                  title={formatString(t('DifferencesTitle'), String(differences.length))}
                  columns={[t('PathColumn'), t('DifferenceColumn'), t('LeftColumn'), t('RightColumn')]}
                  rows={differences.map((d) => [
                    <code>{d.path === '' ? t('Root') : d.path}</code>,
                    describe(d),
                    <code>{d.leftValue ?? ''}</code>,
                    <code>{d.rightValue ?? ''}</code>,
                  ])}
                  copyRows={copyRows}
                />
              </div>
            </Stack>
          }
        />
      </div>
    </Stack>
  );
}
