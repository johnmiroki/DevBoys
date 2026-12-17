import { Component, Suspense, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { logToHost, type ToolInfo } from '../api';
import { FontIcon, Glyph, InfoBar, ProgressRing, type IncomingData } from '../kit';
import { toolPages } from '../tools';
import { useDisplayTexts } from './registry';
import { useFavorites } from './ToolGrid';

class ToolErrorBoundary extends Component<{ children: ReactNode }, { error?: Error }> {
  state: { error?: Error } = {};

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  componentDidCatch(error: Error) {
    logToHost('error', `${error.name}: ${error.message}\n${error.stack ?? ''}`);
  }

  render() {
    return this.state.error ? <InfoBar severity="error" title={this.state.error.name} message={this.state.error.message} /> : this.props.children;
  }
}

export function ToolHost({
  tool,
  incoming,
  compactOverlay,
  onToggleCompactOverlay,
}: {
  tool: ToolInfo;
  incoming?: IncomingData;
  compactOverlay: boolean;
  onToggleCompactOverlay: () => void;
}) {
  const { t } = useTranslation('ToolPage');
  const { t: tMain } = useTranslation('MainWindow');
  const texts = useDisplayTexts();
  const [favorites, toggleFavorite] = useFavorites();
  const Page = toolPages[tool.id];
  const isFavorite = favorites.includes(tool.id);

  return (
    <div className="tool-host">
      <header className="tool-header">
        <h1>{texts.longTitle(tool)}</h1>
        <div className="tool-header-actions">
          <button type="button" className="icon-button" title={isFavorite ? t('RemoveFromFavorites') : t('AddToFavorites')} onClick={() => toggleFavorite(tool.id)}>
            <FontIcon glyph={isFavorite ? Glyph.FavoriteOn : Glyph.FavoriteOff} />
          </button>
          <button
            type="button"
            className="icon-button"
            title={compactOverlay ? tMain('PictureInPictureExpand') : tMain('PictureInPictureContract')}
            onClick={onToggleCompactOverlay}
          >
            <FontIcon glyph={compactOverlay ? Glyph.CompactOverlayExit : Glyph.CompactOverlayEnter} />
          </button>
        </div>
      </header>
      <div className="tool-body">
        <ToolErrorBoundary key={tool.id}>
          <Suspense fallback={<ProgressRing size={32} />}>{Page ? <Page toolId={tool.id} incoming={incoming} /> : null}</Suspense>
        </ToolErrorBoundary>
      </div>
    </div>
  );
}
