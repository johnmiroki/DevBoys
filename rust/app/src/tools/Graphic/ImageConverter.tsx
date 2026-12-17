import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { readImage } from '@tauri-apps/plugin-clipboard-manager';
import { save } from '@tauri-apps/plugin-dialog';
import { errorMessage, invokeTool } from '../../api';
import {
  Button,
  FileSelector,
  Glyph,
  IconButton,
  InfoBar,
  Label,
  NumberInput,
  Select,
  Setting,
  Stack,
  Switch,
  fileName,
  pickFiles,
  useToolOperation,
  useToolSetting,
  type ToolPageProps,
} from '../../kit';

type BinaryInput = { path: string } | { base64: string };

type ImageFormat = 'bmp' | 'ico' | 'jpeg' | 'pbm' | 'png' | 'tga' | 'tiff' | 'webp';

interface FileInfoRequest {
  input: BinaryInput;
}

interface FileInfoResponse {
  size: number;
  displaySize: { value: number; unit: string };
}

interface ConvertOptions {
  icoAllSizes: boolean;
  svgWidth?: number;
  svgHeight?: number;
}

interface ConvertRequest extends ConvertOptions {
  input: BinaryInput;
  format: ImageFormat;
  outputPath?: string;
}

interface SaveAllRequest extends ConvertOptions {
  items: { input: BinaryInput; fileName: string }[];
  format: ImageFormat;
  outputDirectory: string;
}

interface Item {
  id: number;
  input: BinaryInput;
  fileName: string;
}

const formats: ImageFormat[] = ['bmp', 'ico', 'jpeg', 'pbm', 'png', 'tga', 'tiff', 'webp'];

const supportedExtensions = ['bmp', 'ico', 'jpeg', 'jpg', 'pbm', 'png', 'svg', 'svgz', 'tiff', 'tga', 'webp'];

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

function formatFileSize(template: string, value: number, unit: string): string {
  const number = Number.isInteger(value) ? String(value) : String(Number(value.toFixed(2)));
  return template.replace(/\{0(:[^}]*)?\}/, number).replace('{1}', unit);
}

export default function ImageConverter({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('ImageConverter');
  const [format, setFormat] = useToolSetting<ImageFormat>(toolId, 'targetImageFormat', 'png');
  const [icoAllSizes, setIcoAllSizes] = useToolSetting(toolId, 'icoAllSizes', true);
  const [svgWidth, setSvgWidth] = useToolSetting(toolId, 'svgWidth', 0);
  const [svgHeight, setSvgHeight] = useToolSetting(toolId, 'svgHeight', 0);
  const options: ConvertOptions = { icoAllSizes: format === 'ico' && icoAllSizes, svgWidth: svgWidth || undefined, svgHeight: svgHeight || undefined };
  const [items, setItems] = useState<Item[]>([]);
  const [error, setError] = useState<string>();
  const nextId = useRef(0);

  function addItems(added: Omit<Item, 'id'>[]) {
    const withIds = added.map((item) => ({ ...item, id: nextId.current++ }));
    setItems((previous) => [...withIds.reverse(), ...previous]);
  }

  function addPaths(paths: string[]) {
    addItems(paths.map((path) => ({ input: { path }, fileName: fileName(path) })));
  }

  const handledNonce = useRef<number>(undefined);

  useEffect(() => {
    if (!incoming || handledNonce.current === incoming.nonce) return;
    handledNonce.current = incoming.nonce;
    const data = incoming.data.trim();
    const dataUrl = /^data:[^;,]*;base64,(.*)$/s.exec(data);
    if (dataUrl) addItems([{ input: { base64: dataUrl[1] }, fileName: 'image.png' }]);
    else addPaths(data.split(/\r?\n/).filter(Boolean));
  }, [incoming]);

  async function paste() {
    const base64 = await clipboardImageAsPngBase64();
    if (base64) addItems([{ input: { base64 }, fileName: 'image.png' }]);
  }

  async function saveAll() {
    const [outputDirectory] = await pickFiles({ directory: true });
    if (!outputDirectory) return;
    const request: SaveAllRequest = { items: items.map(({ input, fileName }) => ({ input, fileName })), format, outputDirectory, ...options };
    await invokeTool(toolId, 'saveAll', request)
      .then(() => setError(undefined))
      .catch((reason: unknown) => setError(errorMessage(reason)));
  }

  return (
    <Stack gap={16}>
      <Stack gap={4}>
        <Label>{t('ConfigurationTitle')}</Label>
        <Setting glyph={Glyph.Conversion} title={t('ConversionTitle')} description={t('ConvertedFormatDescription')}>
          <Select<ImageFormat> value={format} onChange={setFormat} options={formats.map((value) => ({ value, label: value.toUpperCase() }))} />
        </Setting>
        {format === 'ico' && (
          <Setting glyph={'\uF486'} title={t('IcoAllSizesTitle')} description={t('IcoAllSizesDescription')}>
            <Switch checked={icoAllSizes} onChange={setIcoAllSizes} />
          </Setting>
        )}
        <Setting glyph={'\uF66D'} title={t('SvgSizeTitle')} description={t('SvgSizeDescription')}>
          <Stack horizontal gap={8} align="center">
            <NumberInput value={svgWidth} onChange={setSvgWidth} min={0} max={16384} ariaLabel={t('SvgWidth')} />
            <span>×</span>
            <NumberInput value={svgHeight} onChange={setSvgHeight} min={0} max={16384} ariaLabel={t('SvgHeight')} />
          </Stack>
        </Setting>
      </Stack>
      <FileSelector onFiles={addPaths} extensions={supportedExtensions} multiple onPaste={() => void paste()} />
      <Stack horizontal gap={12} style={{ justifyContent: 'flex-end' }}>
        <Button glyph={Glyph.SaveAs} accent disabled={items.length === 0} onClick={() => void saveAll()}>
          {t('SaveAll')}
        </Button>
        <Button glyph={'\uF34C'} disabled={items.length === 0} onClick={() => setItems([])}>
          {t('DeleteAll')}
        </Button>
      </Stack>
      {error && <InfoBar severity="error" message={error} onClose={() => setError(undefined)} />}
      <Stack gap={4}>
        {items.map((item) => (
          <ImageItem
            key={item.id}
            toolId={toolId}
            item={item}
            format={format}
            options={options}
            onError={setError}
            onDelete={() => setItems((previous) => previous.filter((other) => other.id !== item.id))}
          />
        ))}
      </Stack>
    </Stack>
  );
}

function ImageItem({
  toolId,
  item,
  format,
  options,
  onError,
  onDelete,
}: {
  toolId: string;
  item: Item;
  format: ImageFormat;
  options: ConvertOptions;
  onError: (message: string | undefined) => void;
  onDelete: () => void;
}) {
  const { t } = useTranslation('ImageConverter');
  const { t: tGlobal } = useTranslation('GlobalStrings');
  const info = useToolOperation<FileInfoRequest, FileInfoResponse>(toolId, 'fileInfo', { input: item.input }, 0);
  const description = info.data
    ? formatFileSize(t('FileSizeDisplay'), info.data.displaySize.value, tGlobal(info.data.displaySize.unit))
    : info.error;

  async function saveAs() {
    const outputPath = await save({ defaultPath: `${stem(item.fileName)}.${format}`, filters: [{ name: format.toUpperCase(), extensions: [format] }] });
    if (!outputPath) return;
    const request: ConvertRequest = { input: item.input, format, outputPath, ...options };
    await invokeTool(toolId, 'convert', request)
      .then(() => onError(undefined))
      .catch((reason: unknown) => onError(errorMessage(reason)));
  }

  return (
    <Setting glyph={'\uF488'} title={item.fileName} description={description}>
      <IconButton glyph={Glyph.SaveAs} title={t('SaveAs')} onClick={() => void saveAs()} />
      <IconButton glyph={'\uF34C'} title={t('Delete')} onClick={onDelete} />
    </Setting>
  );
}
