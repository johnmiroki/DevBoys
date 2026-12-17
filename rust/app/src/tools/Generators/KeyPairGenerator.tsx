import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { errorMessage, invokeTool } from '../../api';
import {
  Button,
  InfoBar,
  Label,
  ProgressRing,
  Select,
  Setting,
  SplitView,
  Stack,
  TextEditor,
  TextInput,
  useToolSetting,
  type SelectOption,
  type ToolPageProps,
} from '../../kit';

type KeyAlgorithm = 'rsa2048' | 'rsa3072' | 'rsa4096' | 'ecdsaP256' | 'ecdsaP384' | 'ed25519' | 'x25519';

type KeyFormat = 'pem' | 'openSsh' | 'wireGuard';

interface GenerateRequest {
  algorithm: KeyAlgorithm;
  format: KeyFormat;
  comment: string;
}

interface GenerateResponse {
  privateKey: string;
  publicKey: string;
  error: 'UnsupportedFormat' | 'GenerationFailed' | null;
}

const algorithms: SelectOption<KeyAlgorithm>[] = [
  { value: 'rsa2048', label: 'RSA 2048' },
  { value: 'rsa3072', label: 'RSA 3072' },
  { value: 'rsa4096', label: 'RSA 4096' },
  { value: 'ecdsaP256', label: 'ECDSA P-256' },
  { value: 'ecdsaP384', label: 'ECDSA P-384' },
  { value: 'ed25519', label: 'Ed25519' },
  { value: 'x25519', label: 'X25519 (WireGuard)' },
];

function formatsFor(algorithm: KeyAlgorithm): KeyFormat[] {
  return algorithm === 'x25519' ? ['pem', 'wireGuard'] : ['pem', 'openSsh'];
}

export default function KeyPairGenerator({ toolId }: ToolPageProps) {
  const { t } = useTranslation('KeyPairGenerator');
  const [algorithm, setAlgorithm] = useToolSetting<KeyAlgorithm>(toolId, 'algorithm', 'ed25519');
  const [preferredFormat, setFormat] = useToolSetting<KeyFormat>(toolId, 'format', 'openSsh');
  const [comment, setComment] = useState('');
  const [keys, setKeys] = useState<GenerateResponse>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();

  const formats = formatsFor(algorithm);
  const format = formats.includes(preferredFormat) ? preferredFormat : formats[1];
  const formatLabels: Record<KeyFormat, string> = { pem: t('FormatPem'), openSsh: t('FormatOpenSsh'), wireGuard: t('FormatWireGuard') };

  useEffect(() => {
    setKeys(undefined);
    setError(undefined);
  }, [algorithm, format, comment]);

  function generate() {
    setBusy(true);
    invokeTool<GenerateResponse>(toolId, 'generate', { algorithm, format, comment } satisfies GenerateRequest)
      .then((response) => {
        setKeys(response);
        setError(response.error ? t(response.error) : undefined);
      })
      .catch((reason: unknown) => setError(errorMessage(reason)))
      .finally(() => setBusy(false));
  }

  return (
    <Stack gap={16} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('ConfigurationTitle')}</Label>
        <Setting glyph={''} title={t('AlgorithmTitle')} description={t('AlgorithmDescription')}>
          <Select<KeyAlgorithm> value={algorithm} onChange={setAlgorithm} options={algorithms} ariaLabel={t('AlgorithmTitle')} />
        </Setting>
        <Setting glyph={''} title={t('FormatTitle')} description={t('FormatDescription')}>
          <Select<KeyFormat>
            value={format}
            onChange={setFormat}
            options={formats.map((value) => ({ value, label: formatLabels[value] }))}
            ariaLabel={t('FormatTitle')}
          />
        </Setting>
        {format === 'openSsh' && (
          <Setting glyph={''} title={t('CommentTitle')} description={t('CommentDescription')}>
            <TextInput value={comment} onChange={setComment} placeholder="user@host" />
          </Setting>
        )}
      </Stack>
      <Stack horizontal gap={8} align="center">
        <Button accent glyph={''} onClick={generate} disabled={busy}>
          {t('Generate')}
        </Button>
        {busy && <ProgressRing />}
      </Stack>
      {error && <InfoBar severity="error" message={error} />}
      <div className="fill">
        <SplitView
          vertical
          first={<TextEditor title={t('PrivateKeyTitle')} value={keys?.privateKey ?? ''} readOnly />}
          second={<TextEditor title={t('PublicKeyTitle')} value={keys?.publicKey ?? ''} readOnly />}
        />
      </div>
    </Stack>
  );
}
