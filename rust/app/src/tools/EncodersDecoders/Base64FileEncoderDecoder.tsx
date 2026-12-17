import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { errorMessage, invokeTool } from '../../api';
import {
  Button,
  CopyButton,
  FileSelector,
  fileName,
  formatBytes,
  Glyph,
  InfoBar,
  saveBinaryAs,
  Setting,
  SplitView,
  Stack,
  Switch,
  TextEditor,
  TextInput,
  useToolOperation,
  useToolSetting,
  type ToolPageProps,
} from '../../kit';

interface EncodeFileRequest {
  file: { path: string };
  dataUri: boolean;
}

interface EncodeFileResponse {
  output: string;
  mimeType: string;
  size: number;
}

interface DecodeRequest {
  input: string;
}

type DecodeResponse =
  | { kind: 'file'; base64: string; mimeType: string; extension: string; size: number }
  | { kind: 'empty' }
  | { kind: 'invalid' };

export default function Base64FileEncoderDecoder({ toolId }: ToolPageProps) {
  const { t } = useTranslation('Base64FileEncoderDecoder');
  const { t: tGlobal } = useTranslation('GlobalStrings');
  const [dataUri, setDataUri] = useToolSetting(toolId, 'dataUri', false);
  const [input, setInput] = useState('');
  const [encoded, setEncoded] = useState<EncodeFileResponse & { path: string }>();
  const [error, setError] = useState<string>();

  async function encodeFile(path: string, asDataUri: boolean) {
    const request: EncodeFileRequest = { file: { path }, dataUri: asDataUri };
    await invokeTool<EncodeFileResponse>(toolId, 'encodeFile', request)
      .then((response) => {
        setError(undefined);
        setEncoded({ ...response, path });
        setInput(response.output);
      })
      .catch((reason: unknown) => setError(errorMessage(reason)));
  }

  function changeDataUri(value: boolean) {
    setDataUri(value);
    if (encoded && input === encoded.output) void encodeFile(encoded.path, value);
  }

  const fromSelectedFile = encoded !== undefined && input === encoded.output;
  const decoded = useToolOperation<DecodeRequest, DecodeResponse>(toolId, 'decode', fromSelectedFile ? null : { input }).data;
  const file = decoded?.kind === 'file' ? decoded : undefined;
  const mimeType = fromSelectedFile ? encoded.mimeType : file?.mimeType;
  const size = fromSelectedFile ? encoded.size : file?.size;
  const saveName = fromSelectedFile ? fileName(encoded.path) : `file.${file?.extension ?? 'bin'}`;

  return (
    <Stack style={{ height: '100%' }}>
      <SplitView
        initialRatio={4 / 6}
        first={<TextEditor title={t('Base64Input')} value={input} onChange={setInput} wrap="always" extendable={false} actions={<CopyButton text={input} />} />}
        second={
          <Stack gap={16} style={{ height: '100%' }}>
            <FileSelector onFiles={([path]) => void encodeFile(path, dataUri)} />
            <Setting glyph={Glyph.Links} title={t('DataUriTitle')} description={t('DataUriDescription')}>
              <Switch checked={dataUri} onChange={changeDataUri} />
            </Setting>
            {error && <InfoBar severity="error" message={error} onClose={() => setError(undefined)} />}
            {decoded?.kind === 'invalid' && <InfoBar severity="error" message={t('InvalidBase64')} />}
            {fromSelectedFile && <TextInput title={t('FileName')} value={fileName(encoded.path)} readOnly />}
            <TextInput title={t('MimeType')} value={mimeType ?? ''} readOnly copyable />
            <TextInput title={t('Size')} value={size === undefined ? '' : `${formatBytes(size, tGlobal)}${size >= 1024 ? ` (${size} ${tGlobal('Bytes')})` : ''}`} readOnly />
            <div>
              <Button
                accent
                glyph={Glyph.SaveAs}
                disabled={!file}
                onClick={() => {
                  if (file) saveBinaryAs(file.base64, saveName).catch((reason: unknown) => setError(errorMessage(reason)));
                }}
              >
                {t('SaveAs')}
              </Button>
            </div>
          </Stack>
        }
      />
    </Stack>
  );
}
