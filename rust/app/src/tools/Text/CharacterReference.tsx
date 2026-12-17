import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { DataGrid, Label, Select, Setting, Stack, TextInput, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';

type Table = 'ascii' | 'htmlEntities';

interface SearchRequest {
  query: string;
}

interface AsciiRow {
  decimal: number;
  hex: string;
  octal: string;
  binary: string;
  character: string;
  abbreviation: string;
  caret: string;
  escape: string;
  name: string;
  html: string;
}

interface EntityRow {
  name: string;
  characters: string;
  codePoints: string;
  decimal: string;
  hex: string;
  legacy: boolean;
}

const mono = { fontFamily: "'Cascadia Mono', Consolas, Menlo, monospace" };

export default function CharacterReference({ toolId }: ToolPageProps) {
  const { t } = useTranslation('CharacterReference');
  const [table, setTable] = useToolSetting<Table>(toolId, 'table', 'ascii');
  const [query, setQuery] = useState('');
  const ascii = useToolOperation<SearchRequest, { rows: AsciiRow[] }>(toolId, 'ascii', table === 'ascii' ? { query } : null);
  const entities = useToolOperation<SearchRequest, { rows: EntityRow[] }>(toolId, 'htmlEntities', table === 'htmlEntities' ? { query } : null);

  const asciiRows = ascii.data?.rows ?? [];
  const entityRows = entities.data?.rows ?? [];

  return (
    <Stack gap={12} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('Configuration')}</Label>
        <Setting glyph={''} title={t('TableTitle')} description={t('TableDescription')}>
          <Select
            value={table}
            onChange={setTable}
            ariaLabel={t('TableTitle')}
            options={[
              { value: 'ascii', label: t('TableAscii') },
              { value: 'htmlEntities', label: t('TableHtmlEntities') },
            ]}
          />
        </Setting>
      </Stack>
      <TextInput title={t('SearchTitle')} placeholder={t(table === 'ascii' ? 'SearchAsciiPlaceholder' : 'SearchEntitiesPlaceholder')} value={query} onChange={setQuery} />
      <div className="fill">
        {table === 'ascii' ? (
          <DataGrid
            title={t('AsciiGridTitle')}
            columns={[t('Decimal'), t('Hexadecimal'), t('Octal'), t('Binary'), t('Character'), t('Abbreviation'), t('Caret'), t('Escape'), t('Name'), t('Html')]}
            rows={asciiRows.map((row) => [
              String(row.decimal),
              row.hex,
              row.octal,
              row.binary,
              <span style={mono}>{row.character}</span>,
              row.abbreviation,
              row.caret,
              <span style={mono}>{row.escape}</span>,
              row.name,
              <span style={mono}>{row.html}</span>,
            ])}
            copyRows={asciiRows.map((row) => [
              String(row.decimal),
              row.hex,
              row.octal,
              row.binary,
              row.character,
              row.abbreviation,
              row.caret,
              row.escape,
              row.name,
              row.html,
            ])}
          />
        ) : (
          <DataGrid
            title={t('EntitiesGridTitle')}
            columns={[t('Entity'), t('Character'), t('CodePoints'), t('DecimalReference'), t('HexReference'), t('Legacy')]}
            rows={entityRows.map((row) => [
              <span style={mono}>{row.name}</span>,
              <span style={mono}>{row.characters}</span>,
              row.codePoints,
              <span style={mono}>{row.decimal}</span>,
              <span style={mono}>{row.hex}</span>,
              row.legacy ? t('Yes') : '',
            ])}
            copyRows={entityRows.map((row) => [row.name, row.characters, row.codePoints, row.decimal, row.hex, row.legacy ? t('Yes') : ''])}
          />
        )}
      </div>
    </Stack>
  );
}
