import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
  DataGrid,
  formatString,
  Glyph,
  InfoBar,
  Label,
  Select,
  Setting,
  SettingGroup,
  SplitView,
  Stack,
  Switch,
  TextEditor,
  useToolOperation,
  useToolSetting,
  type ToolPageProps,
} from '../../kit';

type Conversion = 'escape' | 'unescape';
type EscapeStyle = 'utf16' | 'codePoint' | 'python' | 'utf8Bytes' | 'htmlHex' | 'htmlDecimal';

interface CharacterInfo {
  codePoint: string;
  character: string;
  name: string;
  category: string;
  categoryName: string;
  utf8: string;
  utf16: string;
  html: string;
  css: string;
  javascript: string;
  python: string;
  rust: string;
}

interface InspectResponse {
  characters: CharacterInfo[];
  total: number;
}

interface TextResponse {
  output: string;
}

const styleLabelKeys: Record<EscapeStyle, string> = {
  utf16: 'StyleUtf16',
  codePoint: 'StyleCodePoint',
  python: 'StylePython',
  utf8Bytes: 'StyleUtf8Bytes',
  htmlHex: 'StyleHtmlHex',
  htmlDecimal: 'StyleHtmlDecimal',
};

const columns: [keyof CharacterInfo, string][] = [
  ['codePoint', 'ColumnCodePoint'],
  ['character', 'ColumnCharacter'],
  ['name', 'ColumnName'],
  ['category', 'ColumnCategory'],
  ['utf8', 'ColumnUtf8'],
  ['utf16', 'ColumnUtf16'],
  ['html', 'ColumnHtml'],
  ['css', 'ColumnCss'],
  ['javascript', 'ColumnJavaScript'],
  ['python', 'ColumnPython'],
  ['rust', 'ColumnRust'],
];

/** Puts combining marks on a dotted circle and leaves controls, format characters and separators blank. */
function displayCharacter({ category, character }: CharacterInfo): string {
  if (category.startsWith('M')) return `\u25CC${character}`;
  return category.startsWith('C') || category.startsWith('Z') ? '' : character;
}

function cellText(info: CharacterInfo, field: keyof CharacterInfo): string {
  return field === 'category' ? `${info.category} (${info.categoryName})` : info[field];
}

export default function UnicodeInspector({ toolId }: ToolPageProps) {
  const { t } = useTranslation('UnicodeInspector');
  const [conversion, setConversion] = useToolSetting<Conversion>(toolId, 'conversion', 'escape');
  const [style, setStyle] = useToolSetting<EscapeStyle>(toolId, 'style', 'utf16');
  const [escapeAscii, setEscapeAscii] = useToolSetting(toolId, 'escapeAscii', false);
  const [input, setInput] = useState('');
  const converted = useToolOperation<object, TextResponse>(
    toolId,
    conversion,
    conversion === 'escape' ? { input, style, escapeAscii } : { input, style },
  );
  const output = converted.data?.output ?? '';
  const text = conversion === 'escape' ? input : output;
  const inspected = useToolOperation<{ input: string }, InspectResponse>(toolId, 'inspect', { input: text }).data;
  const characters = inspected?.characters ?? [];

  function switchConversion(escape: boolean) {
    setConversion(escape ? 'escape' : 'unescape');
    setInput(output);
  }

  return (
    <Stack gap={12} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('ConfigurationTitle')}</Label>
        <SettingGroup
          glyph={Glyph.Conversion}
          title={t('ConversionTitle')}
          description={t('ConversionDescription')}
          control={<Switch checked={conversion === 'escape'} onChange={switchConversion} onText={t('ConversionEscape')} offText={t('ConversionUnescape')} />}
        >
          <Setting title={t('StyleTitle')} description={t('StyleDescription')}>
            <Select<EscapeStyle>
              value={style}
              onChange={setStyle}
              options={(Object.keys(styleLabelKeys) as EscapeStyle[]).map((value) => ({ value, label: t(styleLabelKeys[value]) }))}
              ariaLabel={t('StyleTitle')}
            />
          </Setting>
          <Setting title={t('EscapeAsciiTitle')} description={t('EscapeAsciiDescription')}>
            <Switch checked={escapeAscii} onChange={setEscapeAscii} />
          </Setting>
        </SettingGroup>
      </Stack>
      {converted.error && <InfoBar severity="error" message={converted.error} />}
      <div className="fill">
        <SplitView
          first={<TextEditor title={t(conversion === 'escape' ? 'TextTitle' : 'EscapedTitle')} value={input} onChange={setInput} />}
          second={<TextEditor title={t(conversion === 'escape' ? 'EscapedTitle' : 'TextTitle')} value={output} readOnly />}
        />
      </div>
      {inspected && inspected.total > characters.length && (
        <InfoBar severity="informational" message={formatString(t('Truncated'), characters.length, inspected.total)} />
      )}
      <div className="fill">
        <DataGrid
          title={t('CharactersTitle')}
          columns={columns.map(([, key]) => t(key))}
          rows={characters.map((info) => columns.map(([field]) => (field === 'character' ? displayCharacter(info) : cellText(info, field))))}
          copyRows={characters.map((info) => columns.map(([field]) => cellText(info, field)))}
        />
      </div>
    </Stack>
  );
}
