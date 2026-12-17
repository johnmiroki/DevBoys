import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { errorMessage, invokeTool } from '../../api';
import {
  Button,
  formatString,
  Glyph,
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
  useToolOperation,
  useToolSetting,
  type ToolPageProps,
} from '../../kit';

type Direction = 'encrypt' | 'decrypt';
type Mode = 'gcm' | 'cbc' | 'ctr';
type BinaryFormat = 'hex' | 'base64';
type DataFormat = 'text' | 'hex' | 'base64';
type KeySize = '128' | '192' | '256';

interface ErrorMessage {
  key: string;
  args: string[];
}

interface CryptRequest {
  direction: Direction;
  mode: Mode;
  key: string;
  keyFormat: BinaryFormat;
  iv: string;
  ivFormat: BinaryFormat;
  aad: string;
  aadFormat: DataFormat;
  input: string;
  plaintextFormat: DataFormat;
  ciphertextFormat: BinaryFormat;
}

interface CryptResponse {
  output: string;
  algorithm: string | null;
  error: ErrorMessage | null;
}

interface DeriveKeyRequest {
  password: string;
  salt: string;
  saltFormat: BinaryFormat;
  iterations: number;
  keySize: KeySize;
  keyFormat: BinaryFormat;
}

interface DeriveKeyResponse {
  key: string;
  error: ErrorMessage | null;
}

interface GenerateResponse {
  value: string;
}

const ivLength: Record<Mode, number> = { gcm: 12, cbc: 16, ctr: 16 };
const saltLength = 16;

export default function AesEncryptorDecryptor({ toolId }: ToolPageProps) {
  const { t } = useTranslation('AesEncryptorDecryptor');
  const [direction, setDirection] = useToolSetting<Direction>(toolId, 'direction', 'encrypt');
  const [mode, setMode] = useToolSetting<Mode>(toolId, 'mode', 'gcm');
  const [keySize, setKeySize] = useToolSetting<KeySize>(toolId, 'keySize', '256');
  const [keyFormat, setKeyFormat] = useToolSetting<BinaryFormat>(toolId, 'keyFormat', 'hex');
  const [ivFormat, setIvFormat] = useToolSetting<BinaryFormat>(toolId, 'ivFormat', 'hex');
  const [saltFormat, setSaltFormat] = useToolSetting<BinaryFormat>(toolId, 'saltFormat', 'hex');
  const [aadFormat, setAadFormat] = useToolSetting<DataFormat>(toolId, 'aadFormat', 'text');
  const [iterations, setIterations] = useToolSetting(toolId, 'iterations', 600000);
  const [plaintextFormat, setPlaintextFormat] = useToolSetting<DataFormat>(toolId, 'plaintextFormat', 'text');
  const [ciphertextFormat, setCiphertextFormat] = useToolSetting<BinaryFormat>(toolId, 'ciphertextFormat', 'base64');
  const [key, setKey] = useState('');
  const [iv, setIv] = useState('');
  const [aad, setAad] = useState('');
  const [password, setPassword] = useState('');
  const [salt, setSalt] = useState('');
  const [derivation, setDerivation] = useState<string>();
  const [input, setInput] = useState('');
  const [actionError, setActionError] = useState<string>();
  const result = useToolOperation<CryptRequest, CryptResponse>(toolId, 'convert', {
    direction,
    mode,
    key,
    keyFormat,
    iv,
    ivFormat,
    aad,
    aadFormat,
    input,
    plaintextFormat,
    ciphertextFormat,
  });
  const translate = (message: ErrorMessage) => formatString(t(message.key), ...message.args);
  const error = result.data?.error ? translate(result.data.error) : result.error;
  const inputTitle = t(direction === 'encrypt' ? 'PlaintextTitle' : 'CiphertextTitle');
  const outputTitle = t(direction === 'encrypt' ? 'CiphertextTitle' : 'PlaintextTitle');

  const binaryFormats = [
    { value: 'hex' as const, label: t('FormatHex') },
    { value: 'base64' as const, label: t('FormatBase64') },
  ];
  const dataFormats = [{ value: 'text' as const, label: t('FormatText') }, ...binaryFormats];

  async function generate(length: number, format: BinaryFormat, apply: (value: string) => void) {
    await invokeTool<GenerateResponse>(toolId, 'generate', { length, format })
      .then((response) => {
        setActionError(undefined);
        apply(response.value);
      })
      .catch((reason: unknown) => setActionError(errorMessage(reason)));
  }

  async function deriveKey() {
    const request: DeriveKeyRequest = { password, salt, saltFormat, iterations, keySize, keyFormat };
    await invokeTool<DeriveKeyResponse>(toolId, 'deriveKey', request)
      .then((response) => {
        if (response.error) {
          setActionError(translate(response.error));
          return;
        }
        setActionError(undefined);
        setKey(response.key);
        setDerivation(formatString(t('DerivedKey'), keySize, iterations));
      })
      .catch((reason: unknown) => setActionError(errorMessage(reason)));
  }

  function changeKey(value: string) {
    setKey(value);
    setDerivation(undefined);
  }

  function switchDirection(encrypt: boolean) {
    setDirection(encrypt ? 'encrypt' : 'decrypt');
    setInput(result.data && !result.data.error ? result.data.output : '');
  }

  const valueRow = (
    title: string,
    value: string,
    onChange: (value: string) => void,
    format: BinaryFormat,
    onFormat: (value: BinaryFormat) => void,
    onGenerate: () => void,
  ) => (
    <Stack horizontal gap={8} align="flex-end">
      <div style={{ flex: 1 }}>
        <TextInput title={title} value={value} onChange={onChange} monospace copyable />
      </div>
      <Select<BinaryFormat> value={format} onChange={onFormat} options={binaryFormats} ariaLabel={formatString(t('FormatOf'), title)} />
      <Button glyph={''} onClick={onGenerate}>
        {t('Generate')}
      </Button>
    </Stack>
  );

  return (
    <Stack gap={12}>
      <Stack gap={4}>
        <Label>{t('ConfigurationTitle')}</Label>
        <Setting glyph={Glyph.Conversion} title={t('DirectionTitle')}>
          <Switch checked={direction === 'encrypt'} onChange={switchDirection} onText={t('Encrypt')} offText={t('Decrypt')} />
        </Setting>
        <Setting glyph={''} title={t('ModeTitle')} description={t('ModeDescription')}>
          <Select<Mode>
            value={mode}
            onChange={setMode}
            options={[
              { value: 'gcm', label: t('ModeGcm') },
              { value: 'cbc', label: t('ModeCbc') },
              { value: 'ctr', label: t('ModeCtr') },
            ]}
            ariaLabel={t('ModeTitle')}
          />
        </Setting>
        <Setting glyph={''} title={t('KeySizeTitle')} description={t('KeySizeDescription')}>
          <Select<KeySize>
            value={keySize}
            onChange={setKeySize}
            options={[
              { value: '128', label: 'AES-128' },
              { value: '192', label: 'AES-192' },
              { value: '256', label: 'AES-256' },
            ]}
            ariaLabel={t('KeySizeTitle')}
          />
        </Setting>
        <SettingGroup glyph={''} title={t('DeriveTitle')} description={t('DeriveDescription')}>
          <Stack gap={8}>
            <TextInput title={t('Password')} value={password} onChange={setPassword} password />
            {valueRow(t('Salt'), salt, setSalt, saltFormat, setSaltFormat, () => void generate(saltLength, saltFormat, setSalt))}
            <Setting title={t('Iterations')} description={t('IterationsDescription')}>
              <NumberInput value={iterations} onChange={(value) => setIterations(Math.trunc(value))} min={1} max={10000000} ariaLabel={t('Iterations')} />
            </Setting>
            <div>
              <Button accent onClick={() => void deriveKey()}>
                {t('DeriveButton')}
              </Button>
            </div>
          </Stack>
        </SettingGroup>
        <Setting glyph={''} title={t('PlaintextFormatTitle')}>
          <Select<DataFormat> value={plaintextFormat} onChange={setPlaintextFormat} options={dataFormats} ariaLabel={t('PlaintextFormatTitle')} />
        </Setting>
        <Setting glyph={''} title={t('CiphertextFormatTitle')} description={mode === 'gcm' ? t('GcmTagDescription') : undefined}>
          <Select<BinaryFormat> value={ciphertextFormat} onChange={setCiphertextFormat} options={binaryFormats} ariaLabel={t('CiphertextFormatTitle')} />
        </Setting>
      </Stack>
      {valueRow(t('Key'), key, changeKey, keyFormat, setKeyFormat, () => void generate(Number(keySize) / 8, keyFormat, changeKey))}
      {derivation && <Label variant="caption">{derivation}</Label>}
      {valueRow(formatString(t('Iv'), ivLength[mode]), iv, setIv, ivFormat, setIvFormat, () => void generate(ivLength[mode], ivFormat, setIv))}
      {mode === 'gcm' && (
        <Stack horizontal gap={8} align="flex-end">
          <div style={{ flex: 1 }}>
            <TextInput title={t('Aad')} value={aad} onChange={setAad} monospace />
          </div>
          <Select<DataFormat> value={aadFormat} onChange={setAadFormat} options={dataFormats} ariaLabel={formatString(t('FormatOf'), t('Aad'))} />
        </Stack>
      )}
      {actionError && <InfoBar severity="error" message={actionError} onClose={() => setActionError(undefined)} />}
      {error && <InfoBar severity="error" message={error} />}
      <TextEditor title={inputTitle} value={input} onChange={setInput} minHeight={160} />
      <TextEditor
        title={result.data?.algorithm ? `${outputTitle} (${result.data.algorithm})` : outputTitle}
        value={result.data?.output ?? ''}
        readOnly
        wrap="always"
        minHeight={160}
      />
    </Stack>
  );
}
