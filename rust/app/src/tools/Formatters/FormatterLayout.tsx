import type { ReactNode } from 'react';
import { Label, Select, Setting, SplitView, Stack, TextEditor } from '../../kit';

export type Indentation = 'twoSpaces' | 'fourSpaces' | 'oneTab' | 'minified';

export interface FormatResponse {
  output: string;
  succeeded?: boolean;
}

const indentationGlyph = '';

/** The indentation drop-down shared by the formatters; `t` is the tool's namespace, which holds the same keys. */
export function IndentationSetting({
  t,
  value,
  onChange,
  minified = true,
}: {
  t: (key: string) => string;
  value: Indentation;
  onChange: (value: Indentation) => void;
  minified?: boolean;
}) {
  const options: { value: Indentation; label: string }[] = [
    { value: 'twoSpaces', label: t('TwoSpaces') },
    { value: 'fourSpaces', label: t('FourSpaces') },
    { value: 'oneTab', label: t('OneTab') },
  ];
  if (minified) options.push({ value: 'minified', label: t('Minified') });
  return (
    <Setting glyph={indentationGlyph} title={t('Indentation')}>
      <Select<Indentation> value={value} onChange={onChange} options={options} ariaLabel={t('Indentation')} />
    </Setting>
  );
}

/** Configuration on top, then the input and read-only output editors side by side, as in the original formatters. */
export function FormatterLayout({
  configurationTitle,
  settings,
  language,
  inputTitle,
  input,
  onInputChange,
  outputTitle,
  output,
  outputView,
  footer,
}: {
  configurationTitle: string;
  settings: ReactNode;
  language: string;
  inputTitle: string;
  input: string;
  onInputChange: (value: string) => void;
  outputTitle: string;
  output: string;
  /** Shown in place of the output editor. */
  outputView?: ReactNode;
  /** Shown under the editors, for example validation errors. */
  footer?: ReactNode;
}) {
  return (
    <Stack gap={12} style={{ height: '100%' }}>
      <Stack gap={4} style={{ flexShrink: 0 }}>
        <Label>{configurationTitle}</Label>
        {settings}
      </Stack>
      <div className="fill">
        <SplitView
          first={<TextEditor title={inputTitle} value={input} onChange={onInputChange} language={language} extendable={false} />}
          second={outputView ?? <TextEditor title={outputTitle} value={output} language={language} readOnly />}
        />
      </div>
      {footer}
    </Stack>
  );
}
