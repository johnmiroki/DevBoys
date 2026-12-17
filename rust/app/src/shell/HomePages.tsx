import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { openUrl } from '@tauri-apps/plugin-opener';
import type { DetectedTool } from '../api';
import { Button, FontIcon, Glyph } from '../kit';
import { useAppSetting } from '../settings';
import { productName, repositoryUrl } from '../product';
import { useDisplayTexts, useRegistry, useSortedTools, useToolSearch } from './registry';
import { ToolGrid } from './ToolGrid';

function NotFindingTool() {
  const { t } = useTranslation('ToolGroupPage');
  return (
    <div className="not-finding-tool">
      <span>{t('NotFindingTool')}</span>
      <Button onClick={() => void openUrl(`${repositoryUrl}/issues/new`)}>{t('NotFindingToolOpenFeatureRequest')}</Button>
    </div>
  );
}

function McpBanner({ onSetUp }: { onSetUp: () => void }) {
  const { t } = useTranslation('Settings');
  return (
    <div className="mcp-banner">
      <FontIcon glyph={Glyph.Bot} size={20} />
      <span className="mcp-banner-text">{t('McpBanner')}</span>
      <Button onClick={onSetUp}>{t('McpSetUp')}</Button>
    </div>
  );
}

export function AllToolsPage({
  onOpen,
  onOpenSettings,
  detected,
  version,
}: {
  onOpen: (id: string) => void;
  onOpenSettings: () => void;
  detected: DetectedTool[];
  version: string;
}) {
  const { t } = useTranslation('ToolGroupPage');
  const tools = useSortedTools();
  const recommended = useMemo(() => new Set(detected.map((d) => d.toolId)), [detected]);
  const recommendedTools = tools.filter((tool) => recommended.has(tool.id));
  return (
    <div className="page">
      <div className="hero">
        <h1>
          {t('WelcomeTo')} {productName} <small>v{version}</small>
        </h1>
      </div>
      <McpBanner onSetUp={onOpenSettings} />
      {recommendedTools.length > 0 && (
        <section>
          <h2 className="section-title">
            <FontIcon glyph={Glyph.SmartDetection} />
          </h2>
          <ToolGrid tools={recommendedTools} onOpen={onOpen} recommended={recommended} />
        </section>
      )}
      <ToolGrid tools={tools} onOpen={onOpen} recommended={recommended} />
      <NotFindingTool />
    </div>
  );
}

export function GroupPage({ groupId, onOpen, detected }: { groupId: string; onOpen: (id: string) => void; detected: DetectedTool[] }) {
  const { groups } = useRegistry();
  const texts = useDisplayTexts();
  const group = groups.find((g) => g.id === groupId);
  const filter = useMemo(() => (tool: { group: string }) => tool.group === groupId, [groupId]);
  const tools = useSortedTools(filter);
  const recommended = useMemo(() => new Set(detected.map((d) => d.toolId)), [detected]);
  if (!group) return null;
  return (
    <div className="page">
      <h1 className="page-title">{texts.groupTitle(group)}</h1>
      <ToolGrid tools={tools} onOpen={onOpen} recommended={recommended} />
    </div>
  );
}

export function FavoritesPage({ onOpen }: { onOpen: (id: string) => void }) {
  const { t } = useTranslation('MainWindow');
  const [favorites] = useAppSetting('FavoriteTools');
  const filter = useMemo(() => (tool: { id: string }) => favorites.includes(tool.id), [favorites]);
  const tools = useSortedTools(filter);
  return (
    <div className="page">
      <h1 className="page-title">{t('FavoriteToolsDisplayTitle')}</h1>
      <ToolGrid tools={tools} onOpen={onOpen} />
    </div>
  );
}

export function SearchPage({ query, onOpen }: { query: string; onOpen: (id: string) => void }) {
  const { t } = useTranslation('MainWindow');
  const results = useToolSearch(query);
  return (
    <div className="page">
      <h1 className="page-title">“{query}”</h1>
      {results.length === 0 ? <p>{t('SearchNoResultsFound')}</p> : <ToolGrid tools={results} onOpen={onOpen} />}
      <NotFindingTool />
    </div>
  );
}

export function SupportPage() {
  const { t } = useTranslation('SupportDevelopment');
  const { t: tSettings } = useTranslation('Settings');
  const links: [string, string][] = [
    [tSettings('UsefulLinksSourceCode'), repositoryUrl],
    [tSettings('UsefulLinksReportProblem'), `${repositoryUrl}/issues/new`],
    [tSettings('HelpTranslating'), 'https://crowdin.com/project/devtoys'],
    ['DevToys', 'https://devtoys.app'],
  ];
  return (
    <div className="page">
      <h1 className="page-title">{t('ShortDisplayTitle')}</h1>
      <p>{t('Description')}</p>
      <div className="link-list">
        {links.map(([label, url]) => (
          <Button key={url} onClick={() => void openUrl(url)}>
            {label}
          </Button>
        ))}
      </div>
    </div>
  );
}
