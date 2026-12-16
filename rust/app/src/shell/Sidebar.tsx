import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { DetectedTool, ToolInfo } from '../api';
import { FontIcon, Glyph } from '../kit';
import { useAppSetting } from '../settings';
import { sameRoute, type Route } from './navigation';
import { useDisplayTexts, useRegistry, useSortedTools } from './registry';

export function Sidebar({ route, navigate, detected }: { route: Route; navigate: (route: Route) => void; detected: DetectedTool[] }) {
  const { t } = useTranslation('MainWindow');
  const { t: tSettings } = useTranslation('Settings');
  const { t: tSupport } = useTranslation('SupportDevelopment');
  const { groups, tool } = useRegistry();
  const texts = useDisplayTexts();
  const [favorites] = useAppSetting('FavoriteTools');
  const [showRecents] = useAppSetting('ShowMostRecentTools');
  const [recent1] = useAppSetting('RecentTool1');
  const [recent2] = useAppSetting('RecentTool2');
  const [recent3] = useAppSetting('RecentTool3');
  const [query, setQuery] = useState('');
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  const allTools = useSortedTools();
  const detectedIds = new Set(detected.map((d) => d.toolId));
  const recents = [recent1, recent2, recent3].map((id) => tool(id)).filter((t): t is ToolInfo => !!t);
  const favoriteTools = allTools.filter((candidate) => favorites.includes(candidate.id));

  const item = (target: Route, label: string, icon: React.ReactNode, key: string, recommended = false) => (
    <button
      key={key}
      type="button"
      className={`nav-item ${sameRoute(route, target) ? 'selected' : ''}`}
      onClick={() => navigate(target)}
      title={label}
    >
      {icon}
      <span className="nav-label">{label}</span>
      {recommended && <FontIcon glyph={Glyph.SmartDetection} className="nav-recommended" />}
    </button>
  );

  const toolItem = (info: ToolInfo, keyPrefix: string) =>
    item({ kind: 'tool', id: info.id }, texts.shortTitle(info), <FontIcon icon={info.icon} />, `${keyPrefix}-${info.id}`, detectedIds.has(info.id));

  return (
    <nav className="sidebar">
      <form
        className="search-box"
        onSubmit={(event) => {
          event.preventDefault();
          if (query.trim()) navigate({ kind: 'search', query: query.trim() });
        }}
      >
        <input
          type="search"
          value={query}
          placeholder={t('Search')}
          aria-label={t('SearchButtonAccessibleName')}
          onChange={(event) => {
            setQuery(event.target.value);
            if (event.target.value.trim()) navigate({ kind: 'search', query: event.target.value.trim() });
          }}
        />
        <FontIcon glyph={Glyph.Search} />
      </form>
      <div className="nav-scroll">
        {item({ kind: 'all' }, t('AllToolsDisplayTitle'), <FontIcon glyph={Glyph.AllTools} />, 'all')}
        {showRecents && recents.length > 0 && (
          <div className="nav-section">
            <div className="nav-section-title">{t('RecentToolsDisplayTitle')}</div>
            {recents.map((info) => toolItem(info, 'recent'))}
          </div>
        )}
        <div className="nav-separator" />
        {favoriteTools.length > 0 && (
          <div className="nav-group">
            <button type="button" className="nav-item" onClick={() => setCollapsed({ ...collapsed, favorites: !collapsed.favorites })}>
              <FontIcon glyph={Glyph.FavoriteOn} />
              <span className="nav-label">{t('FavoriteToolsDisplayTitle')}</span>
              <FontIcon glyph={Glyph.ChevronDown} className={`nav-chevron ${collapsed.favorites ? 'collapsed' : ''}`} />
            </button>
            {!collapsed.favorites && <div className="nav-children">{favoriteTools.map((info) => toolItem(info, 'favorite'))}</div>}
          </div>
        )}
        {groups.map((group) => {
          const isCollapsed = collapsed[group.id] ?? true;
          const groupTools = allTools.filter((candidate) => candidate.group === group.id);
          return (
            <div className="nav-group" key={group.id}>
              <div className={`nav-item nav-group-header ${sameRoute(route, { kind: 'group', id: group.id }) ? 'selected' : ''}`}>
                <button type="button" className="nav-group-link" onClick={() => navigate({ kind: 'group', id: group.id })}>
                  <FontIcon icon={group.icon} />
                  <span className="nav-label">{texts.groupTitle(group)}</span>
                  {groupTools.some((candidate) => detectedIds.has(candidate.id)) && isCollapsed && (
                    <FontIcon glyph={Glyph.SmartDetection} className="nav-recommended" />
                  )}
                </button>
                <button
                  type="button"
                  className="nav-group-toggle"
                  aria-expanded={!isCollapsed}
                  aria-label={texts.groupTitle(group)}
                  onClick={() => setCollapsed({ ...collapsed, [group.id]: !isCollapsed })}
                >
                  <FontIcon glyph={Glyph.ChevronDown} className={`nav-chevron ${isCollapsed ? 'collapsed' : ''}`} />
                </button>
              </div>
              {!isCollapsed && <div className="nav-children">{groupTools.map((info) => toolItem(info, group.id))}</div>}
            </div>
          );
        })}
      </div>
      <div className="nav-footer">
        {item({ kind: 'support' }, tSupport('ShortDisplayTitle'), <FontIcon glyph={Glyph.SupportDevelopment} />, 'support')}
        {item({ kind: 'settings' }, tSettings('ShortDisplayTitle'), <FontIcon glyph={Glyph.Settings} />, 'settings')}
      </div>
    </nav>
  );
}
