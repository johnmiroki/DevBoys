import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { mcpServer, type McpServer } from '../api';
import { CopyButton, Glyph, InfoBar, Setting, SettingGroup } from '../kit';
import { mcpSnippets } from './mcpSnippets';

function Snippet({ title, description, text }: { title: string; description?: string; text: string }) {
  return (
    <div className="mcp-snippet">
      <Setting title={title} description={description}>
        <CopyButton text={text} />
      </Setting>
      <pre className="code-snippet">{text}</pre>
    </div>
  );
}

/** Shows how to register DevBoys as an MCP server in AI assistants. */
export function McpSetup() {
  const { t } = useTranslation('Settings');
  const [server, setServer] = useState<McpServer>();
  useEffect(() => {
    mcpServer().then(setServer, () => undefined);
  }, []);
  const snippets = server && mcpSnippets(server);
  return (
    <SettingGroup glyph={Glyph.Bot} title={t('McpServer')} description={t('McpServerDescription')}>
      {server?.warning && <InfoBar severity="warning" message={t(server.warning)} />}
      {snippets && (
        <>
          <Snippet title={t('McpClaudeCode')} text={snippets.claudeCode} />
          <Snippet title={t('McpJsonConfig')} description={t('McpJsonConfigDescription')} text={snippets.json} />
          <Snippet title={t('McpVsCode')} description={t('McpVsCodeDescription')} text={snippets.vsCode} />
        </>
      )}
    </SettingGroup>
  );
}
