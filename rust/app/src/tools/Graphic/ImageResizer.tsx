import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { readImage } from '@tauri-apps/plugin-clipboard-manager';
import { save } from '@tauri-apps/plugin-dialog';
import { errorMessage, invokeTool } from '../../api';
import {
  FileSelector,
  ImageViewer,
  InfoBar,
  Label,
  NumberInput,
  Select,
  Setting,
  SettingGroup,
  Stack,
  Switch,
  fileName,
  formatString,
  useToolOperation,
  useToolSetting,
  type ToolPageProps,
} from '../../kit';

type BinaryInput = { path: string } | { base64: string };
type ImageFormat = 'bmp' | 'ico' | 'jpeg' | 'pbm' | 'png' | 'tga' | 'tiff' | 'webp';
type ResizeMode = 'none' | 'percentage' | 'dimensions';
type ResizeFilter = 'nearest' | 'bilinear' | 'bicubic' | 'gaussian' | 'lanczos3';

interface CropRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

interface ProcessRequest {
  input: BinaryInput;
  svgSize: { width?: number; height?: number };
  crop?: CropRect;
  mode: ResizeMode;
  percentage: number;
  width?: number;
  height?: number;
  keepAspectRatio: boolean;
  filter: ResizeFilter;
  format: ImageFormat;
  outputPath?: string;
}

interface ProcessResponse {
  sourceWidth: number;
  sourceHeight: number;
  width: number;
  height: number;
  preview?: string;
}

const formats: ImageFormat[] = ['bmp', 'ico', 'jpeg', 'pbm', 'png', 'tga', 'tiff', 'webp'];
const filters: ResizeFilter[] = ['nearest', 'bilinear', 'bicubic', 'gaussian', 'lanczos3'];
const modes: ResizeMode[] = ['none', 'percentage', 'dimensions'];
const supportedExtensions = ['bmp', 'ico', 'jpeg', 'jpg', 'pbm', 'png', 'svg', 'svgz', 'tiff', 'tga', 'webp'];
const errorKeys = ['CropOutsideImage', 'InvalidSize'];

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

function stem(name: string): string {
  const dot = name.lastIndexOf('.');
  return dot > 0 ? name.slice(0, dot) : name;
}

function incomingInput(data: string): BinaryInput {
  const dataUrl = /^data:[^;,]*;base64,(.*)$/s.exec(data.trim());
  return dataUrl ? { base64: dataUrl[1] } : { path: data.trim() };
}

export default function ImageResizer({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('ImageResizer');
  const [input, setInput] = useState<BinaryInput>();
  const [name, setName] = useState('image');
  const [mode, setMode] = useToolSetting<ResizeMode>(toolId, 'mode', 'percentage');
  const [percentage, setPercentage] = useToolSetting(toolId, 'percentage', 50);
  const [width, setWidth] = useToolSetting(toolId, 'width', 0);
  const [height, setHeight] = useToolSetting(toolId, 'height', 0);
  const [keepAspectRatio, setKeepAspectRatio] = useToolSetting(toolId, 'keepAspectRatio', true);
  const [filter, setFilter] = useToolSetting<ResizeFilter>(toolId, 'filter', 'lanczos3');
  const [format, setFormat] = useToolSetting<ImageFormat>(toolId, 'format', 'png');
  const [svgWidth, setSvgWidth] = useToolSetting(toolId, 'svgWidth', 0);
  const [svgHeight, setSvgHeight] = useToolSetting(toolId, 'svgHeight', 0);
  const [cropEnabled, setCropEnabled] = useState(false);
  const [crop, setCrop] = useState<CropRect>({ x: 0, y: 0, width: 0, height: 0 });
  const [cropSource, setCropSource] = useState<BinaryInput>();
  const processedCurrentInput = useRef(false);
  const [saveError, setSaveError] = useState<string>();

  const request: ProcessRequest | null = input
    ? {
        input,
        svgSize: { width: svgWidth || undefined, height: svgHeight || undefined },
        crop: cropEnabled && crop.width > 0 && crop.height > 0 ? crop : undefined,
        mode,
        percentage,
        width: width || undefined,
        height: height || undefined,
        keepAspectRatio,
        filter,
        format,
      }
    : null;
  const result = useToolOperation<ProcessRequest, ProcessResponse>(toolId, 'process', request, 150);

  function load(next: BinaryInput, nextName: string) {
    processedCurrentInput.current = false;
    setInput(next);
    setName(nextName);
    setCrop({ x: 0, y: 0, width: 0, height: 0 });
  }

  useEffect(() => {
    if (!incoming) return;
    const next = incomingInput(incoming.data);
    load(next, 'path' in next ? stem(fileName(next.path)) : 'image');
  }, [incoming]);

  useEffect(() => {
    if (result.busy) processedCurrentInput.current = true;
    if (!cropEnabled || result.busy || !result.data || !processedCurrentInput.current || cropSource === input) return;
    setCrop({ x: 0, y: 0, width: result.data.sourceWidth, height: result.data.sourceHeight });
    setCropSource(input);
  }, [cropEnabled, result.busy, result.data, cropSource, input]);

  function selectFile(path: string) {
    load({ path }, stem(fileName(path)));
  }

  async function paste() {
    const base64 = await clipboardImageAsPngBase64();
    if (base64) load({ base64 }, 'image');
  }

  async function saveAs() {
    if (!request) return;
    const outputPath = await save({ defaultPath: `${name}.${format}`, filters: [{ name: format.toUpperCase(), extensions: [format] }] });
    if (!outputPath) return;
    await invokeTool(toolId, 'process', { ...request, outputPath })
      .then(() => setSaveError(undefined))
      .catch((reason: unknown) => setSaveError(errorMessage(reason)));
  }

  const translateError = (message: string) => (errorKeys.includes(message) ? t(message) : message);
  const error = result.error ?? saveError;
  const cropField = (field: keyof CropRect) => (
    <NumberInput value={crop[field]} min={0} onChange={(value) => setCrop((previous) => ({ ...previous, [field]: Math.round(value) }))} ariaLabel={t(`Crop${field[0].toUpperCase()}${field.slice(1)}`)} />
  );

  return (
    <Stack gap={16}>
      <Stack gap={4}>
        <Label>{t('Configuration')}</Label>
        <SettingGroup glyph={''} title={t('CropTitle')} description={t('CropDescription')} control={<Switch checked={cropEnabled} onChange={setCropEnabled} />}>
          <Setting title={t('CropOrigin')}>
            <Stack horizontal gap={8} align="center">
              {cropField('x')}
              <span>,</span>
              {cropField('y')}
            </Stack>
          </Setting>
          <Setting title={t('CropSize')}>
            <Stack horizontal gap={8} align="center">
              {cropField('width')}
              <span>×</span>
              {cropField('height')}
            </Stack>
          </Setting>
        </SettingGroup>
        <Setting glyph={''} title={t('ResizeTitle')} description={t('ResizeDescription')}>
          <Select<ResizeMode> value={mode} onChange={setMode} options={modes.map((value) => ({ value, label: t(`Mode_${value}`) }))} />
        </Setting>
        {mode === 'percentage' && (
          <Setting title={t('Percentage')}>
            <NumberInput value={percentage} onChange={setPercentage} min={1} max={1000} ariaLabel={t('Percentage')} />
          </Setting>
        )}
        {mode === 'dimensions' && (
          <>
            <Setting title={t('Dimensions')} description={t('DimensionsDescription')}>
              <Stack horizontal gap={8} align="center">
                <NumberInput value={width} onChange={(value) => setWidth(Math.round(value))} min={0} max={16384} ariaLabel={t('Width')} />
                <span>×</span>
                <NumberInput value={height} onChange={(value) => setHeight(Math.round(value))} min={0} max={16384} ariaLabel={t('Height')} />
              </Stack>
            </Setting>
            <Setting title={t('KeepAspectRatio')} description={t('KeepAspectRatioDescription')}>
              <Switch checked={keepAspectRatio} onChange={setKeepAspectRatio} />
            </Setting>
          </>
        )}
        <Setting glyph={''} title={t('FilterTitle')} description={t('FilterDescription')}>
          <Select<ResizeFilter> value={filter} onChange={setFilter} options={filters.map((value) => ({ value, label: t(`Filter_${value}`) }))} />
        </Setting>
        <Setting glyph={''} title={t('FormatTitle')} description={t('FormatDescription')}>
          <Select<ImageFormat> value={format} onChange={setFormat} options={formats.map((value) => ({ value, label: value.toUpperCase() }))} />
        </Setting>
        <Setting glyph={''} title={t('SvgSizeTitle')} description={t('SvgSizeDescription')}>
          <Stack horizontal gap={8} align="center">
            <NumberInput value={svgWidth} onChange={(value) => setSvgWidth(Math.round(value))} min={0} max={16384} ariaLabel={t('Width')} />
            <span>×</span>
            <NumberInput value={svgHeight} onChange={(value) => setSvgHeight(Math.round(value))} min={0} max={16384} ariaLabel={t('Height')} />
          </Stack>
        </Setting>
      </Stack>
      <FileSelector onFiles={([path]) => selectFile(path)} extensions={supportedExtensions} onPaste={() => void paste()} />
      {error && <InfoBar severity="error" message={translateError(error)} onClose={() => setSaveError(undefined)} />}
      {result.data && (
        <Label variant="caption">
          {formatString(t('SizeSummary'), result.data.sourceWidth, result.data.sourceHeight, result.data.width, result.data.height)}
        </Label>
      )}
      <div style={{ height: 480 }}>
        <ImageViewer title={t('Result')} base64={result.data?.preview} fileName={`${name}.${format}`} onSaveAs={() => void saveAs()} />
      </div>
    </Stack>
  );
}
