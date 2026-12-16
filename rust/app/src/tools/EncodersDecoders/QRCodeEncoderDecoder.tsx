import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { errorMessage, invokeTool } from '../../api';
import { CopyButton, FileSelector, ImageViewer, InfoBar, SplitView, Stack, TextEditor, saveTextAs, useToolOperation, type ToolPageProps } from '../../kit';

type BinaryInput = { path: string } | { base64: string };

interface EncodeRequest {
  input: string;
}

interface ImageResponse {
  image: string | null;
}

interface ExportSvgResponse {
  svg: string;
}

interface FileRequest {
  file: BinaryInput;
}

interface DecodeResponse {
  text: string;
  error: 'NoQrCodeFound' | null;
}

const imageFileTypes = ['bmp', 'gif', 'ico', 'jpeg', 'jpg', 'pbm', 'png', 'tga', 'tif', 'tiff', 'webp'];

export default function QRCodeEncoderDecoder({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('QRCodeEncoderDecoder');
  const [input, setInput] = useState('');
  const [filePreview, setFilePreview] = useState<string | null>();
  const [error, setError] = useState<string>();
  const encoded = useToolOperation<EncodeRequest, ImageResponse>(toolId, 'encode', filePreview === undefined ? { input } : null);
  const image = filePreview === undefined ? encoded.data?.image : filePreview;
  const handledNonce = useRef<number>(undefined);

  useEffect(() => {
    if (!incoming || handledNonce.current === incoming.nonce) return;
    handledNonce.current = incoming.nonce;
    const dataUrl = /^data:[^;,]*;base64,(.*)$/s.exec(incoming.data.trim());
    if (incoming.dataType === 'Image') void decodeFile(dataUrl ? { base64: dataUrl[1] } : { path: incoming.data.trim() });
    else changeText(incoming.data);
  }, [incoming]);

  function changeText(text: string) {
    setFilePreview(undefined);
    setInput(text);
  }

  async function decodeFile(file: BinaryInput) {
    const request: FileRequest = { file };
    try {
      const [preview, decoded] = await Promise.all([
        invokeTool<ImageResponse>(toolId, 'preview', request),
        invokeTool<DecodeResponse>(toolId, 'decode', request),
      ]);
      setError(undefined);
      setFilePreview(preview.image);
      setInput(decoded.error ? t(decoded.error) : decoded.text);
    } catch (reason) {
      setError(errorMessage(reason));
    }
  }

  async function saveAsSvg() {
    await invokeTool<ExportSvgResponse>(toolId, 'exportSvg', { input } satisfies EncodeRequest)
      .then(({ svg }) => saveTextAs(svg, 'qrcode.svg', [{ name: 'svg', extensions: ['svg'] }]))
      .catch((reason: unknown) => setError(errorMessage(reason)));
  }

  return (
    <Stack style={{ height: '100%' }}>
      <SplitView
        initialRatio={4 / 6}
        first={<TextEditor title={t('InputText')} value={input} onChange={changeText} wrap="always" extendable={false} actions={<CopyButton text={input} />} />}
        second={
          <Stack gap={16} style={{ height: '100%' }}>
            <FileSelector extensions={imageFileTypes} onFiles={([path]) => void decodeFile({ path })} />
            {error && <InfoBar severity="error" message={error} onClose={() => setError(undefined)} />}
            <ImageViewer title={t('ImageWithQrCode')} base64={image ?? undefined} onSaveAs={() => void saveAsSvg()} />
          </Stack>
        }
      />
    </Stack>
  );
}
