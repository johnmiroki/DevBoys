import { useTranslation } from 'react-i18next';
import { invokeTool } from '../../api';
import { Button, InfoBar, Label, Select, Setting, Stack, TextEditor, TextInput, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { translateMessage, type Message } from './message';

interface Bit {
  position: number;
  value: string;
  set: boolean;
  name: string | null;
}

interface Flags {
  value: string;
  decimal: string;
  signedDecimal: string;
  hexadecimal: string;
  binary: string;
  setPositions: number[];
  bits: Bit[];
  names: string | null;
}

interface ConvertRequest {
  value: string;
  width: number;
  names: string;
  toggle?: number;
}

interface ConvertResponse {
  flags: Flags | null;
  error: Message | null;
}

const widths = [8, 16, 32, 64].map((value) => ({ value, label: String(value) }));

export default function BitFlagCalculator({ toolId }: ToolPageProps) {
  const { t } = useTranslation('BitFlagCalculator');
  const [value, setValue] = useToolSetting(toolId, 'value', '0');
  const [width, setWidth] = useToolSetting(toolId, 'width', 32);
  const [names, setNames] = useToolSetting(toolId, 'names', '');
  const result = useToolOperation<ConvertRequest, ConvertResponse>(toolId, 'convert', { value, width, names });
  const flags = result.data?.flags;
  const error = result.data?.error ? translateMessage(t, result.data.error) : result.error;

  const toggle = (position: number) => {
    void invokeTool<ConvertResponse>(toolId, 'convert', { value, width, names, toggle: position })
      .then((response) => {
        if (response.flags) setValue(response.flags.value);
      })
      .catch(() => undefined);
  };

  const visibleBits = (flags?.bits ?? []).slice().reverse();

  return (
    <Stack gap={16}>
      <Stack gap={8}>
        <Setting title={t('Width')}>
          <Select<number> value={width} onChange={setWidth} options={widths} ariaLabel={t('Width')} />
        </Setting>
        <TextInput title={t('Value')} placeholder="21, 0x15, 0b10101" value={value} onChange={setValue} monospace />
      </Stack>
      {error && <InfoBar severity="warning" title={error} />}
      <Stack gap={8}>
        <TextInput title={t('Decimal')} value={flags?.decimal ?? ''} readOnly copyable monospace />
        <TextInput title={t('SignedDecimal')} value={flags?.signedDecimal ?? ''} readOnly copyable monospace />
        <TextInput title={t('Hexadecimal')} value={flags?.hexadecimal ?? ''} readOnly copyable monospace />
        <TextInput title={t('Binary')} value={flags?.binary ?? ''} readOnly copyable monospace />
        <TextInput title={t('SetBits')} value={flags?.setPositions.join(', ') ?? ''} readOnly copyable monospace />
        {flags?.names != null && <TextInput title={t('FlagNames')} value={flags.names} readOnly copyable monospace />}
      </Stack>
      <Stack gap={4}>
        <Label>{t('Bits')}</Label>
        <Stack horizontal wrap gap={4}>
          {visibleBits.map((bit) => (
            <Button key={bit.position} accent={bit.set} onClick={() => toggle(bit.position)} title={`${bit.value}${bit.name ? ` ${bit.name}` : ''}`}>
              {bit.name ?? String(bit.position)}
            </Button>
          ))}
        </Stack>
      </Stack>
      <TextEditor title={t('Names')} value={names} onChange={setNames} minHeight={200} />
    </Stack>
  );
}
