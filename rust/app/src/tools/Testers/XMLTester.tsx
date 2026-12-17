import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { InfoBar, SplitView, Stack, TextEditor, formatString, useToolOperation, type Severity, type ToolPageProps } from '../../kit';

interface ValidateRequest {
  xsd: string;
  xml: string;
}

interface ValidateResponse {
  severity: Severity;
  messageKey?: string;
  messageArgs?: string[];
  message?: string;
}

export default function XMLTester({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('XMLTester');
  const [xsd, setXsd] = useState('');
  const [xml, setXml] = useState('');
  const result = useToolOperation<ValidateRequest, ValidateResponse>(toolId, 'validate', { xsd, xml });
  const response = result.data;
  const message = response?.messageKey ? formatString(t(response.messageKey), ...(response.messageArgs ?? [])) : (response?.message ?? '');

  useEffect(() => {
    if (incoming?.dataType === 'Xml') setXml(incoming.data);
    else if (incoming?.dataType === 'Xsd') setXsd(incoming.data);
  }, [incoming]);

  return (
    <Stack gap={12} style={{ height: '100%' }}>
      <div className="fill">
        <SplitView
          first={<TextEditor title={t('XsdScheme')} value={xsd} onChange={setXsd} language="xml" />}
          second={<TextEditor title={t('XmlData')} value={xml} onChange={setXml} language="xml" />}
        />
      </div>
      <InfoBar
        severity={response?.severity ?? 'informational'}
        message={<span style={{ whiteSpace: 'pre-wrap' }}>{response ? message : t('ValidationImpossibleMsg')}</span>}
      />
    </Stack>
  );
}
