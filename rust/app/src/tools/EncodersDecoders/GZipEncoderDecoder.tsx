import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Glyph, InfoBar, Label, Setting, Stack, Switch, TextEditor, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';

type CompressionMode = 'compress' | 'decompress';

interface ConvertRequest {
  input: string;
  mode: CompressionMode;
}

interface ConvertResponse {
  output: string;
  error: 'InvalidGZipData' | null;
  compressionRatio: number | null;
}

function formatRatio(template: string, ratio: number | null | undefined): string {
  const value = ratio === null || ratio === undefined ? 'NaN' : String(Number(ratio.toFixed(1)));
  return template.replace(/\{0(:[^}]*)?\}/, value);
}

export default function GZipEncoderDecoder({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('GZipEncoderDecoder');
  const [mode, setMode] = useToolSetting<CompressionMode>(toolId, 'compressionMode', 'compress');
  const [input, setInput] = useState('');
  const result = useToolOperation<ConvertRequest, ConvertResponse>(toolId, 'convert', { input, mode });
  const output = result.data?.error ? t(result.data.error) : (result.data?.output ?? '');

  useEffect(() => {
    if (incoming?.dataType !== 'GZip') return;
    setMode('decompress');
    setInput(incoming.data);
  }, [incoming, setMode]);

  function switchMode(compress: boolean) {
    setMode(compress ? 'compress' : 'decompress');
    setInput(result.data?.error ? '' : output);
  }

  return (
    <Stack gap={12} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('ConfigurationTitle')}</Label>
        <Setting glyph={Glyph.Conversion} title={t('CompressionModeTitle')} description={t('CompressionModeDescription')}>
          <Switch
            checked={mode === 'compress'}
            onChange={switchMode}
            onText={t('CompressionModeCompress')}
            offText={t('CompressionModeDecompress')}
          />
        </Setting>
      </Stack>
      <div className="fill">
        <TextEditor title={t('InputTitle')} value={input} onChange={setInput} wrap={mode === 'compress' ? 'auto' : 'always'} extendable={false} />
      </div>
      <div className="fill">
        <TextEditor title={t('OutputTitle')} value={output} readOnly wrap={mode === 'compress' ? 'always' : 'auto'} />
      </div>
      <InfoBar severity="informational" title={t('CompressionRatio')} message={formatRatio(t('CompressionRatioValue'), result.data?.compressionRatio)} />
    </Stack>
  );
}
