import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { InfoBar, Label, Setting, Stack, TextInput, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';

interface ConvertResponse {
  hex: string;
  hexa: string;
  rgb: string;
  rgba: string;
  hsl: string;
  hsla: string;
  hsv: string;
  hwb: string;
  cmyk: string;
  lab: string;
  lch: string;
  oklab: string;
  oklch: string;
  name: string | null;
  alpha: number;
  outOfGamut: boolean;
}

interface ContrastResponse {
  ratio: number;
  ratioText: string;
  aaNormalText: boolean;
  aaLargeText: boolean;
  aaaNormalText: boolean;
  aaaLargeText: boolean;
}

const outputs: [keyof ConvertResponse, string][] = [
  ['hex', 'HEX'],
  ['hexa', 'HEXA'],
  ['rgb', 'RGB'],
  ['rgba', 'RGBA'],
  ['hsl', 'HSL'],
  ['hsla', 'HSLA'],
  ['hsv', 'HSV / HSB'],
  ['hwb', 'HWB'],
  ['cmyk', 'CMYK'],
  ['lab', 'CIE Lab'],
  ['lch', 'CIE LCH'],
  ['oklab', 'OKLab'],
  ['oklch', 'OKLCH'],
];

const checkerboard: CSSProperties = {
  backgroundColor: '#fff',
  backgroundImage: 'linear-gradient(45deg, #ccc 25%, transparent 25%, transparent 75%, #ccc 75%), linear-gradient(45deg, #ccc 25%, transparent 25%, transparent 75%, #ccc 75%)',
  backgroundSize: '16px 16px',
  backgroundPosition: '0 0, 8px 8px',
};

/** `<input type="color">` has no alpha, so a picked color keeps the alpha of the current one. */
function withAlpha(picked: string, current: ConvertResponse | undefined): string {
  return current && current.alpha < 1 ? picked + current.hexa.slice(7) : picked;
}

function ColorField({
  title,
  value,
  onChange,
  converted,
  error,
}: {
  title: string;
  value: string;
  onChange: (value: string) => void;
  converted: ConvertResponse | undefined;
  error: boolean;
}) {
  return (
    <Stack horizontal gap={8} align="flex-end">
      <div style={{ flex: 1 }}>
        <TextInput title={title} value={value} onChange={onChange} error={error} monospace />
      </div>
      <input
        type="color"
        aria-label={title}
        value={converted?.hex ?? '#000000'}
        onChange={(event) => onChange(withAlpha(event.target.value, converted))}
        style={{ width: 40, height: 32, padding: 0, border: 'none', background: 'none' }}
      />
    </Stack>
  );
}

export default function ColorConverter({ toolId }: ToolPageProps) {
  const { t } = useTranslation('ColorConverter');
  const [input, setInput] = useToolSetting(toolId, 'input', '#1e90ff');
  const [background, setBackground] = useToolSetting(toolId, 'background', '#ffffff');
  const color = useToolOperation<{ input: string }, ConvertResponse>(toolId, 'convert', input.trim() ? { input } : null, 50);
  const backgroundColor = useToolOperation<{ input: string }, ConvertResponse>(toolId, 'convert', background.trim() ? { input: background } : null, 50);
  const contrast = useToolOperation<{ foreground: string; background: string }, ContrastResponse>(
    toolId,
    'contrast',
    color.data && backgroundColor.data ? { foreground: input, background } : null,
    50,
  );

  const swatch = color.data?.rgb;
  const pass = (ok: boolean | undefined) => (ok ? t('Pass') : t('Fail'));

  return (
    <Stack gap={16}>
      <Stack gap={8}>
        <ColorField title={t('Input')} value={input} onChange={setInput} converted={color.data} error={!!color.error} />
        {color.error && <InfoBar severity="error" message={t('InvalidColor')} />}
        {color.data?.outOfGamut && <InfoBar severity="warning" message={t('OutOfGamut')} />}
        <div style={{ ...checkerboard, height: 72, borderRadius: 4, border: '1px solid var(--stroke-color, #8884)' }}>
          <div style={{ height: '100%', borderRadius: 4, background: swatch }} />
        </div>
        {color.data?.name && (
          <Label variant="caption">
            {t('NamedColor')}: {color.data.name}
          </Label>
        )}
      </Stack>
      <Stack gap={4}>
        <Label>{t('Formats')}</Label>
        {outputs.map(([key, label]) => (
          <TextInput key={key} title={label} value={color.data ? String(color.data[key]) : ''} readOnly copyable monospace />
        ))}
      </Stack>
      <Stack gap={8}>
        <Label>{t('ContrastTitle')}</Label>
        <ColorField title={t('ContrastWith')} value={background} onChange={setBackground} converted={backgroundColor.data} error={!!backgroundColor.error} />
        {backgroundColor.error && <InfoBar severity="error" message={t('InvalidColor')} />}
        <div style={{ ...checkerboard, borderRadius: 4 }}>
          <div style={{ background: backgroundColor.data?.rgb, color: swatch, padding: 16, borderRadius: 4 }}>
            <div style={{ fontSize: 24 }}>{t('SampleLarge')}</div>
            <div style={{ fontSize: 14 }}>{t('SampleNormal')}</div>
          </div>
        </div>
        {contrast.data && (
          <Stack gap={4}>
            <Setting title={t('ContrastRatio')} description={t('ContrastRatioDescription')}>
              <strong>{contrast.data.ratioText}</strong>
            </Setting>
            <Setting title={t('AaNormal')}>{pass(contrast.data.aaNormalText)}</Setting>
            <Setting title={t('AaLarge')}>{pass(contrast.data.aaLargeText)}</Setting>
            <Setting title={t('AaaNormal')}>{pass(contrast.data.aaaNormalText)}</Setting>
            <Setting title={t('AaaLarge')}>{pass(contrast.data.aaaLargeText)}</Setting>
          </Stack>
        )}
      </Stack>
    </Stack>
  );
}
