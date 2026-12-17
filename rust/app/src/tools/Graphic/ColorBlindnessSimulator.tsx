import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { readImage } from '@tauri-apps/plugin-clipboard-manager';
import { FileSelector, IconButton, ImageViewer, InfoBar, ProgressBar, Stack, fileName, useToolOperation, type ToolPageProps } from '../../kit';

type BinaryInput = { path: string } | { base64: string };

interface SimulateRequest {
  input: BinaryInput;
}

interface SimulateResponse {
  width: number;
  height: number;
  original: string;
  protanopia: string;
  tritanopia: string;
  deuteranopia: string;
}

const supportedExtensions = ['bmp', 'jpeg', 'jpg', 'pbm', 'png', 'tiff', 'tga', 'webp'];

async function clipboardImageAsPngBase64(): Promise<string | undefined> {
  const image = await readImage().catch(() => undefined);
  if (!image) return undefined;
  const [{ width, height }, rgba] = await Promise.all([image.size(), image.rgba()]);
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  canvas.getContext('2d')?.putImageData(new ImageData(new Uint8ClampedArray(rgba.buffer, rgba.byteOffset, rgba.byteLength), width, height), 0, 0);
  return canvas.toDataURL('image/png').split(',')[1];
}

function incomingInput(data: string): BinaryInput {
  const dataUrl = /^data:[^;,]*;base64,(.*)$/s.exec(data.trim());
  return dataUrl ? { base64: dataUrl[1] } : { path: data.trim() };
}

function stem(name: string): string {
  const dot = name.lastIndexOf('.');
  return dot > 0 ? name.slice(0, dot) : name;
}

export default function ColorBlindnessSimulator({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('ColorBlindnessSimulator');
  const [input, setInput] = useState<BinaryInput>();
  const [name, setName] = useState('image');
  const result = useToolOperation<SimulateRequest, SimulateResponse>(toolId, 'simulate', input ? { input } : null, 0);
  const images = result.busy ? undefined : result.data;

  useEffect(() => {
    if (!incoming) return;
    const next = incomingInput(incoming.data);
    setInput(next);
    setName('path' in next ? stem(fileName(next.path)) : 'image');
  }, [incoming]);

  function selectFile(path: string) {
    setInput({ path });
    setName(stem(fileName(path)));
  }

  async function paste() {
    const base64 = await clipboardImageAsPngBase64();
    if (!base64) return;
    setInput({ base64 });
    setName('image');
  }

  return (
    <div style={{ display: 'grid', gridTemplateRows: 'auto 1fr 1fr', gridTemplateColumns: '1fr 1fr', gap: 16, height: '100%', minHeight: 480 }}>
      <Stack gap={8} style={{ gridColumn: '1 / 3' }}>
        <FileSelector onFiles={([path]) => selectFile(path)} extensions={supportedExtensions} onPaste={() => void paste()} />
        {result.error && <InfoBar severity="error" message={result.error} />}
      </Stack>
      {result.busy && (
        <Stack horizontal gap={8} align="center" style={{ gridColumn: '1 / 3', gridRow: '2 / 4', justifyContent: 'center' }}>
          <div style={{ width: 240 }}>
            <ProgressBar />
          </div>
          <IconButton glyph={'\uF75A'} title="" onClick={() => setInput(undefined)} />
        </Stack>
      )}
      {images && (
        <>
          <ImageViewer title={t('OriginalPicture')} base64={images.original} fileName={`${name}.png`} />
          <ImageViewer title={t('ProtanopiaSimulation')} base64={images.protanopia} fileName={`${name}-protanopia.png`} />
          <ImageViewer title={t('TritanopiaSimulation')} base64={images.tritanopia} fileName={`${name}-tritanopia.png`} />
          <ImageViewer title={t('DeuteranopiaSimulation')} base64={images.deuteranopia} fileName={`${name}-deuteranopia.png`} />
        </>
      )}
    </div>
  );
}
