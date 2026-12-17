import { useTranslation } from 'react-i18next';
import { Image as TauriImage } from '@tauri-apps/api/image';
import { writeImage } from '@tauri-apps/plugin-clipboard-manager';
import { IconButton } from './controls';
import { Glyph } from './Icon';
import { saveBinaryAs } from './files';

function base64ToBytes(base64: string): Uint8Array {
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

/**
 * Shows an image given as base64 with its MIME type, with copy and save-as actions.
 * `onSaveAs` replaces the default save of the shown bytes, like DevToys' `ManuallyHandleSaveAs`.
 */
export function ImageViewer({
  title,
  base64,
  mimeType = 'image/png',
  fileName = 'image.png',
  onSaveAs,
}: {
  title?: string;
  base64?: string;
  mimeType?: string;
  fileName?: string;
  onSaveAs?: () => void;
}) {
  const { t } = useTranslation('UIImageViewer');
  const extension = fileName.split('.').pop() ?? 'png';
  return (
    <div className="image-viewer">
      <div className="text-editor-header">
        <div className="field-title">{title}</div>
        {base64 && (
          <div className="text-editor-commands">
            {mimeType === 'image/png' && (
              <IconButton glyph={Glyph.Copy} title={t('CopyButtonTooltip')} onClick={() => void TauriImage.fromBytes(base64ToBytes(base64)).then(writeImage)} />
            )}
            <IconButton
              glyph={Glyph.SaveAs}
              title={t('SaveAsButtonTooltip')}
              onClick={onSaveAs ?? (() => void saveBinaryAs(base64, fileName, [{ name: extension, extensions: [extension] }]))}
            />
          </div>
        )}
      </div>
      <div className="image-viewer-body">{base64 && <img src={`data:${mimeType};base64,${base64}`} alt={title ?? ''} />}</div>
    </div>
  );
}
