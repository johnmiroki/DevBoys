import { useTranslation } from 'react-i18next';
import { InfoBar, Label, Stack, TextInput, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { translateMessage, type Message } from './message';

interface PathForms {
  windows: string | null;
  windowsQuoted: string | null;
  windowsForwardSlashes: string | null;
  posix: string | null;
  posixQuoted: string | null;
  posixEscaped: string | null;
  gitBash: string | null;
  cygwin: string | null;
  fileUri: string | null;
}

interface ConvertResponse {
  forms: PathForms | null;
  error: Message | null;
}

const groups: [string, (keyof PathForms)[]][] = [
  ['WindowsGroup', ['windows', 'windowsQuoted', 'windowsForwardSlashes']],
  ['UnixGroup', ['posix', 'posixQuoted', 'posixEscaped', 'gitBash', 'cygwin']],
  ['UriGroup', ['fileUri']],
];

const titles: Record<keyof PathForms, string> = {
  windows: 'Windows',
  windowsQuoted: 'WindowsQuoted',
  windowsForwardSlashes: 'WindowsForwardSlashes',
  posix: 'Posix',
  posixQuoted: 'PosixQuoted',
  posixEscaped: 'PosixEscaped',
  gitBash: 'GitBash',
  cygwin: 'Cygwin',
  fileUri: 'FileUri',
};

export default function PathConverter({ toolId }: ToolPageProps) {
  const { t } = useTranslation('PathConverter');
  const [input, setInput] = useToolSetting(toolId, 'input', 'C:\\Users\\me\\My Documents');
  const result = useToolOperation<{ input: string }, ConvertResponse>(toolId, 'convert', { input });
  const forms = result.data?.forms;
  const error = result.data?.error ? translateMessage(t, result.data.error) : result.error;

  return (
    <Stack gap={16}>
      <TextInput title={t('Input')} placeholder="C:\Users\me, /mnt/c/Users/me, file:///C:/Users/me" value={input} onChange={setInput} monospace />
      {error && <InfoBar severity="warning" title={error} />}
      {groups.map(([group, keys]) => (
        <Stack key={group} gap={8}>
          <Label>{t(group)}</Label>
          {keys.map((key) => (
            <TextInput key={key} title={t(titles[key])} value={forms?.[key] ?? ''} placeholder={forms ? t('NoEquivalentForm') : ''} readOnly copyable monospace />
          ))}
        </Stack>
      ))}
    </Stack>
  );
}
