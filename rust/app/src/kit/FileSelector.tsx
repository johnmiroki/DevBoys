import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { Button } from './controls';
import { FontIcon, Glyph } from './Icon';
import { pickFiles, type FileFilter } from './files';
import { formatString } from './format';

/**
 * Drop zone and browse buttons for files. Paths come from the native file dialog or from files dropped
 * onto the zone (Tauri reports drops with window coordinates, matched against this element's bounds).
 */
export function FileSelector({
  onFiles,
  extensions,
  multiple,
  folders,
  onPaste,
}: {
  onFiles: (paths: string[]) => void;
  extensions?: string[];
  multiple?: boolean;
  folders?: boolean;
  onPaste?: () => void;
}) {
  const { t } = useTranslation('UIFileSelectorPresenter');
  const zone = useRef<HTMLDivElement>(null);
  const [hovering, setHovering] = useState(false);
  const onFilesRef = useRef(onFiles);
  onFilesRef.current = onFiles;
  const filters: FileFilter[] | undefined = extensions?.length ? [{ name: extensions.join(', '), extensions }] : undefined;

  useEffect(() => {
    const isInside = (x: number, y: number) => {
      const rect = zone.current?.getBoundingClientRect();
      const scale = window.devicePixelRatio;
      return !!rect && x / scale >= rect.left && x / scale <= rect.right && y / scale >= rect.top && y / scale <= rect.bottom;
    };
    const unlisten = getCurrentWebview().onDragDropEvent((event) => {
      const payload = event.payload;
      if (payload.type === 'over' || payload.type === 'enter') {
        setHovering(isInside(payload.position.x, payload.position.y));
      } else if (payload.type === 'drop') {
        setHovering(false);
        if (!isInside(payload.position.x, payload.position.y)) return;
        const accepted = payload.paths.filter(
          (path) => !extensions?.length || extensions.some((extension) => path.toLowerCase().endsWith(`.${extension.toLowerCase()}`)),
        );
        if (accepted.length > 0) onFilesRef.current(multiple ? accepted : accepted.slice(0, 1));
      } else {
        setHovering(false);
      }
    });
    return () => void unlisten.then((stop) => stop());
  }, [extensions, multiple]);

  return (
    <div ref={zone} className={`file-selector ${hovering ? 'hovering' : ''}`}>
      <FontIcon glyph={Glyph.OpenFile} size={32} />
      <div className="file-selector-hint">
        {extensions?.length
          ? formatString(t(multiple ? 'FileSelectorDragDropAnySpecificFiles' : 'FileSelectorDragDropAnySpecificFile'), extensions.map((e) => `.${e}`).join(', '))
          : t(multiple ? 'FileSelectorDragDropAnyFiles' : 'FileSelectorDragDropAnyFile')}
      </div>
      <div className="file-selector-or">{t('Or')}</div>
      <div className="file-selector-buttons">
        <Button accent onClick={() => void pickFiles({ multiple, filters }).then((paths) => paths.length && onFiles(paths))}>
          {t('BrowseFiles')}
        </Button>
        {folders && (
          <Button onClick={() => void pickFiles({ directory: true }).then((paths) => paths.length && onFiles(paths))}>{t('BrowserFolders')}</Button>
        )}
        {onPaste && <Button onClick={onPaste}>{t('Paste')}</Button>}
      </div>
    </div>
  );
}
