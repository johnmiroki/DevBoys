import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { errorMessage, invokeTool } from '../../api';
import {
  Button,
  InfoBar,
  Label,
  NumberInput,
  Select,
  Setting,
  SettingGroup,
  Stack,
  Switch,
  TextEditor,
  TextInput,
  formatString,
  useToolSetting,
  type ToolPageProps,
} from '../../kit';

type PasswordMode = 'characters' | 'passphrase';

type Capitalization = 'lowercase' | 'firstLetter' | 'uppercase';

interface GenerateRequest {
  length: number;
  uppercase: boolean;
  lowercase: boolean;
  digits: boolean;
  specialCharacters: boolean;
  excludedCharacters: string;
  count: number;
  excludeAmbiguous: boolean;
  mode: PasswordMode;
  wordCount: number;
  separator: string;
  capitalization: Capitalization;
}

const minLength = 5;
const maxLength = 128;

function LengthControl({ value, onChange, label }: { value: number; onChange: (value: number) => void; label: string }) {
  return (
    <Stack horizontal gap={12} align="center">
      <input
        type="range"
        min={minLength}
        max={maxLength}
        value={value}
        aria-label={label}
        style={{ width: 200, accentColor: 'var(--accent)' }}
        onChange={(event) => onChange(Number(event.target.value))}
      />
      <NumberInput value={value} onChange={(next) => onChange(Math.trunc(next))} min={minLength} max={maxLength} ariaLabel={label} />
    </Stack>
  );
}

interface GenerateResponse {
  output: string;
  warning: 'NoCharacterSetsWarning' | null;
}

export default function PasswordGenerator({ toolId }: ToolPageProps) {
  const { t } = useTranslation('PasswordGenerator');
  const [uppercase, setUppercase] = useToolSetting(toolId, 'uppercase', true);
  const [lowercase, setLowercase] = useToolSetting(toolId, 'lowercase', true);
  const [digits, setDigits] = useToolSetting(toolId, 'numbers', true);
  const [specialCharacters, setSpecialCharacters] = useToolSetting(toolId, 'specialCharacters', true);
  const [excludedCharacters, setExcludedCharacters] = useToolSetting(toolId, 'excludedCharacters', '');
  const [length, setLength] = useToolSetting(toolId, 'length', 30);
  const [count, setCount] = useToolSetting(toolId, 'passwordsToGenerate', 1);
  const [excludeAmbiguous, setExcludeAmbiguous] = useToolSetting(toolId, 'excludeAmbiguous', false);
  const [mode, setMode] = useToolSetting<PasswordMode>(toolId, 'mode', 'characters');
  const [wordCount, setWordCount] = useToolSetting(toolId, 'wordCount', 6);
  const [separator, setSeparator] = useToolSetting(toolId, 'separator', '-');
  const [capitalization, setCapitalization] = useToolSetting<Capitalization>(toolId, 'capitalization', 'lowercase');
  const [response, setResponse] = useState<GenerateResponse>({ output: '', warning: null });
  const [error, setError] = useState<string>();

  const generate = useCallback(() => {
    const request: GenerateRequest = {
      length,
      uppercase,
      lowercase,
      digits,
      specialCharacters,
      excludedCharacters,
      count,
      excludeAmbiguous,
      mode,
      wordCount,
      separator,
      capitalization,
    };
    invokeTool<GenerateResponse>(toolId, 'generate', request)
      .then((next) => {
        setResponse(next);
        setError(undefined);
      })
      .catch((reason: unknown) => setError(errorMessage(reason)));
  }, [
    toolId,
    length,
    uppercase,
    lowercase,
    digits,
    specialCharacters,
    excludedCharacters,
    count,
    excludeAmbiguous,
    mode,
    wordCount,
    separator,
    capitalization,
  ]);

  useEffect(generate, [generate]);

  const excludedState = excludedCharacters.length === 0 ? '' : formatString(t('ExcludedCharactersDescriptionState'), excludedCharacters);
  const groupDescription = [
    lowercase && t('LowercaseDescriptionStateOn'),
    uppercase && t('UppercaseDescriptionStateOn'),
    digits && t('DigitsDescriptionStateOn'),
    specialCharacters && t('SpecialCharactersDescriptionStateOn'),
    excludeAmbiguous && t('ExcludeAmbiguousDescriptionStateOn'),
    excludedState,
  ]
    .filter(Boolean)
    .join(', ');

  return (
    <Stack gap={16} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('ConfigurationTitle')}</Label>
        <Setting glyph={'\uE8C9'} title={t('ModeTitle')} description={t('ModeDescription')}>
          <Select<PasswordMode>
            value={mode}
            onChange={setMode}
            options={[
              { value: 'characters', label: t('ModeCharacters') },
              { value: 'passphrase', label: t('ModePassphrase') },
            ]}
          />
        </Setting>
        {mode === 'passphrase' ? (
          <SettingGroup
            glyph={'\uF57D'}
            title={t('WordCount')}
            description={t('WordCountDescription')}
            control={
              <NumberInput value={wordCount} onChange={(value) => setWordCount(Math.trunc(value))} min={1} max={64} ariaLabel={t('WordCount')} />
            }
          >
            <Setting title={t('Separator')} description={t('SeparatorDescription')}>
              <TextInput value={separator} onChange={setSeparator} />
            </Setting>
            <Setting title={t('Capitalization')}>
              <Select<Capitalization>
                value={capitalization}
                onChange={setCapitalization}
                options={[
                  { value: 'lowercase', label: t('CapitalizationLowercase') },
                  { value: 'firstLetter', label: t('CapitalizationFirstLetter') },
                  { value: 'uppercase', label: t('CapitalizationUppercase') },
                ]}
              />
            </Setting>
            <Setting title={t('WordListAttribution')} description={t('WordListAttributionDescription')} />
          </SettingGroup>
        ) : (
          <SettingGroup
            glyph={'\uF57D'}
            title={t('Length')}
            description={groupDescription}
            control={<LengthControl value={length} onChange={setLength} label={t('Length')} />}
          >
            <Setting title={t('Lowercase')} description={t('LowercaseDescription')}>
              <Switch checked={lowercase} onChange={setLowercase} />
            </Setting>
            <Setting title={t('Uppercase')} description={t('UppercaseDescription')}>
              <Switch checked={uppercase} onChange={setUppercase} />
            </Setting>
            <Setting title={t('Digits')} description={t('DigitsDescription')}>
              <Switch checked={digits} onChange={setDigits} />
            </Setting>
            <Setting title={t('SpecialCharacters')} description={t('SpecialCharactersDescription')}>
              <Switch checked={specialCharacters} onChange={setSpecialCharacters} />
            </Setting>
            <Setting title={t('ExcludeAmbiguous')} description={t('ExcludeAmbiguousDescription')}>
              <Switch checked={excludeAmbiguous} onChange={setExcludeAmbiguous} />
            </Setting>
            <Setting title={t('ExcludeCharacters')} description={excludedState}>
              <TextInput value={excludedCharacters} onChange={setExcludedCharacters} />
            </Setting>
          </SettingGroup>
        )}
        <Setting glyph={'\uF57D'} title={t('GenerateCount')} description={t('GenerateCountDescription')}>
          <NumberInput value={count} onChange={(value) => setCount(Math.trunc(value))} min={1} max={10000} ariaLabel={t('GenerateCount')} />
        </Setting>
        {response.warning && <InfoBar severity="warning" message={t(response.warning)} />}
        {error && <InfoBar severity="error" message={error} />}
      </Stack>
      <div className="fill">
        <TextEditor
          title={t('Output')}
          value={response.output}
          readOnly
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
