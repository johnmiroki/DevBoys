import { useEffect, useMemo, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import {
  DataGrid,
  Glyph,
  IconButton,
  InfoBar,
  Label,
  NumberInput,
  Select,
  Setting,
  SettingGroup,
  SplitView,
  Stack,
  Switch,
  TextEditor,
  TextInput,
  useSetting,
  useToolOperation,
  useToolSetting,
  type TextHighlight,
  type ToolPageProps,
} from '../../kit';

type Mode = 'encode' | 'decode';

type Algorithm = 'HS256' | 'HS384' | 'HS512' | 'RS256' | 'RS384' | 'RS512' | 'PS256' | 'PS384' | 'PS512' | 'ES256' | 'ES384' | 'ES512';

type Message = { key: string } | { text: string };

type ResultSeverity = 'success' | 'warning' | 'error';

interface TextSpan {
  start: number;
  length: number;
}

interface Claim {
  key: string;
  value: string;
  formattedValue: string | null;
  timestamp: number | null;
  descriptionKey: string | null;
  span: TextSpan | null;
  valueSpan: TextSpan | null;
}

interface DecodeRequest {
  token: string;
  validateSignature: boolean;
  validateIssuerSigningKey: boolean;
  signatureInBase64: boolean;
  signature: string;
  publicKey: string;
  validateIssuers: boolean;
  issuers: string;
  validateAudiences: boolean;
  audiences: string;
  validateLifetime: boolean;
  validateActors: boolean;
}

interface DecodeResponse {
  algorithm: Algorithm | null;
  severity: ResultSeverity | null;
  message: Message | null;
  header: string | null;
  payload: string | null;
  claims: Claim[];
}

interface Expiration {
  years: number;
  months: number;
  days: number;
  hours: number;
  minutes: number;
}

interface EncodeRequest {
  payload: string;
  algorithm: Algorithm;
  signature: string;
  signatureInBase64: boolean;
  privateKey: string;
  hasIssuer: boolean;
  issuers: string;
  hasAudience: boolean;
  audiences: string;
  hasExpiration: boolean;
  expiration: Expiration;
  hasDefaultTime: boolean;
}

interface EncodeResponse {
  token: string | null;
  severity: 'error' | null;
  message: Message | null;
}

const algorithms: Algorithm[] = ['HS256', 'HS384', 'HS512', 'RS256', 'RS384', 'RS512', 'PS256', 'PS384', 'PS512', 'ES256', 'ES384', 'ES512'];

const isSymmetric = (algorithm: Algorithm) => algorithm.startsWith('HS');

const encoderHeader = (algorithm: Algorithm) => `{\n  "alg": "${algorithm}",\n  "typ": "JWT"\n}`;

const validationGlyph = '\uEC9E';
const optionGlyph = '\uE30A';
const decoderSetting = (name: string) => `JsonWebTokenDecoderGuiTool.${name}`;
const encoderSetting = (name: string) => `JsonWebTokenEncoderGuiTool.${name}`;

function useMessageText() {
  const { t } = useTranslation('JsonWebTokenEncoderDecoder');
  return (message: Message | null) => (message === null ? '' : 'key' in message ? t(message.key) : message.text);
}

function Disabled({ when, children }: { when: boolean; children: ReactNode }) {
  return (
    <fieldset disabled={when} style={{ border: 0, padding: 0, margin: 0, minWidth: 0, opacity: when ? 0.5 : 1 }}>
      {children}
    </fieldset>
  );
}

function FixedHeight({ height, children }: { height: number; children: ReactNode }) {
  return <div style={{ height, display: 'flex', flexDirection: 'column' }}>{children}</div>;
}

function Shown({ when, children }: { when: boolean; children: ReactNode }) {
  return <div style={{ display: when ? 'flex' : 'none', flexDirection: 'column', flex: 1, minHeight: 0 }}>{children}</div>;
}

function YesNoSwitch({ checked, onChange }: { checked: boolean; onChange: (checked: boolean) => void }) {
  const { t } = useTranslation('JsonWebTokenEncoderDecoder');
  return <Switch checked={checked} onChange={onChange} onText={t('Yes')} offText={t('No')} />;
}

export default function JsonWebTokenEncoderDecoder({ toolId }: ToolPageProps) {
  const { t } = useTranslation('JsonWebTokenEncoderDecoder');
  const [mode, setMode] = useToolSetting<Mode>(toolId, 'toolModeSetting', 'decode');

  return (
    <Stack gap={24}>
      <Stack gap={4}>
        <Label>{t('ConfigurationTitle')}</Label>
        <Setting glyph={Glyph.Conversion} title={t('ToolModeTitle')} description={t('ToolModeDescription')}>
          <Switch checked={mode === 'encode'} onChange={(encode) => setMode(encode ? 'encode' : 'decode')} onText={t('EncodeMode')} offText={t('DecodeMode')} />
        </Setting>
      </Stack>
      <div style={{ display: mode === 'decode' ? 'contents' : 'none' }}>
        <Decoder toolId={toolId} />
      </div>
      <div style={{ display: mode === 'encode' ? 'contents' : 'none' }}>
        <Encoder toolId={toolId} />
      </div>
    </Stack>
  );
}

function Decoder({ toolId }: { toolId: string }) {
  const { t } = useTranslation('JsonWebTokenEncoderDecoder');
  const messageText = useMessageText();
  const [validate, setValidate] = useSetting(decoderSetting('validateTokenSetting'), false);
  const [validateSigningKey, setValidateSigningKey] = useSetting(decoderSetting('validateTokenIssuerSigningKeySetting'), false);
  const [signatureInBase64, setSignatureInBase64] = useSetting(decoderSetting('isSignatureKeyInBase64FormatSwitchSetting'), false);
  const [validateIssuers, setValidateIssuers] = useSetting(decoderSetting('validateTokenIssuerSetting'), false);
  const [issuers, setIssuers] = useSetting(decoderSetting('tokenIssuerSetting'), '');
  const [validateAudiences, setValidateAudiences] = useSetting(decoderSetting('validateTokenAudiencesSetting'), false);
  const [audiences, setAudiences] = useSetting(decoderSetting('tokenAudiencesSetting'), '');
  const [validateLifetime, setValidateLifetime] = useSetting(decoderSetting('validateTokenLifetimeSetting'), false);
  const [validateActors, setValidateActors] = useSetting(decoderSetting('validateTokenActorsSetting'), false);
  const [token, setToken] = useState('');
  const [signature, setSignature] = useState('');
  const [publicKey, setPublicKey] = useState('');
  const [showClaims, setShowClaims] = useState(false);
  const [decoded, setDecoded] = useState<{ header: string; payload: string; claims: Claim[] }>({ header: '', payload: '', claims: [] });

  const request: DecodeRequest = {
    token,
    validateSignature: validate,
    validateIssuerSigningKey: validateSigningKey,
    signatureInBase64,
    signature,
    publicKey,
    validateIssuers,
    issuers,
    validateAudiences,
    audiences,
    validateLifetime,
    validateActors,
  };
  const result = useToolOperation<DecodeRequest, DecodeResponse>(toolId, 'decode', request).data;
  const algorithm = result?.algorithm ?? null;

  useEffect(() => {
    if (!result) return;
    if (result.severity === null) setDecoded({ header: '', payload: '', claims: [] });
    else if (result.header !== null && result.payload !== null) setDecoded({ header: result.header, payload: result.payload, claims: result.claims });
  }, [result]);

  const describedClaims = decoded.claims.filter((claim) => claim.descriptionKey !== null);
  const tooltips = useMemo(() => {
    const highlights: TextHighlight[] = [];
    for (const claim of decoded.claims) {
      if (claim.descriptionKey !== null && claim.span) {
        highlights.push({ start: claim.span.start, end: claim.span.start + claim.span.length, color: 'none', hoverMessage: t(claim.descriptionKey) });
      }
      if (claim.timestamp !== null && claim.valueSpan) {
        highlights.push({
          start: claim.valueSpan.start,
          end: claim.valueSpan.start + claim.valueSpan.length,
          color: 'none',
          hoverMessage: claim.formattedValue ?? '',
        });
      }
    }
    return highlights;
  }, [decoded.claims, t]);

  const showSignature = validate && token.trim() !== '' && algorithm !== null && isSymmetric(algorithm);
  const showPublicKey = validate && token.trim() !== '' && algorithm !== null && !isSymmetric(algorithm);
  const claimsToggle = <IconButton glyph={'\uF4A5'} title="" onClick={() => setShowClaims(!showClaims)} active={showClaims} />;

  return (
    <Stack gap={24}>
      <Stack gap={4}>
        <SettingGroup
          glyph={validationGlyph}
          title={t('DecodeValidateTokenSettingsTitle')}
          description={t('DecodeValidateTokenSettingsDescription')}
          control={<Switch checked={validate} onChange={setValidate} />}
        >
          <Disabled when={!validate}>
            <SettingGroup
              glyph={optionGlyph}
              title={t('DecodeValidateTokenIssuerSigningKeyTitle')}
              control={<YesNoSwitch checked={validateSigningKey} onChange={setValidateSigningKey} />}
            >
              <Disabled when={!validateSigningKey}>
                <Setting title={t('SignatureFormat')} description={`${t('PlainText')} / ${t('Base64')}`}>
                  <Switch checked={signatureInBase64} onChange={setSignatureInBase64} onText={t('Base64')} offText={t('PlainText')} />
                </Setting>
              </Disabled>
            </SettingGroup>
            <SettingGroup
              glyph={optionGlyph}
              title={t('DecodeValidateTokenIssuerTitle')}
              control={<YesNoSwitch checked={validateIssuers} onChange={setValidateIssuers} />}
            >
              <Disabled when={!validateIssuers}>
                <div style={{ padding: '8px 16px' }}>
                  <TextInput title={t('DecodeValidateTokenIssuerInputLabel')} value={issuers} onChange={setIssuers} />
                </div>
              </Disabled>
            </SettingGroup>
            <SettingGroup
              glyph={optionGlyph}
              title={t('DecodeValidateTokenAudiencesTitle')}
              control={<YesNoSwitch checked={validateAudiences} onChange={setValidateAudiences} />}
            >
              <Disabled when={!validateAudiences}>
                <div style={{ padding: '8px 16px' }}>
                  <TextInput title={t('DecodeValidateTokenAudiencesInputLabel')} value={audiences} onChange={setAudiences} />
                </div>
              </Disabled>
            </SettingGroup>
            <Setting glyph={optionGlyph} title={t('DecodeValidateTokenLifetimeTitle')}>
              <YesNoSwitch checked={validateLifetime} onChange={setValidateLifetime} />
            </Setting>
            <Setting glyph={optionGlyph} title={t('DecodeValidateTokenActorsTitle')}>
              <YesNoSwitch checked={validateActors} onChange={setValidateActors} />
            </Setting>
          </Disabled>
        </SettingGroup>
        {result?.severity && <InfoBar severity={result.severity} message={messageText(result.message)} />}
      </Stack>
      <Stack gap={8}>
        <FixedHeight height={140}>
          <TextEditor title={t('TokenInputTitle')} value={token} onChange={setToken} wrap="always" extendable={false} />
        </FixedHeight>
        {showSignature && (
          <FixedHeight height={120}>
            <TextEditor title={t('SignatureInputTitle')} value={signature} onChange={setSignature} extendable={false} />
          </FixedHeight>
        )}
        {showPublicKey && (
          <FixedHeight height={160}>
            <TextEditor title={t('PublicKeyInputTitle')} value={publicKey} onChange={setPublicKey} extendable={false} />
          </FixedHeight>
        )}
      </Stack>
      <FixedHeight height={400}>
        <SplitView
          first={<TextEditor title={t('HeaderInputTitle')} value={decoded.header} readOnly language="json" extendable={false} />}
          second={
            <>
              <Shown when={showClaims}>
                <DataGrid
                  columns={[t('ClaimTypeTitle'), t('ClaimValueTitle')]}
                  rows={describedClaims.map((claim) => [claim.key, claim.formattedValue ?? claim.value])}
                  actions={claimsToggle}
                />
              </Shown>
              <Shown when={!showClaims}>
                <TextEditor title={t('PayloadInputTitle')} value={decoded.payload} readOnly language="json" highlights={tooltips} actions={claimsToggle} />
              </Shown>
            </>
          }
        />
      </FixedHeight>
    </Stack>
  );
}

function Encoder({ toolId }: { toolId: string }) {
  const { t } = useTranslation('JsonWebTokenEncoderDecoder');
  const messageText = useMessageText();
  const [algorithm, setAlgorithm] = useSetting<Algorithm>(encoderSetting('tokenAlgorithmSetting'), 'HS256');
  const [hasIssuer, setHasIssuer] = useSetting(encoderSetting('tokenHasIssuerSetting'), false);
  const [issuers, setIssuers] = useSetting(encoderSetting('tokenIssuerSetting'), '');
  const [hasAudience, setHasAudience] = useSetting(encoderSetting('tokenHasAudienceSetting'), false);
  const [audiences, setAudiences] = useSetting(encoderSetting('tokenAudienceSetting'), '');
  const [hasDefaultTime, setHasDefaultTime] = useSetting(encoderSetting('tokenHasDefaultTimeSetting'), false);
  const [hasExpiration, setHasExpiration] = useSetting(encoderSetting('tokenHasExpirationSetting'), false);
  const [expiration, setExpiration] = useSetting<Expiration>(encoderSetting('tokenExpirationSettings'), {
    years: 0,
    months: 0,
    days: 0,
    hours: 0,
    minutes: 0,
  });
  const [signatureInBase64, setSignatureInBase64] = useSetting(encoderSetting('isSignatureInBase64Format'), false);
  const [payload, setPayload] = useState('');
  const [signature, setSignature] = useState('');
  const [privateKey, setPrivateKey] = useState('');
  const [token, setToken] = useState('');

  const request: EncodeRequest = {
    payload,
    algorithm,
    signature,
    signatureInBase64,
    privateKey,
    hasIssuer,
    issuers,
    hasAudience,
    audiences,
    hasExpiration,
    expiration,
    hasDefaultTime,
  };
  const result = useToolOperation<EncodeRequest, EncodeResponse>(toolId, 'encode', request).data;

  useEffect(() => {
    if (result && result.severity === null) setToken(result.token ?? '');
  }, [result]);

  const expirationFields: { field: keyof Expiration; title: string; max: number }[] = [
    { field: 'years', title: 'EncodeTokenExpirationYearInputTitle', max: 9999 },
    { field: 'months', title: 'EncodeTokenExpirationMonthInputTitle', max: 12 },
    { field: 'days', title: 'EncodeTokenExpirationDayInputTitle', max: 31 },
    { field: 'hours', title: 'EncodeTokenExpirationHourInputTitle', max: 24 },
    { field: 'minutes', title: 'EncodeTokenExpirationMinuteInputTitle', max: 59 },
  ];

  return (
    <Stack gap={24}>
      <Stack gap={4}>
        <SettingGroup glyph={validationGlyph} title={t('EncodeTokenSettingsTitle')} description={t('EncodeTokenSettingsDescription')}>
          <Setting glyph={'\uF1EE'} title={t('EncodeTokenAlgorithmTitle')}>
            <Select<Algorithm> value={algorithm} onChange={setAlgorithm} options={algorithms.map((value) => ({ value, label: value }))} />
          </Setting>
          <SettingGroup glyph={optionGlyph} title={t('EncodeTokenHasIssuerTitle')} control={<YesNoSwitch checked={hasIssuer} onChange={setHasIssuer} />}>
            <Disabled when={!hasIssuer}>
              <div style={{ padding: '8px 16px' }}>
                <TextInput title={t('EncodeTokenIssuerInputTitle')} value={issuers} onChange={setIssuers} />
              </div>
            </Disabled>
          </SettingGroup>
          <SettingGroup glyph={optionGlyph} title={t('EncodeTokenHasAudienceTitle')} control={<YesNoSwitch checked={hasAudience} onChange={setHasAudience} />}>
            <Disabled when={!hasAudience}>
              <div style={{ padding: '8px 16px' }}>
                <TextInput title={t('EncodeTokenAudienceInputTitle')} value={audiences} onChange={setAudiences} />
              </div>
            </Disabled>
          </SettingGroup>
          <SettingGroup glyph={'\uE243'} title={t('EncodeTokenHasExpirationTitle')} control={<YesNoSwitch checked={hasExpiration} onChange={setHasExpiration} />}>
            <Disabled when={!hasExpiration}>
              <div style={{ display: 'grid', gridTemplateColumns: 'repeat(5, 1fr)', gap: 8, padding: '8px 16px' }}>
                {expirationFields.map(({ field, title, max }) => (
                  <Stack key={field} gap={4}>
                    <div className="field-title">{t(title)}</div>
                    <NumberInput
                      value={expiration[field]}
                      min={0}
                      max={max}
                      ariaLabel={t(title)}
                      onChange={(value) => setExpiration({ ...expiration, [field]: value })}
                    />
                  </Stack>
                ))}
              </div>
            </Disabled>
          </SettingGroup>
          <Setting glyph={'\uE36E'} title={t('EncodeTokenHasDefaultTimeTitle')}>
            <YesNoSwitch checked={hasDefaultTime} onChange={setHasDefaultTime} />
          </Setting>
          {isSymmetric(algorithm) && (
            <Setting glyph={Glyph.Conversion} title={t('SignatureFormat')}>
              <Switch checked={signatureInBase64} onChange={setSignatureInBase64} onText={t('Base64')} offText={t('PlainText')} />
            </Setting>
          )}
        </SettingGroup>
        {result?.severity === 'error' && <InfoBar severity="error" message={messageText(result.message)} />}
      </Stack>
      <FixedHeight height={140}>
        <TextEditor title={t('TokenInputTitle')} value={token} readOnly wrap="always" extendable={false} />
      </FixedHeight>
      <FixedHeight height={400}>
        <SplitView
          first={<TextEditor title={t('HeaderInputTitle')} value={encoderHeader(algorithm)} readOnly language="json" />}
          second={<TextEditor title={t('PayloadInputTitle')} value={payload} onChange={setPayload} language="json" />}
        />
      </FixedHeight>
      {isSymmetric(algorithm) ? (
        <FixedHeight height={120}>
          <TextEditor title={t('SignatureInputTitle')} value={signature} onChange={setSignature} extendable={false} />
        </FixedHeight>
      ) : (
        <FixedHeight height={160}>
          <TextEditor title={t('PrivateKeyInputTitle')} value={privateKey} onChange={setPrivateKey} extendable={false} />
        </FixedHeight>
      )}
    </Stack>
  );
}
