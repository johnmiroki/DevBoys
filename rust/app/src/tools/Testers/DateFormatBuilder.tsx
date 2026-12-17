import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, DataGrid, InfoBar, Label, Select, Setting, SplitView, Stack, TextInput, formatString, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';

type Dialect = 'dotnet' | 'java' | 'strftime' | 'moment' | 'dayjs' | 'go';
type TokenKind = 'field' | 'literal' | 'composite' | 'optional' | 'unsupported';

interface FormatRequest {
  format: string;
  dialect: Dialect;
  date: string;
}

interface Token {
  token: string;
  kind: TokenKind;
  field?: string;
  detail?: number;
  output: string;
}

interface Equivalent {
  dialect: Dialect;
  format?: string;
  missing: string[];
}

interface FormatResponse {
  output: string;
  tokens: Token[];
  equivalents: Equivalent[];
  date: string;
  error?: string;
}

const dialects: Dialect[] = ['dotnet', 'java', 'strftime', 'moment', 'dayjs', 'go'];

const examples: Record<Dialect, string> = {
  dotnet: 'dddd, dd MMMM yyyy HH:mm:ss zzz',
  java: "yyyy-MM-dd'T'HH:mm:ss.SSSXXX",
  strftime: '%A, %d %B %Y %H:%M:%S %z',
  moment: 'dddd, MMMM Do YYYY, h:mm:ss a',
  dayjs: 'YYYY-MM-DDTHH:mm:ss.SSSZ',
  go: 'Mon, 02 Jan 2006 15:04:05 -0700',
};

function pad(value: number, width = 2) {
  return String(Math.abs(value)).padStart(width, '0');
}

function localIsoNow() {
  const now = new Date();
  const offset = -now.getTimezoneOffset();
  const sign = offset < 0 ? '-' : '+';
  return (
    `${pad(now.getFullYear(), 4)}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}T${pad(now.getHours())}:${pad(now.getMinutes())}:` +
    `${pad(now.getSeconds())}.${pad(now.getMilliseconds(), 3)}${sign}${pad(Math.trunc(offset / 60))}:${pad(offset % 60)}`
  );
}

export default function DateFormatBuilder({ toolId }: ToolPageProps) {
  const { t } = useTranslation('DateFormatBuilder');
  const [dialect, setDialect] = useToolSetting<Dialect>(toolId, 'dialect', 'dotnet');
  const [format, setFormat] = useState(examples[dialect]);
  const [date, setDate] = useState(localIsoNow);
  const result = useToolOperation<FormatRequest, FormatResponse>(toolId, 'format', { format, dialect, date });
  const response = result.data;

  const explain = (token: Token) => {
    switch (token.kind) {
      case 'field':
        return formatString(t(`Field_${token.field}`), token.detail ?? '');
      case 'literal':
        return t('KindLiteral');
      case 'composite':
        return t('KindComposite');
      case 'optional':
        return t('KindOptional');
      default:
        return t('KindUnsupported');
    }
  };
  const describeEquivalent = (equivalent: Equivalent) =>
    equivalent.format ??
    (equivalent.missing.length > 0
      ? formatString(t('NoEquivalentFields'), equivalent.missing.map((field) => formatString(t(`Field_${field}`), '').trim()).join('; '))
      : t('NoEquivalentLiteral'));
  const tokens = response?.tokens ?? [];
  const equivalents = response?.equivalents ?? [];

  return (
    <Stack gap={12} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('Configuration')}</Label>
        <Setting glyph={''} title={t('DialectTitle')} description={t('DialectDescription')}>
          <Select value={dialect} onChange={setDialect} ariaLabel={t('DialectTitle')} options={dialects.map((value) => ({ value, label: t(`Dialect_${value}`) }))} />
        </Setting>
      </Stack>
      <TextInput title={t('FormatTitle')} value={format} onChange={setFormat} monospace />
      <Stack horizontal gap={8} align="end">
        <div style={{ flex: 1 }}>
          <TextInput title={t('DateTitle')} value={date} onChange={setDate} monospace error={response?.error !== undefined} />
        </div>
        <Button onClick={() => setDate(localIsoNow())}>{t('Now')}</Button>
      </Stack>
      {response?.error && <InfoBar severity="error" message={t('InvalidDate')} />}
      <TextInput title={t('OutputTitle')} value={response?.output ?? ''} readOnly copyable monospace />
      <div className="fill">
        <SplitView
          vertical
          first={
            <DataGrid
              title={t('TokensTitle')}
              columns={[t('TokenColumn'), t('MeaningColumn'), t('OutputColumn')]}
              rows={tokens.map((token) => [<code>{token.token}</code>, explain(token), <code>{token.output}</code>])}
              copyRows={tokens.map((token) => [token.token, explain(token), token.output])}
            />
          }
          second={
            <DataGrid
              title={t('EquivalentsTitle')}
              columns={[t('LanguageColumn'), t('FormatColumn')]}
              rows={equivalents.map((equivalent) => [
                t(`Dialect_${equivalent.dialect}`),
                equivalent.format !== undefined ? <code>{equivalent.format}</code> : describeEquivalent(equivalent),
              ])}
              copyRows={equivalents.map((equivalent) => [t(`Dialect_${equivalent.dialect}`), describeEquivalent(equivalent)])}
            />
          }
        />
      </div>
    </Stack>
  );
}
