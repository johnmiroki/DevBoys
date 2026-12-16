import { useTranslation } from 'react-i18next';
import type { ToolInfo } from '../api';
import { FontIcon, Glyph } from '../kit';
import { useAppSetting } from '../settings';
import { useDisplayTexts } from './registry';

export function useFavorites(): [string[], (id: string) => void] {
  const [favorites, setFavorites] = useAppSetting('FavoriteTools');
  const toggle = (id: string) => setFavorites(favorites.includes(id) ? favorites.filter((f) => f !== id) : [...favorites, id]);
  return [favorites, toggle];
}

export function ToolGrid({ tools, onOpen, recommended }: { tools: ToolInfo[]; onOpen: (id: string) => void; recommended?: Set<string> }) {
  const { t } = useTranslation('ToolPage');
  const texts = useDisplayTexts();
  const [favorites, toggleFavorite] = useFavorites();
  return (
    <div className="tool-grid">
      {tools.map((tool) => {
        const isFavorite = favorites.includes(tool.id);
        return (
          <div key={tool.id} className={`tool-card ${recommended?.has(tool.id) ? 'recommended' : ''}`} onClick={() => onOpen(tool.id)} role="button" tabIndex={0}
            onKeyDown={(event) => event.key === 'Enter' && onOpen(tool.id)}>
            <div className="tool-card-icon">
              <FontIcon icon={tool.icon} size={56} />
            </div>
            <div className="tool-card-text">
              <div className="tool-card-title">{texts.longTitle(tool)}</div>
              <div className="tool-card-description">{texts.description(tool)}</div>
            </div>
            <button
              type="button"
              className={`tool-card-favorite ${isFavorite ? 'on' : ''}`}
              title={isFavorite ? t('RemoveFromFavorites') : t('AddToFavorites')}
              onClick={(event) => {
                event.stopPropagation();
                toggleFavorite(tool.id);
              }}
            >
              <FontIcon glyph={isFavorite ? Glyph.FavoriteOn : Glyph.FavoriteOff} />
            </button>
          </div>
        );
      })}
    </div>
  );
}
