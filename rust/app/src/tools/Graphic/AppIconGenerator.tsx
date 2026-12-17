import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { readImage } from '@tauri-apps/plugin-clipboard-manager';
import { save } from '@tauri-apps/plugin-dialog';
import { errorMessage, invokeTool } from '../../api';
import {
  Button,
  DataGrid,
  FileSelector,
  Glyph,
  ImageViewer,
  InfoBar,
  Label,
  NumberInput,
  Select,
  Setting,
  SplitView,
  Stack,
  Switch,
  fileName,
  formatString,
  pickFiles,
  useToolOperation,
  useToolSetting,
  type ToolPageProps,
} from '../../kit';

type BinaryInput = { path: string } | { base64: string };
type Platform = 'web' | 'android' | 'ios' | 'windows' | 'macos';
type OutputKind = 'folder' | 'zip';

interface IconOptions {
  platforms: Platform[];
  background: string;
  padding: number;
}

interface PreviewRequest {
  input: BinaryInput;
  platforms: Platform[];
  padding: number;
}

interface PreviewResponse {
  preview: string;
  files: { path: string; sizes: number[] }[];
}

interface GenerateRequest extends IconOptions {
  input: BinaryInput;
  outputPath: string;
  zip: boolean;
}

interface GenerateResponse {
  written: string[];
}

const platforms: Platform[] = ['web', 'android', 'ios', 'windows', 'macos'];
const platformGlyphs: Record<Platform, string> = { web: '\uF45B', android: '\uF5E1', ios: '\uF77A', windows: '\uEE5E', macos: '\uF4C4' };
const supportedExtensions = ['bmp', 'ico', 'jpeg', 'jpg', 'pbm', 'png', 'svg', 'svgz', 'tiff', 'tga', 'webp'];
const errorKeys = ['InvalidPadding', 'InvalidBackground'];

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

export default function AppIconGenerator({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('AppIconGenerator');
  const [input, setInput] = useState<BinaryInput>();
  const [selected, setSelected] = useToolSetting<Platform[]>(toolId, 'platforms', platforms);
  const [background, setBackground] = useToolSetting(toolId, 'background', '#ffffff');
  const [padding, setPadding] = useToolSetting(toolId, 'padding', 0);
  const [output, setOutput] = useToolSetting<OutputKind>(toolId, 'output', 'zip');
  const [message, setMessage] = useState<{ severity: 'success' | 'error'; text: string }>();
  const [busy, setBusy] = useState(false);

  const options: IconOptions = { platforms: platforms.filter((platform) => selected.includes(platform)), background, padding };
  const preview = useToolOperation<PreviewRequest, PreviewResponse>(
    toolId,
    'preview',
    input ? { input, platforms: options.platforms, padding } : null,
    150,
  );

  useEffect(() => {
    if (incoming) setInput(incomingInput(incoming.data));
  }, [incoming]);

  async function paste() {
    const base64 = await clipboardImageAsPngBase64();
    if (base64) setInput({ base64 });
  }

  function toggle(platform: Platform, on: boolean) {
    setSelected(on ? [...selected, platform] : selected.filter((other) => other !== platform));
  }

  async function generate() {
    if (!input) return;
    const outputPath =
      output === 'zip'
        ? await save({ defaultPath: 'app-icons.zip', filters: [{ name: 'ZIP', extensions: ['zip'] }] })
        : (await pickFiles({ directory: true }))[0];
    if (!outputPath) return;
    setBusy(true);
    const request: GenerateRequest = { input, ...options, outputPath, zip: output === 'zip' };
    await invokeTool<GenerateResponse>(toolId, 'generate', request)
      .then((response) => setMessage({ severity: 'success', text: formatString(t('Written'), output === 'zip' ? outputPath : response.written.length) }))
      .catch((reason: unknown) => setMessage({ severity: 'error', text: translateError(errorMessage(reason)) }))
      .finally(() => setBusy(false));
  }

  const translateError = (text: string) => (errorKeys.includes(text) ? t(text) : text);

  return (
    <Stack gap={16}>
      <Stack gap={4}>
        <Label>{t('Configuration')}</Label>
        {platforms.map((platform) => (
          <Setting key={platform} glyph={platformGlyphs[platform]} title={t(`Platform_${platform}`)} description={t(`Platform_${platform}_Description`)}>
            <Switch checked={selected.includes(platform)} onChange={(on) => toggle(platform, on)} />
          </Setting>
        ))}
        <Setting glyph={''} title={t('BackgroundTitle')} description={t('BackgroundDescription')}>
          <input type="color" value={background} aria-label={t('BackgroundTitle')} onChange={(event) => setBackground(event.target.value)} />
        </Setting>
        <Setting glyph={''} title={t('PaddingTitle')} description={t('PaddingDescription')}>
          <NumberInput value={padding} onChange={(value) => setPadding(Math.round(value))} min={0} max={40} ariaLabel={t('PaddingTitle')} />
        </Setting>
        <Setting glyph={Glyph.SaveAs} title={t('OutputTitle')} description={t('OutputDescription')}>
          <Select<OutputKind> value={output} onChange={setOutput} options={[{ value: 'zip', label: t('OutputZip') }, { value: 'folder', label: t('OutputFolder') }]} />
        </Setting>
      </Stack>
      <FileSelector onFiles={([path]) => setInput({ path })} extensions={supportedExtensions} onPaste={() => void paste()} />
      {input && 'path' in input && <Label variant="caption">{fileName(input.path)}</Label>}
      {preview.error && <InfoBar severity="error" message={translateError(preview.error)} />}
      {message && <InfoBar severity={message.severity} message={message.text} onClose={() => setMessage(undefined)} />}
      <Stack horizontal gap={12} style={{ justifyContent: 'flex-end' }}>
        <Button glyph={Glyph.SaveAs} accent disabled={!input || busy || options.platforms.length === 0 || !!preview.error} onClick={() => void generate()}>
          {t('Generate')}
        </Button>
      </Stack>
      <div style={{ height: 420 }}>
        <SplitView
          first={<ImageViewer title={t('Preview')} base64={preview.data?.preview} fileName="icon.png" />}
          second={
            <DataGrid
              title={t('Files')}
              columns={[t('FileColumn'), t('SizesColumn')]}
              rows={(preview.data?.files ?? []).map((file) => [file.path, file.sizes.map((size) => `${size}×${size}`).join(', ')])}
            />
          }
        />
      </div>
    </Stack>
  );
}
