import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Setting, Switch, useToolOperation, useToolSetting, type ToolPageProps } from '../../kit';
import { FormatterLayout, IndentationSetting, type FormatResponse, type Indentation } from './FormatterLayout';
import { JsonTreeView } from './JsonTreeView';
import type { JsonTreeNode } from './jsonTree';

interface FormatRequest {
  input: string;
  indentation: Indentation;
  sortProperties: boolean;
}

interface TreeRequest {
  input: string;
  sortProperties: boolean;
}

interface TreeResponse {
  root: JsonTreeNode | null;
}

export default function JsonFormatter({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('JsonFormatter');
  const [indentation, setIndentation] = useToolSetting<Indentation>(toolId, 'indentationMode', 'twoSpaces');
  const [sortProperties, setSortProperties] = useToolSetting(toolId, 'sortProperties', false);
  const [input, setInput] = useState('');
  const [treeView, setTreeView] = useToolSetting(toolId, 'treeView', false);
  const result = useToolOperation<FormatRequest, FormatResponse>(toolId, 'format', { input, indentation, sortProperties });
  const tree = useToolOperation<TreeRequest, TreeResponse>(toolId, 'tree', treeView ? { input, sortProperties } : null);

  useEffect(() => {
    if (incoming?.dataType === 'Json') setInput(incoming.data);
  }, [incoming]);

  return (
    <FormatterLayout
      configurationTitle={t('Configuration')}
      settings={
        <>
          <IndentationSetting t={t} value={indentation} onChange={setIndentation} />
          <Setting glyph={''} title={t('SortProperties')}>
            <Switch checked={sortProperties} onChange={setSortProperties} />
          </Setting>
          <Setting glyph={'\uF7AE'} title={t('TreeView')} description={t('TreeViewDescription')}>
            <Switch checked={treeView} onChange={setTreeView} />
          </Setting>
        </>
      }
      language="json"
      inputTitle={t('Input')}
      input={input}
      onInputChange={setInput}
      outputTitle={t('Output')}
      output={result.data?.output ?? ''}
      outputView={treeView && result.data?.succeeded ? <JsonTreeView title={t('Output')} root={tree.data?.root} t={t} /> : undefined}
    />
  );
}
