import { useMemo, useState, type CSSProperties } from 'react';
import { Button, CopyButton, FontIcon, Glyph } from '../../kit';
import { childPath, containerPaths, type JsonTreeNode } from './jsonTree';

const valueColors: Record<string, string> = {
  string: 'var(--success)',
  number: 'var(--info)',
  boolean: 'var(--warning)',
  null: 'var(--text-secondary)',
  undefined: 'var(--text-secondary)',
};

const rowStyle: CSSProperties = {
  display: 'flex',
  alignItems: 'center',
  gap: 4,
  padding: '1px 4px',
  cursor: 'pointer',
  whiteSpace: 'nowrap',
  borderRadius: 4,
};

/** Read-only, collapsible view of a JSON value. Children are rendered only when their parent is expanded. */
export function JsonTreeView({ title, root, t }: { title: string; root: JsonTreeNode | null | undefined; t: (key: string) => string }) {
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set(['$']));
  const [selected, setSelected] = useState('$');
  const allPaths = useMemo(() => (root ? containerPaths(root) : []), [root]);

  function toggle(path: string) {
    setExpanded((previous) => {
      const next = new Set(previous);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  }

  function renderNode(node: JsonTreeNode, path: string, label: string | null, depth: number) {
    const isContainer = node.children !== undefined;
    const isOpen = expanded.has(path);
    const count = node.children?.length ?? 0;
    const summary = node.kind === 'array' ? `[${count}]` : `{${count}}`;
    return (
      <div key={path}>
        <div
          role="treeitem"
          aria-expanded={isContainer ? isOpen : undefined}
          aria-selected={selected === path}
          style={{ ...rowStyle, paddingLeft: 4 + depth * 16, background: selected === path ? 'var(--selection)' : undefined }}
          onClick={() => setSelected(path)}
          onDoubleClick={() => isContainer && toggle(path)}
        >
          <span
            style={{ width: 16, display: 'inline-flex', justifyContent: 'center', transform: isOpen ? undefined : 'rotate(-90deg)', visibility: isContainer ? 'visible' : 'hidden' }}
            onClick={(event) => {
              event.stopPropagation();
              toggle(path);
            }}
          >
            <FontIcon glyph={Glyph.ChevronDown} size={12} />
          </span>
          {label !== null && <span>{label}:</span>}
          {isContainer ? (
            <span style={{ color: 'var(--text-secondary)' }}>{summary}</span>
          ) : (
            <span style={{ color: valueColors[node.kind] }}>{node.value}</span>
          )}
        </div>
        {isContainer &&
          isOpen &&
          node.children!.map((child) =>
            renderNode(child.node, childPath(path, child.key), typeof child.key === 'number' ? `[${child.key}]` : child.key, depth + 1),
          )}
      </div>
    );
  }

  return (
    <div className="text-editor">
      <div className="text-editor-header">
        <div className="field-title">{title}</div>
        <div className="text-editor-commands">
          <Button onClick={() => setExpanded(new Set(allPaths))}>{t('ExpandAll')}</Button>
          <Button onClick={() => setExpanded(new Set())}>{t('CollapseAll')}</Button>
        </div>
      </div>
      <div className="text-editor-body" style={{ display: 'flex', flexDirection: 'column' }}>
        <div role="tree" style={{ flex: 1, overflow: 'auto', fontFamily: 'Consolas, Menlo, monospace', fontSize: 13, padding: 4 }}>
          {root && renderNode(root, '$', null, 0)}
        </div>
        {root && (
          <div style={{ display: 'flex', alignItems: 'center', gap: 8, borderTop: '1px solid var(--border)', padding: '4px 8px' }}>
            <span style={{ color: 'var(--text-secondary)' }}>{t('JsonPath')}</span>
            <code style={{ flex: 1, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }} title={selected}>
              {selected}
            </code>
            <CopyButton text={selected} />
          </div>
        )}
      </div>
    </div>
  );
}
