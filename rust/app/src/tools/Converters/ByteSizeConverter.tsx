import { useTranslation } from 'react-i18next';
import { InfoBar, Label, Select, Setting, Stack, TextInput, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { translateMessage, type Message } from './message';

interface ConvertResponse {
  values: { unit: string; value: string }[];
  error: Message | null;
}

const unitGroups: [string, string[]][] = [
  ['DecimalBytes', ['B', 'kB', 'MB', 'GB', 'TB', 'PB', 'EB']],
  ['BinaryBytes', ['KiB', 'MiB', 'GiB', 'TiB', 'PiB', 'EiB']],
  ['Bits', ['bit', 'kbit', 'Mbit', 'Gbit', 'Tbit', 'Kibit', 'Mibit', 'Gibit']],
];

const unitOptions = unitGroups.flatMap(([, units]) => units).map((unit) => ({ value: unit, label: unit }));

export default function ByteSizeConverter({ toolId }: ToolPageProps) {
  const { t } = useTranslation('ByteSizeConverter');
  const [input, setInput] = useToolSetting(toolId, 'input', '1');
  const [unit, setUnit] = useToolSetting(toolId, 'unit', 'GiB');
  const result = useToolOperation<{ input: string; unit: string }, ConvertResponse>(toolId, 'convert', { input, unit });
  const error = result.data?.error ? translateMessage(t, result.data.error) : result.error;
  const values = new Map((result.data?.values ?? []).map(({ unit: symbol, value }) => [symbol, value]));

  return (
    <Stack gap={16}>
      <Stack gap={8}>
        <Setting title={t('Unit')} description={t('UnitDescription')}>
          <Select<string> value={unit} onChange={setUnit} options={unitOptions} ariaLabel={t('Unit')} />
        </Setting>
        <TextInput title={t('Input')} placeholder="1.5 GiB" value={input} onChange={setInput} monospace />
      </Stack>
      {error && <InfoBar severity="warning" title={error} />}
      {unitGroups.map(([group, units]) => (
        <Stack key={group} gap={8}>
          <Label>{t(group)}</Label>
          {units.map((symbol) => (
            <TextInput key={symbol} title={symbol} value={values.get(symbol) ?? ''} readOnly copyable monospace />
          ))}
        </Stack>
      ))}
    </Stack>
  );
}
