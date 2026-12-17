import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { formatString, Glyph, InfoBar, Label, Select, Setting, Stack, Switch, TextEditor, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';

type ByteFormat = 'text' | 'hex' | 'binary' | 'base64' | 'decimal';
type Encoding = 'utf8' | 'ascii' | 'utf16Le' | 'utf16Be' | 'utf32Le' | 'utf32Be' | 'latin1' | 'windows1252';
type HexStyle = 'plain' | 'spaced' | 'prefixed' | 'escaped' | 'cArray';

interface ConvertRequest {
  input: string;
  inputFormat: ByteFormat;
  encoding: Encoding;
  hexStyle: HexStyle;
  uppercase: boolean;
}

interface ConvertResponse {
  error: string | null;
  byteCount: number;
  text: string | null;
  hex: string;
  binary: string;
  base64: string;
  decimal: string;
}

const formatLabelKeys: Record<ByteFormat, string> = {
  text: 'FormatText',
  hex: 'FormatHex',
  binary: 'FormatBinary',
  base64: 'FormatBase64',
  decimal: 'FormatDecimal',
};

const encodingLabelKeys: Record<Encoding, string> = {
  utf8: 'Utf8',
  ascii: 'Ascii',
  utf16Le: 'Utf16Le',
  utf16Be: 'Utf16Be',
  utf32Le: 'Utf32Le',
  utf32Be: 'Utf32Be',
  latin1: 'Latin1',
  windows1252: 'Windows1252',
};

const hexStyleLabelKeys: Record<HexStyle, string> = {
  plain: 'HexPlain',
  spaced: 'HexSpaced',
  prefixed: 'HexPrefixed',
  escaped: 'HexEscaped',
  cArray: 'HexCArray',
};

function options<T extends string>(labels: Record<T, string>, t: (key: string) => string) {
  return (Object.keys(labels) as T[]).map((value) => ({ value, label: t(labels[value]) }));
}

export default function BytesConverter({ toolId }: ToolPageProps) {
  const { t } = useTranslation('BytesConverter');
  const [inputFormat, setInputFormat] = useToolSetting<ByteFormat>(toolId, 'inputFormat', 'text');
  const [encoding, setEncoding] = useToolSetting<Encoding>(toolId, 'encoding', 'utf8');
  const [hexStyle, setHexStyle] = useToolSetting<HexStyle>(toolId, 'hexStyle', 'spaced');
  const [uppercase, setUppercase] = useToolSetting(toolId, 'uppercase', false);
  const [input, setInput] = useState('');
  const result = useToolOperation<ConvertRequest, ConvertResponse>(toolId, 'convert', { input, inputFormat, encoding, hexStyle, uppercase });
  const data = result.data;
  const error = data?.error ? t(data.error) : result.error;
  const text = data?.text ?? (data && !data.error ? t('NotText') : '');

  const outputs: [ByteFormat, string][] = [
    ['text', text],
    ['hex', data?.hex ?? ''],
    ['binary', data?.binary ?? ''],
    ['base64', data?.base64 ?? ''],
    ['decimal', data?.decimal ?? ''],
  ];

  return (
    <Stack gap={12}>
      <Stack gap={4}>
        <Label>{t('ConfigurationTitle')}</Label>
        <Setting glyph={Glyph.Conversion} title={t('InputFormatTitle')} description={t('InputFormatDescription')}>
          <Select<ByteFormat> value={inputFormat} onChange={setInputFormat} options={options(formatLabelKeys, t)} ariaLabel={t('InputFormatTitle')} />
        </Setting>
        <Setting glyph={''} title={t('EncodingTitle')} description={t('EncodingDescription')}>
          <Select<Encoding> value={encoding} onChange={setEncoding} options={options(encodingLabelKeys, t)} ariaLabel={t('EncodingTitle')} />
        </Setting>
        <Setting glyph={''} title={t('HexStyleTitle')} description={t('HexStyleDescription')}>
          <Select<HexStyle> value={hexStyle} onChange={setHexStyle} options={options(hexStyleLabelKeys, t)} ariaLabel={t('HexStyleTitle')} />
        </Setting>
        <Setting glyph={''} title={t('UppercaseTitle')}>
          <Switch checked={uppercase} onChange={setUppercase} />
        </Setting>
      </Stack>
      {error && <InfoBar severity="error" message={error} />}
      <TextEditor title={`${t('InputTitle')} (${t(formatLabelKeys[inputFormat])})`} value={input} onChange={setInput} minHeight={160} />
      <Label variant="caption">{formatString(t('ByteCount'), data?.byteCount ?? 0)}</Label>
      {outputs
        .filter(([format]) => format !== inputFormat)
        .map(([format, value]) => (
          <TextEditor key={format} title={t(formatLabelKeys[format])} value={value} readOnly wrap="always" extendable={false} minHeight={80} />
        ))}
    </Stack>
  );
}
