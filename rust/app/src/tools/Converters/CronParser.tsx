import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { InfoBar, Label, Select, Setting, Stack, Switch, TextEditor, TextInput, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { translateMessage, type Message } from './message';

interface ParseRequest {
  expression: string;
  dateFormat: string;
  includeSeconds: boolean;
  outputCount: number;
}

interface ParseResponse {
  description: string;
  schedule: string;
  error: Message | null;
}

const outputCounts = [5, 10, 25, 50, 100];

export default function CronParser({ toolId }: ToolPageProps) {
  const { t } = useTranslation('CronParser');
  const [includeSeconds, setIncludeSeconds] = useToolSetting(toolId, 'includeSeconds', true);
  const [outputCount, setOutputCount] = useToolSetting(toolId, 'outputCount', 5);
  const [dateFormat, setDateFormat] = useState('yyyy-MM-dd ddd HH:mm:ss');
  const [expression, setExpression] = useState(() => (includeSeconds ? '* * * * * *' : '* * * * *'));
  const result = useToolOperation<ParseRequest, ParseResponse>(toolId, 'parse', { expression, dateFormat, includeSeconds, outputCount });
  const error = result.data?.error ? translateMessage(t, result.data.error) : result.error;

  return (
    <Stack gap={16} style={{ height: '100%' }}>
      <Stack gap={16}>
        <Stack gap={4}>
          <Label>{t('ConfigurationTitle')}</Label>
          <Setting glyph={''} title={t('UseSecondsTitle')} description={t('UseSecondsDescription')}>
            <Switch checked={includeSeconds} onChange={setIncludeSeconds} />
          </Setting>
          <Setting glyph={''} title={t('OutputCountTitle')} description={t('OutputCountDescription')}>
            <Select<number>
              value={outputCount}
              onChange={setOutputCount}
              options={outputCounts.map((count) => ({ value: count, label: String(count) }))}
              ariaLabel={t('OutputCountTitle')}
            />
          </Setting>
          <Setting glyph={''} title={t('OutputFormatTitle')} description={t('OutputFormatDescription')}>
            <TextInput value={dateFormat} onChange={setDateFormat} placeholder={t('OutputFormatTitle')} />
          </Setting>
        </Stack>
        <TextInput title={t('InputTitle')} value={expression} onChange={setExpression} copyable monospace />
        {error && <InfoBar severity="warning" title={error} />}
        <TextInput title={t('CronDescriptionTitle')} value={result.data?.description ?? ''} readOnly copyable />
      </Stack>
      <div className="fill">
        <TextEditor title={t('OutputScheduleTitle')} value={result.data?.schedule ?? ''} readOnly />
      </div>
    </Stack>
  );
}
