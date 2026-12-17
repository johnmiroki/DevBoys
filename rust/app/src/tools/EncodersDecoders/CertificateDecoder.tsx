import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { errorMessage, invokeTool } from '../../api';
import { CopyButton, FileSelector, InfoBar, SplitView, Stack, TextEditor, TextInput, useToolOperation, type ToolPageProps } from '../../kit';

interface DecodeRequest {
  input: string;
  password: string;
}

interface DecodeResponse {
  output: string;
  error: 'InvalidPasswordError' | 'UnsupportedFormatError' | null;
}

interface ReadFileRequest {
  file: { path: string };
}

interface ReadFileResponse {
  input: string;
}

const certificateFileTypes = ['pem', 'crt', 'pfx', 'cer'];

export default function CertificateDecoder({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('CertificateDecoder');
  const [password, setPassword] = useState('');
  const [input, setInput] = useState('');
  const [error, setError] = useState<string>();
  const result = useToolOperation<DecodeRequest, DecodeResponse>(toolId, 'decode', { input, password });
  const output = result.data?.error ? t(result.data.error) : (result.data?.output ?? result.error ?? '');

  useEffect(() => {
    if (incoming?.dataType === 'Certificate') setInput(incoming.data);
  }, [incoming]);

  async function readFile(path: string) {
    const request: ReadFileRequest = { file: { path } };
    await invokeTool<ReadFileResponse>(toolId, 'readFile', request)
      .then((response) => {
        setError(undefined);
        setInput(response.input);
      })
      .catch((reason: unknown) => setError(errorMessage(reason)));
  }

  return (
    <Stack style={{ height: '100%' }}>
      <SplitView
        first={
          <Stack gap={8} style={{ height: '100%' }}>
            <Stack gap={16}>
              <TextInput title={t('PasswordTitle')} value={password} onChange={setPassword} password />
              <FileSelector extensions={certificateFileTypes} onFiles={([path]) => void readFile(path)} />
            </Stack>
            {error && <InfoBar severity="error" message={error} onClose={() => setError(undefined)} />}
            <div className="fill">
              <TextEditor title={t('InputTitle')} value={input} onChange={setInput} wrap="always" extendable={false} actions={<CopyButton text={input} />} />
            </div>
          </Stack>
        }
        second={<TextEditor title={t('OutputTitle')} value={output} readOnly />}
      />
    </Stack>
  );
}
