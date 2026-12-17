import { useTranslation } from 'react-i18next';
import { DataGrid, InfoBar, Stack, TextInput, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { translateMessage, type Message } from './message';

interface TypeRow {
  rust: string;
  c: string;
  csharp: string;
  java: string;
  bits: number;
  min: string;
  max: string;
  fits: boolean;
  wrapped: string;
}

interface CheckResponse {
  rows: TypeRow[];
  error: Message | null;
}

export default function IntegerRangeChecker({ toolId }: ToolPageProps) {
  const { t } = useTranslation('IntegerRangeChecker');
  const [value, setValue] = useToolSetting(toolId, 'value', '300');
  const result = useToolOperation<{ value: string }, CheckResponse>(toolId, 'check', { value });
  const error = result.data?.error ? translateMessage(t, result.data.error) : result.error;
  const rows = result.data?.rows ?? [];
  const cells = rows.map((row) => [row.rust, row.c, row.csharp, row.java, row.min, row.max, row.fits ? t('Yes') : t('No'), row.wrapped]);

  return (
    <Stack gap={16}>
      <TextInput title={t('Value')} placeholder="300, -1, 0xFFFF_FFFF" value={value} onChange={setValue} monospace />
      {error && <InfoBar severity="warning" title={error} />}
      <DataGrid
        title={t('Types')}
        columns={[t('Rust'), t('C'), t('CSharp'), t('Java'), t('Minimum'), t('Maximum'), t('Fits'), t('Wrapped')]}
        rows={cells}
      />
    </Stack>
  );
}
