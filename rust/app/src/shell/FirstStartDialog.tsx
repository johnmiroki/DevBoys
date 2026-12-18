import { useTranslation } from 'react-i18next';
import { Button, formatString } from '../kit';
import { originalAuthorNames, productName } from '../product';

export function FirstStartDialog({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation('ToolGroupPage');
  const { t: tDialog } = useTranslation('FirstStartDialog');
  const { t: tSettings } = useTranslation('Settings');
  const authors = formatString(tSettings('OriginalAuthors'), ...originalAuthorNames);
  return (
    <div className="dialog-backdrop" role="dialog" aria-modal aria-labelledby="first-start-title">
      <div className="dialog">
        <h2 id="first-start-title">
          {t('WelcomeTo')} {productName}!
        </h2>
        <p>{formatString(tDialog('PortDescription'), authors)}</p>
        <p>{tDialog('OfflineDescription')}</p>
        <div className="dialog-buttons">
          <Button accent onClick={onClose}>
            {tDialog('Continue')}
          </Button>
        </div>
      </div>
    </div>
  );
}
