import { useTranslation } from 'react-i18next';
import { InfoBar, Label, Stack, TextInput, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { translateMessage, type Message } from './message';

interface VersionView {
  normalized: string;
  major: string;
  minor: string;
  patch: string;
  prerelease: string[];
  build: string[];
  nextMajor: string;
  nextMinor: string;
  nextPatch: string;
}

interface AnalyzeResponse {
  version: VersionView | null;
  versionError: Message | null;
  comparison: { order: number; decidedBy: string; buildIgnored: boolean } | null;
  otherError: Message | null;
  range: { satisfies: boolean; comparators: string } | null;
  rangeError: Message | null;
}

export default function SemVerTool({ toolId }: ToolPageProps) {
  const { t } = useTranslation('SemVerTool');
  const [version, setVersion] = useToolSetting(toolId, 'version', '1.2.3-beta.1+build.5');
  const [other, setOther] = useToolSetting(toolId, 'other', '1.2.3');
  const [range, setRange] = useToolSetting(toolId, 'range', '^1.2');
  const result = useToolOperation<{ version: string; other: string; range: string }, AnalyzeResponse>(toolId, 'analyze', { version, other, range });
  const data = result.data;
  const view = data?.version;
  const message = (error: Message | null | undefined) => (error ? translateMessage(t, error) : undefined);
  const errors = [result.error, message(data?.versionError), message(data?.otherError), message(data?.rangeError)].filter(Boolean);
  const comparison = data?.comparison;
  const comparisonText = comparison
    ? `${view?.normalized ?? version} ${['<', '=', '>'][comparison.order + 1]} ${other.trim()} (${t(`DecidedBy${comparison.decidedBy}`)}${comparison.buildIgnored ? `, ${t('BuildIgnored')}` : ''})`
    : '';

  return (
    <Stack gap={16}>
      <TextInput title={t('Version')} placeholder="1.2.3-beta.1+build.5" value={version} onChange={setVersion} monospace />
      {errors.map((error) => (
        <InfoBar key={error} severity="warning" title={error} />
      ))}
      <Stack gap={8}>
        <Label>{t('Parts')}</Label>
        <TextInput title={t('Major')} value={view?.major ?? ''} readOnly copyable monospace />
        <TextInput title={t('Minor')} value={view?.minor ?? ''} readOnly copyable monospace />
        <TextInput title={t('Patch')} value={view?.patch ?? ''} readOnly copyable monospace />
        <TextInput title={t('Prerelease')} value={view?.prerelease.join('.') ?? ''} readOnly copyable monospace />
        <TextInput title={t('Build')} value={view?.build.join('.') ?? ''} readOnly copyable monospace />
      </Stack>
      <Stack gap={8}>
        <Label>{t('Bump')}</Label>
        <TextInput title={t('NextMajor')} value={view?.nextMajor ?? ''} readOnly copyable monospace />
        <TextInput title={t('NextMinor')} value={view?.nextMinor ?? ''} readOnly copyable monospace />
        <TextInput title={t('NextPatch')} value={view?.nextPatch ?? ''} readOnly copyable monospace />
      </Stack>
      <Stack gap={8}>
        <Label>{t('Compare')}</Label>
        <TextInput title={t('OtherVersion')} placeholder="1.2.3" value={other} onChange={setOther} monospace />
        <TextInput title={t('Comparison')} value={comparisonText} readOnly copyable monospace />
      </Stack>
      <Stack gap={8}>
        <Label>{t('Range')}</Label>
        <TextInput title={t('RangeInput')} placeholder="^1.2, ~1.2.3, >=1 <2" value={range} onChange={setRange} monospace />
        <TextInput title={t('Comparators')} value={data?.range?.comparators ?? ''} readOnly copyable monospace />
        {data?.range && (
          <InfoBar severity={data.range.satisfies ? 'success' : 'informational'} title={data.range.satisfies ? t('Satisfies') : t('DoesNotSatisfy')} />
        )}
      </Stack>
    </Stack>
  );
}
