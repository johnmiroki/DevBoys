import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { errorMessage, invokeTool } from '../../api';
import {
  Button,
  InfoBar,
  Label,
  NumberInput,
  Select,
  Setting,
  Stack,
  Switch,
  TextEditor,
  formatString,
  useToolSetting,
  type ToolPageProps,
} from '../../kit';

type UuidVersion = 'one' | 'four' | 'seven';

interface GenerateRequest {
  version: UuidVersion;
  hyphens: boolean;
  uppercase: boolean;
  count: number;
}

interface GenerateResponse {
  output: string;
}

export default function UUIDGenerator({ toolId }: ToolPageProps) {
  const { t } = useTranslation('UUIDGenerator');
  const [hyphens, setHyphens] = useToolSetting(toolId, 'hyphens', true);
  const [uppercase, setUppercase] = useToolSetting(toolId, 'uppercase', false);
  const [version, setVersion] = useToolSetting<UuidVersion>(toolId, 'version', 'four');
  const [count, setCount] = useToolSetting(toolId, 'uuidToGenerate', 1);
  const [output, setOutput] = useState('');
  const [error, setError] = useState<string>();

  const generate = useCallback(() => {
    invokeTool<GenerateResponse>(toolId, 'generate', { version, hyphens, uppercase, count } satisfies GenerateRequest)
      .then((response) => {
        setOutput(response.output);
        setError(undefined);
      })
      .catch((reason: unknown) => setError(errorMessage(reason)));
  }, [toolId, version, hyphens, uppercase, count]);

  useEffect(generate, [generate]);

  const [copied, setCopied] = useState<string>();

  const copyNew = useCallback(() => {
    invokeTool<GenerateResponse>(toolId, 'generate', { version, hyphens, uppercase, count: 1 } satisfies GenerateRequest)
      .then(async (response) => {
        await writeText(response.output);
        setCopied(response.output);
        setError(undefined);
      })
      .catch((reason: unknown) => setError(errorMessage(reason)));
  }, [toolId, version, hyphens, uppercase]);

  return (
    <Stack gap={16} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('ConfigurationTitle')}</Label>
        <Setting glyph={'\uF4E0'} title={t('Hyphens')}>
          <Switch checked={hyphens} onChange={setHyphens} />
        </Setting>
        <Setting glyph={'\uF7B2'} title={t('Uppercase')}>
          <Switch checked={uppercase} onChange={setUppercase} />
        </Setting>
        <Setting glyph={'\uF587'} title={t('VersionTitle')} description={t('VersionDescription')}>
          <Select<UuidVersion>
            value={version}
            onChange={setVersion}
            options={[
              { value: 'one', label: t('UuidVersionOne') },
              { value: 'four', label: t('UuidVersionFour') },
              { value: 'seven', label: t('UuidVersionSeven') },
            ]}
          />
        </Setting>
        <Setting glyph={'\uF57D'} title={t('GenerateCount')} description={t('GenerateCountDescription')}>
          <NumberInput value={count} onChange={(value) => setCount(Math.trunc(value))} min={1} max={10000} ariaLabel={t('GenerateCount')} />
        </Setting>
      </Stack>
      <Stack horizontal gap={8} align="center">
        <Button accent glyph={'\uF32B'} onClick={copyNew}>
          {t('CopyNewUuid')}
        </Button>
        {copied && <Label variant="caption">{formatString(t('CopiedUuid'), copied)}</Label>}
      </Stack>
      {error && <InfoBar severity="error" message={error} />}
      <div className="fill">
        <TextEditor
          title={t('Output')}
          value={output}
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
