import { useTranslation } from 'react-i18next';
import { InfoBar, Label, Select, Setting, Stack, TextInput, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { translateMessage, type Message } from './message';

type Unit = 'milliseconds' | 'seconds' | 'minutes' | 'hours' | 'days' | 'weeks';

interface DurationView {
  totals: { unit: Unit; value: string }[];
  compound: string;
  clock: string;
  hoursClock: string;
  iso8601: string;
}

interface ConvertResponse {
  duration: DurationView | null;
  error: Message | null;
}

const units: [Unit, string][] = [
  ['milliseconds', 'Milliseconds'],
  ['seconds', 'Seconds'],
  ['minutes', 'Minutes'],
  ['hours', 'Hours'],
  ['days', 'Days'],
  ['weeks', 'Weeks'],
];

export default function DurationConverter({ toolId }: ToolPageProps) {
  const { t } = useTranslation('DurationConverter');
  const [input, setInput] = useToolSetting(toolId, 'input', '1d 2h 3m');
  const [unit, setUnit] = useToolSetting<Unit>(toolId, 'unit', 'seconds');
  const result = useToolOperation<{ input: string; unit: Unit }, ConvertResponse>(toolId, 'convert', { input, unit });
  const duration = result.data?.duration;
  const error = result.data?.error ? translateMessage(t, result.data.error) : result.error;
  const totals = new Map((duration?.totals ?? []).map(({ unit: name, value }) => [name, value]));

  return (
    <Stack gap={16}>
      <Stack gap={8}>
        <Setting title={t('Unit')} description={t('UnitDescription')}>
          <Select<Unit> value={unit} onChange={setUnit} options={units.map(([value, label]) => ({ value, label: t(label) }))} ariaLabel={t('Unit')} />
        </Setting>
        <TextInput title={t('Input')} placeholder="1d 2h 3m, 01:02:03.5, PT1H30M" value={input} onChange={setInput} monospace />
      </Stack>
      {error && <InfoBar severity="warning" title={error} />}
      <Stack gap={8}>
        <Label>{t('Totals')}</Label>
        {units.map(([value, label]) => (
          <TextInput key={value} title={t(label)} value={totals.get(value) ?? ''} readOnly copyable monospace />
        ))}
      </Stack>
      <Stack gap={8}>
        <Label>{t('Forms')}</Label>
        <TextInput title={t('Compound')} value={duration?.compound ?? ''} readOnly copyable monospace />
        <TextInput title={t('Clock')} value={duration?.clock ?? ''} readOnly copyable monospace />
        <TextInput title={t('HoursClock')} value={duration?.hoursClock ?? ''} readOnly copyable monospace />
        <TextInput title={t('Iso8601')} value={duration?.iso8601 ?? ''} readOnly copyable monospace />
      </Stack>
    </Stack>
  );
}
