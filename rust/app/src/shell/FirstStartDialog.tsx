import { useTranslation } from 'react-i18next';
import { openUrl } from '@tauri-apps/plugin-opener';
import { Button } from '../kit';
import { originalAuthors, originalProjectUrl, productName } from '../product';

export function FirstStartDialog({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation('ToolGroupPage');
  const { t: tDialog } = useTranslation('FirstStartDialog');
  return (
    <div className="dialog-backdrop" role="dialog" aria-modal aria-labelledby="first-start-title">
      <div className="dialog">
        <h2 id="first-start-title">
          {t('WelcomeTo')} {productName}!
        </h2>
        <p>
          {productName} is an unofficial port of DevToys to Rust and Tauri. DevToys was created by {originalAuthors}. All
          credit for its tools, design and translations goes to them.
        </p>
        <p>{productName} works offline. It collects no data and makes no network requests.</p>
        <div className="dialog-buttons">
          <Button onClick={() => void openUrl(originalProjectUrl)}>DevToys</Button>
          <Button accent onClick={onClose}>
            {tDialog('Continue')}
          </Button>
        </div>
      </div>
    </div>
  );
}
