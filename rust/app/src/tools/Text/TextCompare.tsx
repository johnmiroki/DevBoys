import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { DiffEditor, Label, Setting, SplitView, Stack, Switch, TextEditor, useToolSetting, type ToolPageProps } from '../../kit';

export default function TextCompare({ toolId }: ToolPageProps) {
  const { t } = useTranslation('TextCompare');
  const [inline, setInline] = useToolSetting(toolId, 'inline', false);
  const [original, setOriginal] = useState('');
  const [modified, setModified] = useState('');

  return (
    <Stack gap={12} style={{ height: '100%' }}>
      <Stack gap={4}>
        <Label>{t('Configuration')}</Label>
        <Setting glyph={''} title={t('InlineDifference')}>
          <Switch checked={inline} onChange={setInline} />
        </Setting>
      </Stack>
      <div className="fill">
        <SplitView
          vertical
          initialRatio={1 / 3}
          first={
            <SplitView
              first={<TextEditor title={t('OriginalText')} value={original} onChange={setOriginal} />}
              second={<TextEditor title={t('ModifiedText')} value={modified} onChange={setModified} />}
            />
          }
          second={<DiffEditor
              title={t('Difference')}
              original={original}
              modified={modified}
              inline={inline}
              readOnly
              navigation={{ previous: t('PreviousDifference'), next: t('NextDifference') }}
            />}
        />
      </div>
    </Stack>
  );
}
