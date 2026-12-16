import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { errorMessage, invokeTool } from '../../api';
import {
  Button,
  InfoBar,
  Label,
  NumberInput,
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

interface GenerateRequest {
  length: number;
  uppercase: boolean;
  lowercase: boolean;
  digits: boolean;
  specialCharacters: boolean;
  excludedCharacters: string;
  count: number;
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
  const [response, setResponse] = useState<GenerateResponse>({ output: '', warning: null });
  const [error, setError] = useState<string>();

  const generate = useCallback(() => {
    const request: GenerateRequest = { length, uppercase, lowercase, digits, specialCharacters, excludedCharacters, count };
    invokeTool<GenerateResponse>(toolId, 'generate', request)
      .then((next) => {
        setResponse(next);
        setError(undefined);
      })
      .catch((reason: unknown) => setError(errorMessage(reason)));
  }, [toolId, length, uppercase, lowercase, digits, specialCharacters, excludedCharacters, count]);

  useEffect(generate, [generate]);

  const excludedState = excludedCharacters.length === 0 ? '' : formatString(t('ExcludedCharactersDescriptionState'), excludedCharacters);
  const groupDescription = [
    lowercase && t('LowercaseDescriptionStateOn'),
    uppercase && t('UppercaseDescriptionStateOn'),
    digits && t('DigitsDescriptionStateOn'),
    specialCharacters && t('SpecialCharactersDescriptionStateOn'),
    excludedState,
  ]
    .filter(Boolean)
    .join(', ');

  return (
    <Stack gap={16} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('ConfigurationTitle')}</Label>
        <SettingGroup
          glyph={'\uF57D'}
          title={t('Length')}
          description={groupDescription}
          control={<NumberInput value={length} onChange={(value) => setLength(Math.trunc(value))} min={5} max={128} ariaLabel={t('Length')} />}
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
          <Setting title={t('ExcludeCharacters')} description={excludedState}>
            <TextInput value={excludedCharacters} onChange={setExcludedCharacters} />
          </Setting>
        </SettingGroup>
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
