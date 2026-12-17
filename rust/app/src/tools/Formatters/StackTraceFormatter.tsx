import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Setting, Switch, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { FormatterLayout } from './FormatterLayout';

type Runtime = 'dotNet' | 'java' | 'javaScript' | 'python' | 'go';

interface FormatRequest {
  input: string;
  collapseFrameworkFrames: boolean;
}

interface FormatResponse {
  output: string;
  runtime?: Runtime | null;
}

const runtimeNames: Record<Runtime, string> = {
  dotNet: '.NET',
  java: 'Java',
  javaScript: 'JavaScript / Node.js',
  python: 'Python',
  go: 'Go',
};

export default function StackTraceFormatter({ toolId }: ToolPageProps) {
  const { t } = useTranslation('StackTraceFormatter');
  const [collapseFrameworkFrames, setCollapseFrameworkFrames] = useToolSetting(toolId, 'collapseFrameworkFrames', false);
  const [input, setInput] = useState('');
  const result = useToolOperation<FormatRequest, FormatResponse>(toolId, 'format', { input, collapseFrameworkFrames });
  const runtime = result.data?.runtime;

  return (
    <FormatterLayout
      configurationTitle={t('Configuration')}
      settings={
        <>
          <Setting glyph={''} title={t('CollapseFrameworkFrames')} description={t('CollapseFrameworkFramesDescription')}>
            <Switch checked={collapseFrameworkFrames} onChange={setCollapseFrameworkFrames} />
          </Setting>
          <Setting glyph={''} title={t('DetectedRuntime')}>
            <span>{runtime ? runtimeNames[runtime] : t('UnknownRuntime')}</span>
          </Setting>
        </>
      }
      language="plaintext"
      inputTitle={t('Input')}
      input={input}
      onInputChange={setInput}
      outputTitle={t('Output')}
      output={result.data?.output ?? ''}
    />
  );
}
