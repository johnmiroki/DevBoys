import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { invokeTool } from '../../api';
import { DataGrid, saveTextAs, SplitView, Stack, TextEditor, useToolOperation, type ToolPageProps } from '../../kit';
import { MenuButton } from './MenuButton';
import type { Message } from './message';

type CopyFormat = 'csv' | 'tsv' | 'fsv';

interface ConvertRequest {
  input: string;
  format?: CopyFormat;
}

interface ConvertResponse {
  headings: string[];
  rows: string[][];
  text: string;
  error: Message | null;
}

const formats: [CopyFormat, string][] = [
  ['csv', 'CopyFormatCSV'],
  ['tsv', 'CopyFormatTSV'],
  ['fsv', 'CopyFormatFSV'],
];

export default function JsonTableConverter({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('JsonTableConverter');
  const [input, setInput] = useState('');
  const result = useToolOperation<ConvertRequest, ConvertResponse>(toolId, 'convert', { input });
  const table = result.data && !result.data.error ? result.data : undefined;

  useEffect(() => {
    if (incoming?.dataType === 'JsonArray') setInput(incoming.data);
  }, [incoming]);

  async function textAs(format: CopyFormat) {
    const response = await invokeTool<ConvertResponse>(toolId, 'convert', { input, format } satisfies ConvertRequest);
    return response.error ? undefined : response.text;
  }

  async function copy(format: CopyFormat) {
    const text = await textAs(format);
    if (text !== undefined) await writeText(text);
  }

  async function save(format: CopyFormat) {
    const text = await textAs(format);
    if (text !== undefined) await saveTextAs(text, undefined, [{ name: 'CSV', extensions: ['txt', 'csv'] }]);
  }

  return (
    <Stack style={{ height: '100%' }}>
      <div className="fill">
        <SplitView
      first={<TextEditor title={t('Input')} value={input} onChange={setInput} language="json" extendable={false} />}
      second={
        <DataGrid
          title={t('Output')}
          columns={table ? table.headings : [t('JsonError')]}
          rows={table ? table.rows : []}
          actions={
            <>
              <MenuButton
                glyph={''}
                text={t('CopyAs')}
                disabled={!table}
                items={formats.map(([format, label]) => ({ label: t(label), onClick: () => void copy(format) }))}
              />
              <MenuButton
                glyph={''}
                text={t('SaveAs')}
                disabled={!table}
                items={formats.map(([format, label]) => ({ label: t(label), onClick: () => void save(format) }))}
              />
            </>
          }
        />
      }
        />
      </div>
    </Stack>
  );
}
