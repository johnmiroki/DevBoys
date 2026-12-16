import { useEffect, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { invokeTool } from '../../api';
import { Button, CopyButton, DataGrid, Label, SplitView, Stack, TextEditor, useToolOperation, type ToolPageProps } from '../../kit';

type TextAction =
  | 'convertLineBreakToLF'
  | 'convertLineBreakToCRLF'
  | 'lowerCase'
  | 'upperCase'
  | 'sentenceCase'
  | 'titleCase'
  | 'camelCase'
  | 'pascalCase'
  | 'snakeCase'
  | 'constantCase'
  | 'kebabCase'
  | 'cobolCase'
  | 'trainCase'
  | 'alternatingCase'
  | 'inverseCase'
  | 'randomCase'
  | 'sortLinesAlphabetically'
  | 'sortLinesAlphabeticallyDescending'
  | 'sortLinesByLastWord'
  | 'sortLinesByLastWordDescending'
  | 'reverseLines'
  | 'shuffleLines';

interface TransformResponse {
  text: string;
}

interface TextStatistics {
  bytes: number;
  characters: number;
  words: number;
  sentences: number;
  paragraphs: number;
  lines: number;
  endOfLineSequence: string;
  wordFrequency: { word: string; count: number }[];
  characterFrequency: { character: string; display: string; count: number }[];
}

interface SelectionStatistics {
  length: number;
  startPosition: number;
  endPosition: number;
  lineNumber: number;
  columnNumber: number;
}

const actionGroups: { label: string; actions: [TextAction, string][] }[] = [
  {
    label: 'ConvertEndOfLineSequence',
    actions: [
      ['convertLineBreakToLF', 'EndOfLineSequenceLF'],
      ['convertLineBreakToCRLF', 'EndOfLineSequenceCRLF'],
    ],
  },
  {
    label: 'ConvertCase',
    actions: [
      ['lowerCase', 'LowerCase'],
      ['upperCase', 'UpperCase'],
      ['sentenceCase', 'SentenceCase'],
      ['titleCase', 'TitleCase'],
      ['camelCase', 'CamelCase'],
      ['pascalCase', 'PascalCase'],
      ['snakeCase', 'SnakeCase'],
      ['constantCase', 'ConstantCase'],
      ['kebabCase', 'KebabCase'],
      ['cobolCase', 'CobolCase'],
      ['trainCase', 'TrainCase'],
      ['alternatingCase', 'AlternatingCase'],
      ['inverseCase', 'InverseCase'],
      ['randomCase', 'RandomCase'],
    ],
  },
  {
    label: 'SortLines',
    actions: [
      ['sortLinesAlphabetically', 'Alphabetize'],
      ['sortLinesAlphabeticallyDescending', 'ReverseAlphabetize'],
      ['sortLinesByLastWord', 'AlphabetizeLast'],
      ['sortLinesByLastWordDescending', 'ReverseAlphabetizeLast'],
      ['reverseLines', 'Reverse'],
      ['shuffleLines', 'Randomize'],
    ],
  },
];

export default function TextAnalyzerAndUtilities({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('AnalyzerAndUtilities');
  const [text, setText] = useState('');
  const [originalText, setOriginalText] = useState('');
  const [showingTransformed, setShowingTransformed] = useState(false);
  const [selection, setSelection] = useState({ start: 0, length: 0 });
  const textStatistics = useToolOperation<{ text: string }, TextStatistics>(toolId, 'analyzeText', { text });
  const selectionStatistics = useToolOperation<{ text: string; start: number; length: number }, SelectionStatistics>(
    toolId,
    'analyzeSelection',
    { text, ...selection },
    0,
  );

  useEffect(() => {
    if (!incoming) return;
    setOriginalText(incoming.data);
    setText(incoming.data);
    setShowingTransformed(false);
  }, [incoming]);

  function editText(next: string) {
    setText(next);
    setOriginalText(next);
    setShowingTransformed(false);
  }

  async function apply(action: TextAction) {
    const response = await invokeTool<TransformResponse>(toolId, 'transform', { text, action }).catch(() => undefined);
    if (!response) return;
    setText(response.text);
    setShowingTransformed(true);
  }

  function showOriginalText() {
    setText(originalText);
    setShowingTransformed(false);
  }

  const entries: { title: string; value: string; heading?: boolean }[] = [];
  const titleRow = (title: string) => entries.push({ title, value: '', heading: true });
  const valueRow = (title: string, value: number | string | undefined) => entries.push({ title, value: value === undefined ? '' : String(value) });

  const selectionData = selectionStatistics.data;
  titleRow(t('SelectionStatistics'));
  valueRow(t('SelectionLength'), selectionData?.length);
  valueRow(t('SelectionStartPosition'), selectionData?.startPosition);
  valueRow(t('SelectionEndPosition'), selectionData?.endPosition);
  valueRow(t('SelectionLineNumber'), selectionData?.lineNumber);
  valueRow(t('SelectionColumnNumber'), selectionData?.columnNumber);

  const textData = textStatistics.data;
  titleRow(t('TextStatistics'));
  valueRow(t('Bytes'), textData?.bytes);
  valueRow(t('Characters'), textData?.characters);
  valueRow(t('Words'), textData?.words);
  valueRow(t('Sentences'), textData?.sentences);
  valueRow(t('Paragraphs'), textData?.paragraphs);
  valueRow(t('Lines'), textData?.lines);
  valueRow(t('EndOfLineSequence'), textData ? t(textData.endOfLineSequence) : undefined);

  if (textData && textData.wordFrequency.length > 0) {
    titleRow(t('WordFrequency'));
    textData.wordFrequency.forEach(({ word, count }) => valueRow(word, count));
  }
  if (textData && textData.characterFrequency.length > 0) {
    titleRow(t('CharacterFrequency'));
    textData.characterFrequency.forEach(({ display, count }) => valueRow(display, count));
  }

  const rows: ReactNode[][] = entries.map(({ title, value, heading }) => [
    heading ? (
      <Label variant="subtitle" style={{ whiteSpace: 'nowrap' }}>
        {title}
      </Label>
    ) : (
      title
    ),
    value,
  ]);
  const copyRows = entries.map(({ title, value }) => [title, value]);

  return (
    <Stack gap={12} style={{ height: '100%' }}>
      <Stack gap={16}>
        {actionGroups.map((group) => (
          <Stack key={group.label} gap={4}>
            <Label>{t(group.label)}</Label>
            <Stack horizontal wrap gap={4}>
              {group.actions.map(([action, label]) => (
                <Button key={action} onClick={() => void apply(action)}>
                  {t(label)}
                </Button>
              ))}
            </Stack>
          </Stack>
        ))}
      </Stack>
      <div className="fill">
        <SplitView
          initialRatio={0.72}
          first={
            <TextEditor
              title={t('TextInput')}
              value={text}
              onChange={editText}
              wrap="always"
              onSelectionChange={(start, end) => setSelection({ start, length: end - start })}
              actions={
                <>
                  <Button accent disabled={!showingTransformed} onClick={showOriginalText}>
                    {t('ShowOriginalText')}
                  </Button>
                  <CopyButton text={text} />
                </>
              }
            />
          }
          second={<DataGrid title={t('Statistics')} columns={[t('StatisticTitle'), t('StatisticValue')]} rows={rows} copyRows={copyRows} />}
        />
      </div>
    </Stack>
  );
}
