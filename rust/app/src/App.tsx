import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { appVersion, type DetectedTool } from './api';
import { productName } from './product';
import { changeLanguage } from './i18n';
import { FontIcon, Glyph, ThemeContext, type IncomingData, type ResolvedTheme } from './kit';
import { SettingsProvider, useAppSetting } from './settings';
import { FirstStartDialog } from './shell/FirstStartDialog';
import { AllToolsPage, FavoritesPage, GroupPage, SearchPage, SupportPage } from './shell/HomePages';
import { sameRoute, type Route } from './shell/navigation';
import { RegistryProvider, useDisplayTexts, useRegistry } from './shell/registry';
import { SettingsPage } from './shell/SettingsPage';
import { Sidebar } from './shell/Sidebar';
import { ToolHost } from './shell/ToolHost';
import { useCompactOverlay } from './shell/useCompactOverlay';
import { useSmartDetection } from './shell/useSmartDetection';

function useResolvedThemeSetting(): ResolvedTheme {
  const [theme] = useAppSetting('Theme');
  const query = useMemo(() => window.matchMedia('(prefers-color-scheme: dark)'), []);
  const [systemDark, setSystemDark] = useState(query.matches);
  useEffect(() => {
    const listener = (event: MediaQueryListEvent) => setSystemDark(event.matches);
    query.addEventListener('change', listener);
    return () => query.removeEventListener('change', listener);
  }, [query]);
  return theme === 'Dark' || (theme === 'Default' && systemDark) ? 'dark' : 'light';
}

function Shell() {
  const { t } = useTranslation('MainWindow');
  const { tool } = useRegistry();
  const texts = useDisplayTexts();
  const resolvedTheme = useResolvedThemeSetting();
  const [language] = useAppSetting('Language');
  const [compactMode] = useAppSetting('CompactMode');
  const [isFirstStart, setIsFirstStart] = useAppSetting('IsFirstStart');
  const [smartDetection] = useAppSetting('SmartDetection');
  const [smartDetectionPaste] = useAppSetting('SmartDetectionPaste');
  const [recent1, setRecent1] = useAppSetting('RecentTool1');
  const [recent2, setRecent2] = useAppSetting('RecentTool2');
  const [, setRecent3] = useAppSetting('RecentTool3');
  const [history, setHistory] = useState<Route[]>([{ kind: 'all' }]);
  const [incoming, setIncoming] = useState<Record<string, IncomingData>>({});
  const [navigationCollapsed, setNavigationCollapsed] = useState(false);
  const [compactOverlay, toggleCompactOverlay] = useCompactOverlay();
  const [version, setVersion] = useState('');
  const nonce = useRef(0);
  const pendingDetection = useRef<DetectedTool[]>([]);
  const route = history[history.length - 1];

  useEffect(() => {
    void appVersion().then(setVersion);
  }, []);

  useEffect(() => {
    void changeLanguage(language);
  }, [language]);

  useEffect(() => {
    document.documentElement.dataset.theme = resolvedTheme;
    document.documentElement.classList.toggle('compact', compactMode);
  }, [resolvedTheme, compactMode]);

  useEffect(() => {
    const current = route.kind === 'tool' ? tool(route.id) : undefined;
    void getCurrentWindow().setTitle(current ? `${productName} - ${texts.longTitle(current)}` : productName);
  }, [route, tool, texts]);

  const deliver = useCallback((detectedTool: DetectedTool) => {
    setIncoming((previous) => ({
      ...previous,
      [detectedTool.toolId]: { dataType: detectedTool.dataType, data: detectedTool.data, nonce: ++nonce.current },
    }));
  }, []);

  const navigate = useCallback(
    (next: Route) => {
      setHistory((previous) => {
        const last = previous[previous.length - 1];
        if (sameRoute(last, next)) return previous;
        if (next.kind === 'search' && last.kind === 'search') return [...previous.slice(0, -1), next];
        return [...previous, next];
      });
      if (next.kind === 'tool') {
        if (next.id !== recent1) {
          setRecent3(recent2);
          setRecent2(recent1);
          setRecent1(next.id);
        }
        const detectedTool = pendingDetection.current.find((candidate) => candidate.toolId === next.id);
        if (detectedTool && smartDetectionPaste) {
          pendingDetection.current = [];
          deliver(detectedTool);
        }
      }
    },
    [recent1, recent2, setRecent1, setRecent2, setRecent3, smartDetectionPaste, deliver],
  );

  const routeRef = useRef(route);
  routeRef.current = route;
  const detected = useSmartDetection(smartDetection, (result) => {
    pendingDetection.current = result;
    const current = routeRef.current;
    if (smartDetectionPaste && result.length === 1 && (current.kind === 'all' || current.kind === 'group')) {
      navigate({ kind: 'tool', id: result[0].toolId });
    }
  });

  const openTool = (id: string) => navigate({ kind: 'tool', id });
  const currentTool = route.kind === 'tool' ? tool(route.id) : undefined;

  return (
    <ThemeContext.Provider value={resolvedTheme}>
      <div className={`shell ${compactOverlay ? 'compact-overlay' : ''} ${navigationCollapsed ? 'navigation-collapsed' : ''}`}>
        {!compactOverlay && (
          <div className="shell-toolbar">
            <button type="button" className="icon-button" title={t('Back')} disabled={history.length < 2} onClick={() => setHistory(history.slice(0, -1))}>
              <span className="back-arrow">←</span>
            </button>
            <button type="button" className="icon-button" title={t('ToggleNavigation')} onClick={() => setNavigationCollapsed(!navigationCollapsed)}>
              <span className="hamburger">☰</span>
            </button>
          </div>
        )}
        {!compactOverlay && !navigationCollapsed && <Sidebar route={route} navigate={navigate} detected={detected} />}
        <main className="content">
          {route.kind === 'all' && <AllToolsPage onOpen={openTool} onOpenSettings={() => navigate({ kind: 'settings' })} detected={detected} version={version} />}
          {route.kind === 'favorites' && <FavoritesPage onOpen={openTool} />}
          {route.kind === 'group' && <GroupPage groupId={route.id} onOpen={openTool} detected={detected} />}
          {route.kind === 'search' && <SearchPage query={route.query} onOpen={openTool} />}
          {route.kind === 'settings' && <SettingsPage version={version} />}
          {route.kind === 'support' && <SupportPage />}
          {currentTool && (
            <ToolHost
              key={currentTool.id}
              tool={currentTool}
              incoming={incoming[currentTool.id]}
              compactOverlay={compactOverlay}
              onToggleCompactOverlay={() => void toggleCompactOverlay()}
            />
          )}
          {route.kind === 'tool' && !currentTool && <FontIcon glyph={Glyph.Error} />}
        </main>
        {isFirstStart && <FirstStartDialog onClose={() => setIsFirstStart(false)} />}
      </div>
    </ThemeContext.Provider>
  );
}

export function App() {
  return (
    <SettingsProvider>
      <RegistryProvider>
        <Shell />
      </RegistryProvider>
    </SettingsProvider>
  );
}
