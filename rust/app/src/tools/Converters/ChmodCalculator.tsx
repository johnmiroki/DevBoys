import { useTranslation } from 'react-i18next';
import { Button, InfoBar, Label, Setting, Stack, TextInput, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { translateMessage, type Message } from './message';

interface Permissions {
  mode: number;
  octal: string;
  permissions: string;
  listing: string;
  symbolic: string;
}

interface ConvertResponse {
  permissions: Permissions | null;
  error: Message | null;
}

const classes: [string, number, [string, number][]][] = [
  ['Owner', 6, [['SetUid', 0o4000]]],
  ['Group', 3, [['SetGid', 0o2000]]],
  ['Others', 0, [['Sticky', 0o1000]]],
];

const permissionBits: [string, number][] = [
  ['r', 4],
  ['w', 2],
  ['x', 1],
];

export default function ChmodCalculator({ toolId }: ToolPageProps) {
  const { t } = useTranslation('ChmodCalculator');
  const [input, setInput] = useToolSetting(toolId, 'input', '755');
  const [base, setBase] = useToolSetting(toolId, 'base', '');
  const result = useToolOperation<{ input: string; base: string }, ConvertResponse>(toolId, 'convert', { input, base });
  const permissions = result.data?.permissions;
  const error = result.data?.error ? translateMessage(t, result.data.error) : result.error;
  const mode = permissions?.mode ?? 0;
  const toggle = (bit: number) => setInput((mode ^ bit).toString(8).padStart(4, '0'));

  return (
    <Stack gap={16}>
      <Stack gap={8}>
        <TextInput title={t('Input')} placeholder="755, rwxr-xr-x, u=rwx,g=rx,o=" value={input} onChange={setInput} monospace />
        <TextInput title={t('BaseMode')} placeholder="644" value={base} onChange={setBase} monospace />
      </Stack>
      {error && <InfoBar severity="warning" title={error} />}
      <Stack gap={4}>
        <Label>{t('Permissions')}</Label>
        {classes.map(([title, shift, specials]) => (
          <Setting key={title} title={t(title)}>
            <Stack horizontal gap={4}>
              {permissionBits.map(([letter, bit]) => (
                <Button key={letter} accent={(mode & (bit << shift)) !== 0} onClick={() => toggle(bit << shift)} title={letter}>
                  {letter}
                </Button>
              ))}
              {specials.map(([name, bit]) => (
                <Button key={name} accent={(mode & bit) !== 0} onClick={() => toggle(bit)}>
                  {t(name)}
                </Button>
              ))}
            </Stack>
          </Setting>
        ))}
      </Stack>
      <Stack gap={8}>
        <TextInput title={t('Octal')} value={permissions?.octal ?? ''} readOnly copyable monospace />
        <TextInput title={t('PermissionString')} value={permissions?.listing ?? ''} readOnly copyable monospace />
        <TextInput title={t('Symbolic')} value={permissions?.symbolic ?? ''} readOnly copyable monospace />
      </Stack>
    </Stack>
  );
}
