import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { errorMessage, invokeTool } from '../../api';
import {
  Button,
  InfoBar,
  Label,
  NumberInput,
  ProgressRing,
  Select,
  Setting,
  SettingGroup,
  Stack,
  TextInput,
  useToolSetting,
  type ToolPageProps,
} from '../../kit';

type Algorithm = 'bcrypt' | 'argon2id' | 'argon2i' | 'argon2d' | 'scrypt' | 'pbkdf2Sha256' | 'pbkdf2Sha512';

interface HashRequest {
  password: string;
  algorithm: Algorithm;
  cost: number;
  memoryKib: number;
  iterations: number;
  parallelism: number;
  logN: number;
  blockSize: number;
  scryptParallelism: number;
  pbkdf2Iterations: number;
}

interface HashResponse {
  hash: string;
  warning: string | null;
}

interface VerifyResponse {
  matches: boolean;
  algorithm: string;
  warning: string | null;
}

const algorithms: { value: Algorithm; label: string }[] = [
  { value: 'argon2id', label: 'Argon2id' },
  { value: 'argon2i', label: 'Argon2i' },
  { value: 'argon2d', label: 'Argon2d' },
  { value: 'bcrypt', label: 'bcrypt' },
  { value: 'scrypt', label: 'scrypt' },
  { value: 'pbkdf2Sha256', label: 'PBKDF2-HMAC-SHA256' },
  { value: 'pbkdf2Sha512', label: 'PBKDF2-HMAC-SHA512' },
];

const errorKeys = ['InvalidParameters', 'ParametersTooExpensive', 'UnrecognizedHash', 'InvalidHash'];

export default function PasswordHasher({ toolId }: ToolPageProps) {
  const { t } = useTranslation('PasswordHasher');
  const [algorithm, setAlgorithm] = useToolSetting<Algorithm>(toolId, 'algorithm', 'argon2id');
  const [cost, setCost] = useToolSetting(toolId, 'bcryptCost', 12);
  const [memoryKib, setMemoryKib] = useToolSetting(toolId, 'argon2MemoryKib', 19456);
  const [iterations, setIterations] = useToolSetting(toolId, 'argon2Iterations', 2);
  const [parallelism, setParallelism] = useToolSetting(toolId, 'argon2Parallelism', 1);
  const [logN, setLogN] = useToolSetting(toolId, 'scryptLogN', 17);
  const [blockSize, setBlockSize] = useToolSetting(toolId, 'scryptBlockSize', 8);
  const [scryptParallelism, setScryptParallelism] = useToolSetting(toolId, 'scryptParallelism', 1);
  const [pbkdf2Sha256Iterations, setPbkdf2Sha256Iterations] = useToolSetting(toolId, 'pbkdf2Sha256Iterations', 600000);
  const [pbkdf2Sha512Iterations, setPbkdf2Sha512Iterations] = useToolSetting(toolId, 'pbkdf2Sha512Iterations', 210000);

  const [password, setPassword] = useState('');
  const [hashed, setHashed] = useState<HashResponse>();
  const [hashing, setHashing] = useState(false);
  const [hashError, setHashError] = useState<string>();

  const [verifyPassword, setVerifyPassword] = useState('');
  const [hashToVerify, setHashToVerify] = useState('');
  const [verified, setVerified] = useState<VerifyResponse>();
  const [verifying, setVerifying] = useState(false);
  const [verifyError, setVerifyError] = useState<string>();

  const describe = (reason: unknown) => {
    const message = errorMessage(reason);
    return errorKeys.includes(message) ? t(message) : message;
  };

  const integer = (setter: (value: number) => void) => (value: number) => setter(Math.trunc(value));

  function hash() {
    const pbkdf2Iterations = algorithm === 'pbkdf2Sha512' ? pbkdf2Sha512Iterations : pbkdf2Sha256Iterations;
    const request: HashRequest = {
      password,
      algorithm,
      cost,
      memoryKib,
      iterations,
      parallelism,
      logN,
      blockSize,
      scryptParallelism,
      pbkdf2Iterations,
    };
    setHashing(true);
    setHashed(undefined);
    invokeTool<HashResponse>(toolId, 'hash', request)
      .then((response) => {
        setHashed(response);
        setHashError(undefined);
      })
      .catch((reason: unknown) => setHashError(describe(reason)))
      .finally(() => setHashing(false));
  }

  function verify() {
    setVerifying(true);
    setVerified(undefined);
    invokeTool<VerifyResponse>(toolId, 'verify', { password: verifyPassword, hash: hashToVerify })
      .then((response) => {
        setVerified(response);
        setVerifyError(undefined);
      })
      .catch((reason: unknown) => setVerifyError(describe(reason)))
      .finally(() => setVerifying(false));
  }

  const isArgon2 = algorithm.startsWith('argon2');

  return (
    <Stack gap={16}>
      <Stack gap={4}>
        <Label>{t('ConfigurationTitle')}</Label>
        <SettingGroup
          glyph={''}
          title={t('AlgorithmTitle')}
          description={t('AlgorithmDescription')}
          control={<Select<Algorithm> value={algorithm} onChange={setAlgorithm} options={algorithms} ariaLabel={t('AlgorithmTitle')} />}
        >
          {algorithm === 'bcrypt' && (
            <Setting title={t('Cost')} description={t('CostDescription')}>
              <NumberInput value={cost} onChange={integer(setCost)} min={4} max={16} ariaLabel={t('Cost')} />
            </Setting>
          )}
          {isArgon2 && (
            <>
              <Setting title={t('Memory')} description={t('MemoryDescription')}>
                <NumberInput value={memoryKib} onChange={integer(setMemoryKib)} min={8} max={1048576} ariaLabel={t('Memory')} />
              </Setting>
              <Setting title={t('Iterations')} description={t('IterationsDescription')}>
                <NumberInput value={iterations} onChange={integer(setIterations)} min={1} max={16} ariaLabel={t('Iterations')} />
              </Setting>
              <Setting title={t('Parallelism')} description={t('ParallelismDescription')}>
                <NumberInput value={parallelism} onChange={integer(setParallelism)} min={1} max={16} ariaLabel={t('Parallelism')} />
              </Setting>
            </>
          )}
          {algorithm === 'scrypt' && (
            <>
              <Setting title={t('LogN')} description={t('LogNDescription')}>
                <NumberInput value={logN} onChange={integer(setLogN)} min={1} max={20} ariaLabel={t('LogN')} />
              </Setting>
              <Setting title={t('BlockSize')} description={t('BlockSizeDescription')}>
                <NumberInput value={blockSize} onChange={integer(setBlockSize)} min={1} max={32} ariaLabel={t('BlockSize')} />
              </Setting>
              <Setting title={t('Parallelism')} description={t('ScryptParallelismDescription')}>
                <NumberInput value={scryptParallelism} onChange={integer(setScryptParallelism)} min={1} max={16} ariaLabel={t('Parallelism')} />
              </Setting>
            </>
          )}
          {algorithm === 'pbkdf2Sha256' && (
            <Setting title={t('Iterations')} description={t('Pbkdf2IterationsDescription')}>
              <NumberInput value={pbkdf2Sha256Iterations} onChange={integer(setPbkdf2Sha256Iterations)} min={1000} max={10000000} ariaLabel={t('Iterations')} />
            </Setting>
          )}
          {algorithm === 'pbkdf2Sha512' && (
            <Setting title={t('Iterations')} description={t('Pbkdf2IterationsDescription')}>
              <NumberInput value={pbkdf2Sha512Iterations} onChange={integer(setPbkdf2Sha512Iterations)} min={1000} max={10000000} ariaLabel={t('Iterations')} />
            </Setting>
          )}
        </SettingGroup>
      </Stack>

      <Stack gap={8}>
        <Label variant="subtitle">{t('HashTitle')}</Label>
        <TextInput title={t('Password')} value={password} onChange={setPassword} password />
        <Stack horizontal gap={8} align="center">
          <Button accent glyph={''} onClick={hash} disabled={hashing}>
            {t('HashButton')}
          </Button>
          {hashing && <ProgressRing />}
        </Stack>
        <TextInput title={t('HashOutput')} value={hashed?.hash ?? ''} readOnly copyable monospace />
        {hashed?.warning && <InfoBar severity="warning" message={t(hashed.warning)} />}
        {hashError && <InfoBar severity="error" message={hashError} />}
      </Stack>

      <Stack gap={8}>
        <Label variant="subtitle">{t('VerifyTitle')}</Label>
        <TextInput title={t('Password')} value={verifyPassword} onChange={setVerifyPassword} password />
        <TextInput title={t('HashToVerify')} value={hashToVerify} onChange={setHashToVerify} placeholder={t('HashToVerifyPlaceholder')} monospace />
        <Stack horizontal gap={8} align="center">
          <Button glyph={''} onClick={verify} disabled={verifying || hashToVerify.trim() === ''}>
            {t('VerifyButton')}
          </Button>
          {verifying && <ProgressRing />}
        </Stack>
        {verified && (
          <InfoBar
            severity={verified.matches ? 'success' : 'error'}
            title={t(verified.matches ? 'PasswordMatches' : 'PasswordDoesNotMatch')}
            message={verified.algorithm}
          />
        )}
        {verified?.warning && <InfoBar severity="warning" message={t(verified.warning)} />}
        {verifyError && <InfoBar severity="error" message={verifyError} />}
      </Stack>
    </Stack>
  );
}
