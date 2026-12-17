import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
  FileSelector,
  IconButton,
  InfoBar,
  Label,
  ProgressBar,
  Select,
  Setting,
  SettingGroup,
  Stack,
  Switch,
  TextEditor,
  TextInput,
  fileName,
  useToolOperation,
  useToolSetting,
  type ToolPageProps,
} from '../../kit';

type HashAlgorithm =
  | 'md5'
  | 'sha1'
  | 'sha256'
  | 'sha384'
  | 'sha512'
  | 'sha3-224'
  | 'sha3-256'
  | 'sha3-384'
  | 'sha3-512'
  | 'blake2b'
  | 'blake3'
  | 'crc32'
  | 'crc32c'
  | 'crc64';

type OutputEncoding = 'hex' | 'base64';

type HashInput = { text: string } | { path: string };

interface HashRequest {
  input: HashInput;
  algorithm: HashAlgorithm;
  uppercase: boolean;
  hmacSecretKey: string;
  checksum: string;
  encoding: OutputEncoding;
}

interface Verification {
  matches: boolean;
  message: 'HashesMatch' | 'HashesMismatch';
}

interface HashResponse {
  hash: string;
  error: string | null;
}

interface VerifyRequest {
  hash: string;
  checksum: string;
  encoding: OutputEncoding;
}

interface VerifyResponse {
  verification: Verification | null;
}

const algorithms: { value: HashAlgorithm; label: string }[] = [
  { value: 'md5', label: 'MD5' },
  { value: 'sha1', label: 'SHA1' },
  { value: 'sha256', label: 'SHA256' },
  { value: 'sha384', label: 'SHA384' },
  { value: 'sha512', label: 'SHA512' },
  { value: 'sha3-224', label: 'SHA3-224' },
  { value: 'sha3-256', label: 'SHA3-256' },
  { value: 'sha3-384', label: 'SHA3-384' },
  { value: 'sha3-512', label: 'SHA3-512' },
  { value: 'blake2b', label: 'BLAKE2b-512' },
  { value: 'blake3', label: 'BLAKE3' },
  { value: 'crc32', label: 'CRC-32' },
  { value: 'crc32c', label: 'CRC-32C (Castagnoli)' },
  { value: 'crc64', label: 'CRC-64/XZ' },
];

const withoutHmac: HashAlgorithm[] = ['blake3', 'crc32', 'crc32c', 'crc64'];

const hmacNotSupported = 'HmacNotSupported';

const progressDelayMs = 250;

export default function HashAndChecksumGenerator({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('HashAndChecksumGenerator');
  const [algorithm, setAlgorithm] = useToolSetting<HashAlgorithm>(toolId, 'hashAlgorithm', 'md5');
  const [uppercase, setUppercase] = useToolSetting(toolId, 'uppercase', false);
  const [encoding, setEncoding] = useToolSetting<OutputEncoding>(toolId, 'outputEncoding', 'hex');
  const [hmacSecretKey, setHmacSecretKey] = useState('');
  const [text, setText] = useState('');
  const [file, setFile] = useState<string>();
  const [hasInput, setHasInput] = useState(false);
  const [checksum, setChecksum] = useState('');
  const [cancelled, setCancelled] = useState(false);
  const [showProgress, setShowProgress] = useState(false);

  const hmacAvailable = !withoutHmac.includes(algorithm);
  const input: HashInput = file !== undefined ? { path: file } : { text };
  const result = useToolOperation<HashRequest, HashResponse>(
    toolId,
    'hash',
    hasInput && !cancelled
      ? { input, algorithm, uppercase: true, hmacSecretKey: hmacAvailable ? hmacSecretKey : '', checksum: '', encoding }
      : null,
  );
  const hash =
    cancelled || result.busy || !result.data ? '' : uppercase || encoding === 'base64' ? result.data.hash : result.data.hash.toLowerCase();
  const failure = result.data?.error ?? result.error ?? '';
  const output = hash || (cancelled || result.busy ? '' : failure === hmacNotSupported ? t(hmacNotSupported) : failure);
  const verification = useToolOperation<VerifyRequest, VerifyResponse>(toolId, 'verify', { hash, checksum, encoding }, 0).data?.verification;

  useEffect(() => {
    if (!result.busy) {
      setShowProgress(false);
      return;
    }
    const timer = window.setTimeout(() => setShowProgress(true), progressDelayMs);
    return () => window.clearTimeout(timer);
  }, [result.busy]);

  useEffect(() => {
    if (!incoming) return;
    if (incoming.dataType === 'File') selectFile(incoming.data);
    else changeText(incoming.data);
  }, [incoming]);

  function changeText(value: string) {
    setFile(undefined);
    setText(value);
    setHasInput(true);
    setCancelled(false);
  }

  function selectFile(path: string) {
    setFile(path);
    setText('');
    setHasInput(true);
    setCancelled(false);
  }

  function restart<T>(setter: (value: T) => void) {
    return (value: T) => {
      setter(value);
      setCancelled(false);
    };
  }

  return (
    <Stack gap={16}>
      <Stack gap={4}>
        <Label>{t('ConfigurationTitle')}</Label>
        <SettingGroup
          glyph={'\uF1EE'}
          title={t('HashingAlgorithmTitle')}
          description={t('HashingAlgorithmDescription')}
          control={<Select<HashAlgorithm> value={algorithm} onChange={restart(setAlgorithm)} options={algorithms} />}
        >
          <Setting title={t('OutputEncodingTitle')}>
            <Select<OutputEncoding>
              value={encoding}
              onChange={restart(setEncoding)}
              options={[
                { value: 'hex', label: t('OutputEncodingHex') },
                { value: 'base64', label: t('OutputEncodingBase64') },
              ]}
            />
          </Setting>
          {encoding === 'hex' && (
            <Setting title={t('UppercaseTitle')}>
              <Switch checked={uppercase} onChange={setUppercase} />
            </Setting>
          )}
          {hmacAvailable && (
            <Setting title={t('HmacSecret')}>
              <TextInput value={hmacSecretKey} onChange={restart(setHmacSecretKey)} />
            </Setting>
          )}
        </SettingGroup>
      </Stack>
      <div style={{ display: 'grid', gridTemplateColumns: '1fr auto 1fr', gap: 12, alignItems: 'stretch', height: 260 }}>
        <TextEditor title={t('InputTextTitle')} value={text} onChange={changeText} minHeight={200} />
        <Label style={{ alignSelf: 'center' }}>{t('Or')}</Label>
        <Stack gap={4}>
          <FileSelector onFiles={([path]) => selectFile(path)} />
          {file !== undefined && (
            <Label variant="caption" style={{ textAlign: 'center', wordBreak: 'break-all' }}>
              {fileName(file)}
            </Label>
          )}
        </Stack>
      </div>
      {showProgress && !cancelled && (
        <Stack horizontal gap={8} align="center" style={{ justifyContent: 'center' }}>
          <div style={{ width: 240 }}>
            <ProgressBar />
          </div>
          <IconButton glyph={'\uF75A'} title="" onClick={() => setCancelled(true)} />
        </Stack>
      )}
      <TextInput title={t('OutputTitle')} value={output} readOnly copyable monospace />
      <TextInput title={t('ChecksumVerificationTitle')} value={checksum} onChange={setChecksum} monospace />
      {verification && (
        <InfoBar severity={verification.matches ? 'success' : 'error'} title={t(verification.message)} />
      )}
    </Stack>
  );
}
