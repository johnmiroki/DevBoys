import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { errorMessage, invokeTool } from '../../api';
import { Button, InfoBar, Label, NumberInput, Select, Setting, Stack, TextEditor, useToolSetting, type ToolPageProps } from '../../kit';

type Corpus =
  | 'childHarold'
  | 'decameron'
  | 'faust'
  | 'inDerFremde'
  | 'leBateauIvre'
  | 'leMasque'
  | 'loremIpsum'
  | 'nagyonFaj'
  | 'omagyar'
  | 'robinsonoKruso'
  | 'theRaven'
  | 'tierrayLuna';

type Feature = 'words' | 'sentences' | 'paragraphs';

interface GenerateRequest {
  corpus: Corpus;
  type: Feature;
  length: number;
}

interface GenerateResponse {
  output: string;
}

const corpora: [Corpus, string][] = [
  ['childHarold', 'LipsumChildHarold'],
  ['decameron', 'LipsumDecameron'],
  ['faust', 'LipsumFaust'],
  ['inDerFremde', 'LipsumInDerFremde'],
  ['leBateauIvre', 'LipsumLeBateauIvre'],
  ['leMasque', 'LipsumLeMasque'],
  ['loremIpsum', 'LipsumLoremIpsum'],
  ['nagyonFaj', 'LipsumNagyonFaj'],
  ['omagyar', 'LipsumOmagyar'],
  ['robinsonoKruso', 'LipsumRobinsonoKruso'],
  ['theRaven', 'LipsumTheRaven'],
  ['tierrayLuna', 'LipsumTierrayLuna'],
];

export default function LoremIpsumGenerator({ toolId }: ToolPageProps) {
  const { t } = useTranslation('LoremIpsumGenerator');
  const [corpus, setCorpus] = useToolSetting<Corpus>(toolId, 'lipsum', 'loremIpsum');
  const [type, setType] = useToolSetting<Feature>(toolId, 'type', 'paragraphs');
  const [length, setLength] = useToolSetting(toolId, 'length', 1);
  const [output, setOutput] = useState('');
  const [error, setError] = useState<string>();

  const generate = useCallback(() => {
    invokeTool<GenerateResponse>(toolId, 'generate', { corpus, type, length } satisfies GenerateRequest)
      .then((response) => {
        setOutput(response.output);
        setError(undefined);
      })
      .catch((reason: unknown) => setError(errorMessage(reason)));
  }, [toolId, corpus, type, length]);

  useEffect(generate, [generate]);

  return (
    <Stack gap={16} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('ConfigurationTitle')}</Label>
        <Setting glyph={'\uE178'} title={t('LipsumTitle')}>
          <Select<Corpus> value={corpus} onChange={setCorpus} options={corpora.map(([value, key]) => ({ value, label: t(key) }))} />
        </Setting>
        <Setting glyph={'\uEB28'} title={t('TypeTitle')} description={t('TypeDescription')}>
          <Select<Feature>
            value={type}
            onChange={setType}
            options={[
              { value: 'words', label: t('WordsType') },
              { value: 'sentences', label: t('SentencesType') },
              { value: 'paragraphs', label: t('ParagraphsType') },
            ]}
          />
        </Setting>
        <Setting glyph={'\uF57D'} title={t('LengthTitle')} description={t('LengthDescription')}>
          <NumberInput value={length} onChange={(value) => setLength(Math.trunc(value))} min={1} max={5000} ariaLabel={t('LengthTitle')} />
        </Setting>
      </Stack>
      {error && <InfoBar severity="error" message={error} />}
      <div className="fill">
        <TextEditor
          title={t('Output')}
          value={output}
          readOnly
          wrap="always"
          actions={
            <Button glyph={'\uF13D'} onClick={generate}>
              {t('Refresh')}
            </Button>
          }
        />
      </div>
    </Stack>
  );
}
