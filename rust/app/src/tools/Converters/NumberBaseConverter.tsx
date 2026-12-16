import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invokeTool } from '../../api';
import { InfoBar, Label, Select, Setting, SettingGroup, Stack, Switch, TextInput, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { translateMessage, type Message } from './message';

type BasicBase = 'hexadecimal' | 'decimal' | 'octal' | 'binary';
type Dictionary = 'rfc4648Base16' | 'rfc4648Base32' | 'rfc4648Base32ExtendedHex' | 'rfc4648Base64' | 'rfc4648Base64UrlEncode' | 'custom';

type BasicValues = Record<BasicBase, string>;

interface BasicResponse extends BasicValues {
  error: Message | null;
}

interface AdvancedRequest {
  input: string;
  inputDictionary: Dictionary;
  inputCustomDictionary: string;
  outputDictionary: Dictionary;
  outputCustomDictionary: string;
  format: boolean;
}

interface AdvancedResponse {
  output: string;
  error: Message | null;
}

const basicBases: [BasicBase, string][] = [
  ['hexadecimal', 'Hexadecimal'],
  ['decimal', 'Decimal'],
  ['octal', 'Octal'],
  ['binary', 'Binary'],
];

const dictionaries: [Dictionary, string][] = [
  ['rfc4648Base16', 'RFC4648Base16'],
  ['rfc4648Base32', 'RFC4648Base32'],
  ['rfc4648Base32ExtendedHex', 'RFC4648Base32ExtendedHex'],
  ['rfc4648Base64', 'RFC4648Base64'],
  ['rfc4648Base64UrlEncode', 'RFC4648Base64UrlEncode'],
  ['custom', 'CustomFormat'],
];

export default function NumberBaseConverter({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('NumberBaseConverter');
  const [formatted, setFormatted] = useToolSetting(toolId, 'formatted', true);
  const [advancedMode, setAdvancedMode] = useToolSetting(toolId, 'advancedMode', false);
  const [error, setError] = useState<string>();
  const [handledNonce, setHandledNonce] = useState<number>();
  const pendingIncoming = incoming?.dataType === 'NumberBase' && incoming.nonce !== handledNonce ? incoming : undefined;

  useEffect(() => {
    if (pendingIncoming) setAdvancedMode(false);
  }, [pendingIncoming, setAdvancedMode]);

  return (
    <Stack gap={16}>
      <Stack gap={4}>
        <Label>{t('Configuration')}</Label>
        <Setting glyph={''} title={t('Format')}>
          <Switch checked={formatted} onChange={setFormatted} />
        </Setting>
        <Setting glyph={''} title={t('AdvancedMode')}>
          <Switch checked={advancedMode} onChange={setAdvancedMode} />
        </Setting>
      </Stack>
      {error && <InfoBar severity="warning" title={error} />}
      <div hidden={advancedMode}>
        <BasicMode
          toolId={toolId}
          format={formatted}
          active={!advancedMode}
          onError={setError}
          incoming={pendingIncoming}
          onIncomingHandled={setHandledNonce}
        />
      </div>
      <div hidden={!advancedMode}>
        <AdvancedMode toolId={toolId} format={formatted} active={advancedMode} onError={setError} />
      </div>
    </Stack>
  );
}

/** Both modes stay mounted, like the original's lazily created modes, so each keeps its values; only the active one reports errors. */
interface ModeProps {
  toolId: string;
  format: boolean;
  active: boolean;
  onError: (message: string | undefined) => void;
}

function BasicMode({
  toolId,
  format,
  active,
  onError,
  incoming,
  onIncomingHandled,
}: ModeProps & Pick<ToolPageProps, 'incoming'> & { onIncomingHandled: (nonce: number) => void }) {
  const { t } = useTranslation('NumberBaseConverter');
  const [values, setValues] = useState<BasicValues>({ hexadecimal: '', decimal: '', octal: '', binary: '' });
  const [edited, setEdited] = useState<BasicBase>();
  const [error, setError] = useState<string>();
  const sequence = useRef(0);

  useEffect(() => {
    if (active) onError(error);
  }, [active, error, onError]);

  const convert = useCallback(
    (base: BasicBase, input: string) => {
      const current = ++sequence.current;
      invokeTool<BasicResponse>(toolId, 'convertBasic', { input, inputBase: base, format })
        .then((response) => {
          if (current !== sequence.current) return;
          setError(response.error ? translateMessage(t, response.error) : undefined);
          setValues((previous) => ({
            hexadecimal: response.hexadecimal,
            decimal: response.decimal,
            octal: response.octal,
            binary: response.binary,
            [base]: previous[base] === input ? response[base] : previous[base],
          }));
        })
        .catch(() => undefined);
    },
    [toolId, format, t],
  );

  function edit(base: BasicBase, value: string) {
    setValues((previous) => ({ ...previous, [base]: value }));
    setEdited(base);
    convert(base, value);
  }

  const latest = useRef({ values, edited });
  latest.current = { values, edited };
  useEffect(() => {
    const { values: current, edited: base } = latest.current;
    if (base) convert(base, current[base]);
  }, [convert]);

  const editRef = useRef(edit);
  editRef.current = edit;
  useEffect(() => {
    if (!incoming) return;
    onIncomingHandled(incoming.nonce);
    void invokeTool<{ base: BasicBase | null }>(toolId, 'detect', { input: incoming.data }).then(({ base }) => {
      if (base) editRef.current(base, incoming.data.trim());
    });
  }, [incoming, toolId, onIncomingHandled]);

  return (
    <Stack gap={8}>
      {basicBases.map(([base, title]) => (
        <TextInput key={base} title={t(title)} value={values[base]} onChange={(value) => edit(base, value)} copyable monospace />
      ))}
    </Stack>
  );
}

function AdvancedMode({ toolId, format, active, onError }: ModeProps) {
  const { t } = useTranslation('NumberBaseConverter');
  const [inputDictionary, setInputDictionary] = useState<Dictionary>('rfc4648Base16');
  const [outputDictionary, setOutputDictionary] = useState<Dictionary>('rfc4648Base16');
  const [inputCustomDictionary, setInputCustomDictionary] = useState('');
  const [outputCustomDictionary, setOutputCustomDictionary] = useState('');
  const [input, setInput] = useState('');
  const result = useToolOperation<AdvancedRequest, AdvancedResponse>(toolId, 'convertAdvanced', {
    input,
    inputDictionary,
    inputCustomDictionary,
    outputDictionary,
    outputCustomDictionary,
    format,
  });
  const error = result.data?.error ? translateMessage(t, result.data.error) : result.error;

  useEffect(() => {
    if (active) onError(error);
  }, [active, error, onError]);

  const options = dictionaries.map(([value, label]) => ({ value, label: t(label) }));
  const dictionaryGroup = (
    glyph: string,
    title: string,
    dictionary: Dictionary,
    setDictionary: (value: Dictionary) => void,
    custom: string,
    setCustom: (value: string) => void,
  ) => (
    <SettingGroup glyph={glyph} title={title} control={<Select<Dictionary> value={dictionary} onChange={setDictionary} options={options} ariaLabel={title} />}>
      <TextInput title={t('CustomFormat')} value={custom} onChange={setCustom} readOnly={dictionary !== 'custom'} monospace />
    </SettingGroup>
  );

  return (
    <Stack gap={16}>
      <Stack gap={8}>
        {dictionaryGroup('', t('InputDictionary'), inputDictionary, setInputDictionary, inputCustomDictionary, setInputCustomDictionary)}
        <TextInput title={t('Input')} value={input} onChange={setInput} copyable monospace />
      </Stack>
      <Stack gap={8}>
        {dictionaryGroup('', t('OutputDictionary'), outputDictionary, setOutputDictionary, outputCustomDictionary, setOutputCustomDictionary)}
        <TextInput title={t('Output')} value={result.data?.output ?? ''} readOnly copyable monospace />
      </Stack>
    </Stack>
  );
}
