import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { IconButton } from './controls';
import { Glyph } from './Icon';

export interface DataGridProps {
  title?: string;
  columns: string[];
  rows: ReactNode[][];
  /** Plain-text rows used by the copy action; defaults to `rows` when they are strings. */
  copyRows?: string[][];
  selectedIndex?: number;
  onSelect?: (index: number) => void;
  /** Extra command bar content shown before the copy button. */
  actions?: ReactNode;
}

export function DataGrid({ title, columns, rows, copyRows, selectedIndex, onSelect, actions }: DataGridProps) {
  const { t } = useTranslation('UITextInputWrapper');
  const textRows = copyRows ?? rows.map((row) => row.map((cell) => (typeof cell === 'string' || typeof cell === 'number' ? String(cell) : '')));
  const copy = () => void writeText([columns, ...textRows].map((row) => row.join('\t')).join('\n'));
  return (
    <div className="data-grid">
      {(title || actions || rows.length > 0) && (
        <div className="text-editor-header">
          <div className="field-title">{title}</div>
          <div className="text-editor-commands">
            {actions}
            <IconButton glyph={Glyph.Copy} title={t('CopyButtonText')} onClick={copy} />
          </div>
        </div>
      )}
      <div className="data-grid-body">
        <table>
          <thead>
            <tr>
              {columns.map((column) => (
                <th key={column}>{column}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((row, index) => (
              <tr key={index} className={index === selectedIndex ? 'selected' : undefined} onClick={() => onSelect?.(index)}>
                {row.map((cell, cellIndex) => (
                  <td key={cellIndex}>{cell}</td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
