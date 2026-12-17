import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { errorMessage, invokeTool } from '../../api';
import { CopyButton, FileSelector, ImageViewer, InfoBar, SplitView, Stack, TextEditor, useToolOperation, type ToolPageProps } from '../../kit';

type BinaryInput = { path: string } | { base64: string };

interface EncodeFileRequest {
  file: BinaryInput;
  fileName?: string;
}

interface EncodeFileResponse {
  output: string;
}

interface DecodeRequest {
  input: string;
}

interface Preview {
  extension: string;
  mimeType: string;
  base64: string;
}

type DecodeResponse = ({ kind: 'image' } & Preview) | { kind: 'cleared' } | { kind: 'unchanged' };

const supportedFileTypes = ['bmp', 'gif', 'ico', 'jpg', 'jpeg', 'png', 'svg', 'webp'];

export default function Base64ImageEncoderDecoder({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('Base64ImageEncoderDecoder');
  const [input, setInput] = useState('');
  const [preview, setPreview] = useState<Preview>();
  const [error, setError] = useState<string>();
  const decoded = useToolOperation<DecodeRequest, DecodeResponse>(toolId, 'decode', { input }).data;
  const handledNonce = useRef<number>(undefined);

  useEffect(() => {
    if (decoded?.kind === 'image') setPreview(decoded);
    else if (decoded?.kind === 'cleared') setPreview(undefined);
  }, [decoded]);

  useEffect(() => {
    if (!incoming || handledNonce.current === incoming.nonce) return;
    handledNonce.current = incoming.nonce;
    if (incoming.dataType === 'Base64Image' || incoming.data.trim().startsWith('data:')) setInput(incoming.data);
    else void encodeFile(incoming.data.trim());
  }, [incoming]);

  async function encodeFile(path: string) {
    const request: EncodeFileRequest = { file: { path } };
    await invokeTool<EncodeFileResponse>(toolId, 'encodeFile', request)
      .then((response) => {
        setError(undefined);
        setInput(response.output);
      })
      .catch((reason: unknown) => setError(errorMessage(reason)));
  }

  return (
    <Stack style={{ height: '100%' }}>
      <SplitView
        initialRatio={4 / 6}
        first={<TextEditor title={t('Base64Input')} value={input} onChange={setInput} wrap="always" extendable={false} actions={<CopyButton text={input} />} />}
        second={
          <Stack gap={16} style={{ height: '100%' }}>
            <FileSelector extensions={supportedFileTypes} onFiles={([path]) => void encodeFile(path)} />
            {error && <InfoBar severity="error" message={error} onClose={() => setError(undefined)} />}
            <ImageViewer title={t('Base64Image')} base64={preview?.base64} mimeType={preview?.mimeType} fileName={`image.${preview?.extension ?? 'png'}`} />
          </Stack>
        }
      />
    </Stack>
  );
}
