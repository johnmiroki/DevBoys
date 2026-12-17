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
  useToolSetting,
  type ToolPageProps,
} from '../../kit';

interface GenerateRequest {
  length: number;
  count: number;
  uppercase: boolean;
  lowercase: boolean;
  digits: boolean;
  symbols: boolean;
  custom: string;
  excludeAmbiguous: boolean;
}

interface GenerateResponse {
  output: string;
  warning: 'NoCharactersWarning' | null;
}

export default function RandomStringGenerator({ toolId }: ToolPageProps) {
  const { t } = useTranslation('RandomStringGenerator');
  const [length, setLength] = useToolSetting(toolId, 'length', 16);
  const [count, setCount] = useToolSetting(toolId, 'count', 1);
  const [uppercase, setUppercase] = useToolSetting(toolId, 'uppercase', true);
  const [lowercase, setLowercase] = useToolSetting(toolId, 'lowercase', true);
  const [digits, setDigits] = useToolSetting(toolId, 'digits', true);
  const [symbols, setSymbols] = useToolSetting(toolId, 'symbols', false);
  const [custom, setCustom] = useToolSetting(toolId, 'custom', '');
  const [excludeAmbiguous, setExcludeAmbiguous] = useToolSetting(toolId, 'excludeAmbiguous', false);
  const [response, setResponse] = useState<GenerateResponse>({ output: '', warning: null });
  const [error, setError] = useState<string>();

  const generate = useCallback(() => {
    const request: GenerateRequest = { length, count, uppercase, lowercase, digits, symbols, custom, excludeAmbiguous };
    invokeTool<GenerateResponse>(toolId, 'generate', request)
      .then((next) => {
        setResponse(next);
        setError(undefined);
      })
      .catch((reason: unknown) => setError(errorMessage(reason)));
  }, [toolId, length, count, uppercase, lowercase, digits, symbols, custom, excludeAmbiguous]);

  useEffect(generate, [generate]);

  return (
    <Stack gap={16} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('ConfigurationTitle')}</Label>
        <Setting glyph={''} title={t('Length')} description={t('LengthDescription')}>
          <NumberInput value={length} onChange={(value) => setLength(Math.trunc(value))} min={1} max={4096} ariaLabel={t('Length')} />
        </Setting>
        <SettingGroup glyph={''} title={t('CharactersTitle')} description={t('CharactersDescription')}>
          <Setting title={t('Uppercase')} description="ABCDEFGHIJKLMNOPQRSTUVWXYZ">
            <Switch checked={uppercase} onChange={setUppercase} />
          </Setting>
          <Setting title={t('Lowercase')} description="abcdefghijklmnopqrstuvwxyz">
            <Switch checked={lowercase} onChange={setLowercase} />
          </Setting>
          <Setting title={t('Digits')} description="0123456789">
            <Switch checked={digits} onChange={setDigits} />
          </Setting>
          <Setting title={t('Symbols')} description={'!"#$%&\'()*+,-./:;<=>?@[\\]^_`{|}~'}>
            <Switch checked={symbols} onChange={setSymbols} />
          </Setting>
          <Setting title={t('Custom')} description={t('CustomDescription')}>
            <TextInput value={custom} onChange={setCustom} monospace />
          </Setting>
          <Setting title={t('ExcludeAmbiguous')} description={t('ExcludeAmbiguousDescription')}>
            <Switch checked={excludeAmbiguous} onChange={setExcludeAmbiguous} />
          </Setting>
        </SettingGroup>
        <Setting glyph={''} title={t('GenerateCount')} description={t('GenerateCountDescription')}>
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
            <Button glyph={''} onClick={generate}>
              {t('Refresh')}
            </Button>
          }
        />
      </div>
    </Stack>
  );
}
