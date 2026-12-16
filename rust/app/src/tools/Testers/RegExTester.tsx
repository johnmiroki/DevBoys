import { useEffect, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import {
  DataGrid,
  Glyph,
  Label,
  Setting,
  SettingGroup,
  SplitView,
  Stack,
  Switch,
  TextEditor,
  TextInput,
  useToolOperation,
  useToolSetting,
  type HighlightColor,
  type TextHighlight,
  type ToolPageProps,
} from '../../kit';

interface Options {
  allMatches: boolean;
  ecmaScript: boolean;
  cultureInvariant: boolean;
  ignoreCase: boolean;
  ignoreWhitespace: boolean;
  singleline: boolean;
  multiline: boolean;
  rightToLeft: boolean;
}

interface MatchRequest extends Options {
  pattern: string;
  text: string;
}

/** Offsets are UTF-16 code units, like JavaScript string indexes. */
interface MatchResponse {
  spans: { start: number; length: number; color: HighlightColor }[];
  rows: { kind: 'match' | 'group'; name: string; start: number; end: number; value: string }[];
  error?: string;
}

type OptionKey = keyof Options;

const optionKeys: [OptionKey, string][] = [
  ['allMatches', 'AllMatches'],
  ['ecmaScript', 'EcmaScript'],
  ['cultureInvariant', 'CultureInvariant'],
  ['ignoreCase', 'IgnoreCase'],
  ['ignoreWhitespace', 'IgnoreWhitespace'],
  ['singleline', 'Singleline'],
  ['multiline', 'Multiline'],
  ['rightToLeft', 'RightToLeft'],
];

const disabledByEcmaScript: OptionKey[] = ['ignoreWhitespace', 'singleline', 'rightToLeft'];

type CheatSheetEntry = [category: string] | [syntax: string, description: string];

const cheatSheet: CheatSheetEntry[] = [
  ['CheatSheetCategoryCharacterClasses'],
  ['.', 'CheatSheetAnyCharacter'],
  ['[Abc]', 'CheatSheetCharacterSet'],
  ['[^Abc]', 'CheatSheetNegatedCharacterSet'],
  ['[A-Z]', 'CheatSheetCharacterRange'],
  ['[\\s\\S]', 'CheatSheetMatchAny'],
  ['\\X', 'CheatSheetUnicodeGrapheme'],
  ['\\w', 'CheatSheetWord'],
  ['\\W', 'CheatSheetNotWord'],
  ['\\d', 'CheatSheetDigit'],
  ['\\D', 'CheatSheetNotDigit'],
  ['\\s', 'CheatSheetWhitespace'],
  ['\\S', 'CheatSheetNotWhitespace'],
  ['\\h', 'CheatSheetHorizontalWhitespace'],
  ['\\H', 'CheatSheetNotHorizontalWhitespace'],
  ['\\v', 'CheatSheetVerticalWhitespace'],
  ['\\V', 'CheatSheetNotVerticalWhitespace'],
  ['\\R', 'CheatSheetLineBreak'],
  ['\\N', 'CheatSheetNotLineBreak'],
  ['\\p{L}', 'CheatSheetUnicodeCategory'],
  ['\\P{L}', 'CheatSheetNotUnicodeCategory'],
  ['\\p{Han}', 'CheatSheetUnicodeScript'],
  ['\\P{Han}', 'CheatSheetNotUnicodeScript'],
  ['CheatSheetCategoryAnchors'],
  ['\\A', 'CheatSheetBeginningOfString'],
  ['\\Z', 'CheatSheetEndOfString'],
  ['\\z', 'CheatSheetStrictEndOfString'],
  ['^', 'CheatSheetBeginning'],
  ['$', 'CheatSheetEnd'],
  ['\\b', 'CheatSheetWordBoundary'],
  ['\\B', 'CheatSheetNotWordBoundary'],
  ['\\G', 'CheatSheetPreviousMatchEnd'],
  ['CheatSheetCategoryEscapedCharacters'],
  ['\\+', 'CheatSheetReservedCharacters'],
  ['\\000', 'CheatSheetOctalEscape'],
  ['\\xFF', 'CheatSheetHexadecimalEscape'],
  ['\\x{FF}', 'CheatSheetUnicodeEscape'],
  ['\\cI', 'CheatSheetControlCharacterEscape'],
  ['\\Q...\\E', 'CheatSheetEscapeSequence'],
  ['\\t', 'CheatSheetTab'],
  ['\\n', 'CheatSheetLineFeed'],
  ['\\f', 'CheatSheetFormFeed'],
  ['\\r', 'CheatSheetCarriageReturn'],
  ['\\0', 'CheatSheetNull'],
  ['\\a', 'CheatSheetBell'],
  ['\\e', 'CheatSheetEsc'],
  ['CheatSheetCategoryGroupsReferences'],
  ['(ABC)', 'CheatSheetCapturingGroup'],
  ['(?<name>ABC)', 'CheatSheetNamedCapturingGroup'],
  ["\\k'name'", 'CheatSheetNamedReference'],
  ['\\1', 'CheatSheetNumericReference'],
  ['(?|(a)|(b))', 'CheatSheetBranchResetGroup'],
  ['(?:ABC)', 'CheatSheetNonCapturingGroup'],
  ['(?>ABC)', 'CheatSheetAtomicGroup'],
  ["(?(DEFINE)(?'foo'ABC))", 'CheatSheetDefine'],
  ["\\g'1'", 'CheatSheetNumericSubroutine'],
  ["\\g'name'", 'CheatSheetNamedSubroutine'],
  ['CheatSheetCategoryLookaround'],
  ['(?=ABC)', 'CheatSheetPositiveLookahead'],
  ['(?!ABC)', 'CheatSheetNegativeLookahead'],
  ['(?<=ABC)', 'CheatSheetPositiveLookbehind'],
  ['(?<!ABC)', 'CheatSheetNegativeLookbehind'],
  ['\\K', 'CheatSheetKeepOut'],
  ['CheatSheetCategoryQuantifiersAlternation'],
  ['+', 'CheatSheetPlus'],
  ['*', 'CheatSheetStar'],
  ['{1,3}', 'CheatSheetQuantifier'],
  ['?', 'CheatSheetOptional'],
  ['?', 'CheatSheetLazy'],
  ['+', 'CheatSheetPossessive'],
  ['|', 'CheatSheetAlternation'],
  ['CheatSheetCategorySpecial'],
  ['(?#foo)', 'CheatSheetComment'],
  ['(?(?=A)B|C)', 'CheatSheetConditional'],
  ['(?(1)B|C)', 'CheatSheetGroupConditional'],
  ['(?R)', 'CheatSheetRecursion'],
  ['(?i)', 'CheatSheetModeModifier'],
  ['CheatSheetCategorySubstitution'],
  ['$0', 'CheatSheetMatch'],
  ['$1', 'CheatSheetCaptureGroup'],
  ['\\n', 'CheatSheetEscapedCharacters'],
];

const emptyResponse: MatchResponse = { spans: [], rows: [] };

/**
 * Monaco paints overlapping decorations with whichever class comes last in the stylesheet, so a match would hide
 * its groups and an outer group its inner ones. Each match and its groups are flattened into disjoint segments
 * where the span emitted later wins, as the later highlight is drawn on top in the original.
 */
function toHighlights(spans: MatchResponse['spans']): TextHighlight[] {
  const highlights: TextHighlight[] = [];
  let index = 0;
  while (index < spans.length) {
    let next = index + 1;
    while (next < spans.length && spans[next].color !== 'blue') next++;
    const local = spans.slice(index, next);
    const bounds = [...new Set(local.flatMap((span) => [span.start, span.start + span.length]))].sort((x, y) => x - y);
    for (let b = 0; b + 1 < bounds.length; b++) {
      const [from, to] = [bounds[b], bounds[b + 1]];
      const top = local.findLast((span) => span.start <= from && span.start + span.length >= to);
      if (!top) continue;
      const last = highlights[highlights.length - 1];
      if (last && last.end === from && last.color === top.color) last.end = to;
      else highlights.push({ start: from, end: to, color: top.color });
    }
    index = next;
  }
  return highlights;
}

function useOptions(toolId: string): [Options, (key: OptionKey, value: boolean) => void] {
  const settings: Record<OptionKey, [boolean, (value: boolean) => void]> = {
    allMatches: useToolSetting(toolId, 'allMatches', true),
    ecmaScript: useToolSetting(toolId, 'ecmaScript', false),
    cultureInvariant: useToolSetting(toolId, 'cultureInvariant', false),
    ignoreCase: useToolSetting(toolId, 'ignoreCase', false),
    ignoreWhitespace: useToolSetting(toolId, 'ignoreWhitespace', false),
    singleline: useToolSetting(toolId, 'singleline', false),
    multiline: useToolSetting(toolId, 'multiline', false),
    rightToLeft: useToolSetting(toolId, 'rightToLeft', false),
  };
  const options = Object.fromEntries(optionKeys.map(([key]) => [key, settings[key][0]])) as unknown as Options;
  function set(key: OptionKey, value: boolean) {
    settings[key][1](value);
    if (key === 'ecmaScript' && value) disabledByEcmaScript.forEach((disabled) => settings[disabled][1](false));
  }
  return [options, set];
}

export default function RegExTester({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('RegExTester');
  const [options, setOption] = useOptions(toolId);
  const [pattern, setPattern] = useState('');
  const [text, setText] = useState('');
  const [selectedMatch, setSelectedMatch] = useState<number>();
  const [selectedCheat, setSelectedCheat] = useState<number>();
  const result = useToolOperation<MatchRequest, MatchResponse>(toolId, 'match', { pattern, text, ...options });

  // The original leaves the previous results in place when the expression does not compile.
  const lastGood = useRef<MatchResponse>(emptyResponse);
  if (result.data && !result.data.error) lastGood.current = result.data;
  const response = lastGood.current;

  useEffect(() => setSelectedMatch(undefined), [response]);

  useEffect(() => {
    if (incoming?.dataType === 'Text') setText(incoming.data);
  }, [incoming]);

  const highlights = toHighlights(response.spans);
  const selected = selectedMatch === undefined ? undefined : response.rows[selectedMatch];

  const matchRows: ReactNode[][] = response.rows.map((row) => [
    <span style={{ whiteSpace: 'nowrap', paddingLeft: row.kind === 'group' ? 16 : 0 }}>
      {`${t(row.kind === 'match' ? 'MatchNamePrefix' : 'MatchGroupPrefix')} ${row.name}`}
    </span>,
    <Label variant="caption" style={{ whiteSpace: 'nowrap' }}>{`${row.start}-${row.end}`}</Label>,
    <span style={{ whiteSpace: 'pre' }}>{row.value}</span>,
  ]);
  const matchCopyRows = response.rows.map((row) => [
    `${t(row.kind === 'match' ? 'MatchNamePrefix' : 'MatchGroupPrefix')} ${row.name}`,
    `${row.start}-${row.end}`,
    row.value,
  ]);

  const cheatRows: ReactNode[][] = cheatSheet.map((entry, index) =>
    entry.length === 1
      ? [
          <Label variant="subtitle" style={{ whiteSpace: 'nowrap' }}>
            {t(entry[0])}
          </Label>,
          '',
        ]
      : [
          <Stack gap={2}>
            <span style={{ whiteSpace: 'nowrap' }}>{t(entry[1])}</span>
            {selectedCheat === index && <Label variant="caption">{t(`${entry[1]}Details`)}</Label>}
          </Stack>,
          <span style={{ fontWeight: 600, whiteSpace: 'nowrap' }}>{entry[0]}</span>,
        ],
  );
  const cheatCopyRows = cheatSheet.map((entry) => (entry.length === 1 ? [t(entry[0]), ''] : [t(entry[1]), entry[0]]));

  return (
    <Stack gap={12} style={{ height: '100%' }}>
      <Stack gap={4} style={{ flexShrink: 0 }}>
        <Label>{t('Configuration')}</Label>
        <SettingGroup glyph={Glyph.Settings} title={t('Options')}>
          {optionKeys.map(([key, label]) => {
            const disabled = options.ecmaScript && disabledByEcmaScript.includes(key);
            return (
              <div key={key} style={disabled ? { opacity: 0.5 } : undefined} aria-disabled={disabled}>
                <Setting title={t(label)} description={t(`${label}Description`)}>
                  <Switch checked={options[key]} onChange={(value) => setOption(key, value)} disabled={disabled} />
                </Setting>
              </div>
            );
          })}
        </SettingGroup>
      </Stack>
      <div className="fill">
        <SplitView
          initialRatio={2 / 3}
          first={
            <Stack gap={8} style={{ height: '100%' }}>
              <TextInput title={t('RegularExpression')} value={pattern} onChange={setPattern} monospace error={!!result.data?.error} />
              <div className="fill">
                <TextEditor
                  title={t('Text')}
                  value={text}
                  onChange={setText}
                  highlights={highlights}
                  extendable={false}
                  selection={selected ? { start: selected.start, end: selected.end } : undefined}
                />
              </div>
            </Stack>
          }
          second={
            <SplitView
              vertical
              first={
                <DataGrid
                  title={t('CheatSheetTitle')}
                  columns={[t('CheatSheetDescription'), t('CheatSheetSyntax')]}
                  rows={cheatRows}
                  copyRows={cheatCopyRows}
                  selectedIndex={selectedCheat}
                  onSelect={(index) => setSelectedCheat(index === selectedCheat ? undefined : index)}
                />
              }
              second={
                <DataGrid
                  title={t('MatchInformation')}
                  columns={[t('MatchName'), t('MatchLocation'), t('MatchValue')]}
                  rows={matchRows}
                  copyRows={matchCopyRows}
                  selectedIndex={selectedMatch}
                  onSelect={(index) => setSelectedMatch(index === selectedMatch ? undefined : index)}
                />
              }
            />
          }
        />
      </div>
    </Stack>
  );
}
