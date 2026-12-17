import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invokeTool } from '../../api';
import { Button, Card, InfoBar, Label, Select, Setting, SettingGroup, Stack, Switch, TextInput, useToolSetting, type ToolPageProps } from '../../kit';
import { translateMessage, type Message } from './message';

type DateFormat = 'ticks' | 'seconds' | 'milliseconds';
type DateComponent = 'year' | 'month' | 'day' | 'hour' | 'minute' | 'second' | 'millisecond';
type DateFields = Record<DateComponent, number>;

interface Settings {
  timeZone: string;
  format: DateFormat;
  useCustomEpoch: boolean;
  customEpoch: string;
}

interface DateView {
  timestamp: string;
  iso: string;
  date: string;
  fields: DateFields;
  customEpoch: string;
  epochFields: DateFields;
  dst: {
    daylightSaving: string;
    offset: string;
    utcTicks: string;
    localDateTime: string;
    utcDateTime: string;
  };
}

interface ConvertResponse {
  view: DateView | null;
  error: Message | null;
}

interface InitialState {
  timeZones: { id: string; displayName: string }[];
  localTimeZone: string;
  date: string;
  customEpoch: string;
}

type EditedText = 'timestamp' | 'iso';

interface FieldDefinition {
  component: DateComponent;
  title: string;
  min: number;
  max: number;
}

const dateFields: FieldDefinition[] = [
  { component: 'year', title: 'YearTitle', min: 1, max: 9999 },
  { component: 'month', title: 'MonthTitle', min: 0, max: 13 },
  { component: 'day', title: 'DayTitle', min: -1, max: 32 },
  { component: 'hour', title: 'HourTitle', min: -1, max: 24 },
  { component: 'minute', title: 'MinutesTitle', min: -1, max: 60 },
  { component: 'second', title: 'SecondsTitle', min: -1, max: 60 },
  { component: 'millisecond', title: 'MillisecondsTitle', min: -1, max: 1001 },
];

const epochFields: FieldDefinition[] = [
  { component: 'year', title: 'YearTitle', min: 0, max: 9999 },
  { component: 'month', title: 'MonthTitle', min: 1, max: 12 },
  { component: 'day', title: 'DayTitle', min: 1, max: 31 },
  { component: 'hour', title: 'HourTitle', min: 0, max: 24 },
  { component: 'minute', title: 'MinutesTitle', min: 0, max: 59 },
  { component: 'second', title: 'SecondsTitle', min: 0, max: 59 },
  { component: 'millisecond', title: 'MillisecondsTitle', min: 0, max: 999 },
];

const nowGlyph = '';

export default function DateConverter({ toolId, incoming }: ToolPageProps) {
  const { t } = useTranslation('DateConverter');
  const [useCustomEpoch, setUseCustomEpoch] = useToolSetting(toolId, 'useCustomEpochSettings', false);
  const [customEpoch, setCustomEpoch] = useToolSetting(toolId, 'customEpochSettings', '');
  const [currentTime, setCurrentTime] = useToolSetting(toolId, 'currentTimeSettings', '');
  const [timeZoneSetting, setTimeZone] = useToolSetting(toolId, 'timeZoneIdSettings', '');
  const [format, setFormat] = useToolSetting<DateFormat>(toolId, 'formatSettings', 'seconds');
  const [initial, setInitial] = useState<InitialState>();
  const [view, setView] = useState<DateView>();
  const [timestampText, setTimestampText] = useState('');
  const [isoText, setIsoText] = useState('');
  const [error, setError] = useState<string>();
  const timeZone = timeZoneSetting || initial?.localTimeZone || '';

  const latest = useRef({ settings: { timeZone, format, useCustomEpoch, customEpoch }, currentTime, initial });
  latest.current = { settings: { timeZone, format, useCustomEpoch, customEpoch }, currentTime, initial };
  const sequence = useRef(0);
  const initialized = useRef<Promise<void>>(undefined);

  const run = useCallback(
    (op: string, payload: object, overrides: Partial<Settings> = {}, edited?: EditedText) => {
      const { settings, initial: defaults } = latest.current;
      const request: Settings = {
        ...settings,
        timeZone: settings.timeZone || defaults?.localTimeZone || '',
        customEpoch: settings.customEpoch || defaults?.customEpoch || '',
        ...overrides,
      };
      const current = ++sequence.current;
      invokeTool<ConvertResponse>(toolId, op, { ...request, ...payload })
        .then((response) => {
          if (current !== sequence.current) return;
          if (!response.view) {
            setError(response.error ? translateMessage(t, response.error) : undefined);
            return;
          }
          const next = response.view;
          setError(undefined);
          setView(next);
          setCurrentTime(next.date);
          setCustomEpoch(next.customEpoch);
          if (edited !== 'timestamp') setTimestampText(next.timestamp);
          if (edited !== 'iso') setIsoText(next.iso);
        })
        .catch(() => undefined);
    },
    [toolId, t, setCurrentTime, setCustomEpoch],
  );

  const currentDate = () => latest.current.currentTime || latest.current.initial?.date || '';

  useEffect(() => {
    initialized.current = invokeTool<InitialState>(toolId, 'initialState', {}).then((state) => {
      latest.current.initial = state;
      setInitial(state);
      run('convertDate', { date: latest.current.currentTime || state.date });
    });
  }, [toolId, run]);

  useEffect(() => {
    if (incoming?.dataType !== 'Date') return;
    void (initialized.current ?? Promise.resolve()).then(() => run('convertDate', { date: incoming.data }));
  }, [incoming, run]);

  function changeSetting(overrides: Partial<Settings>) {
    run('convertDate', { date: currentDate() }, overrides);
  }

  function changeTimestamp(value: string) {
    setTimestampText(value);
    run('convertTimestamp', { timestamp: value }, {}, 'timestamp');
  }

  function now() {
    void invokeTool<{ timestamp: string }>(toolId, 'now', { ...latest.current.settings, timeZone, customEpoch: customEpoch || initial?.customEpoch || '' }).then(
      ({ timestamp }) => {
        setTimestampText(timestamp);
        run('convertTimestamp', { timestamp });
      },
    );
  }

  const nowButton = <Button glyph={nowGlyph} title={t('Now')} onClick={now} />;

  return (
    <Stack gap={16}>
      <Stack gap={4}>
        {error && <InfoBar severity="error" message={error} onClose={() => setError(undefined)} />}
        <SettingGroup
          glyph={''}
          title={t('EpochSwitchTitle')}
          description={t('EpochSwitchDescription')}
          control={
            <Switch
              checked={useCustomEpoch}
              onChange={(value) => {
                setUseCustomEpoch(value);
                changeSetting({ useCustomEpoch: value });
              }}
              onText={t('Yes')}
              offText={t('No')}
            />
          }
        >
          <fieldset disabled={!useCustomEpoch} style={{ ...fieldsetStyle, opacity: useCustomEpoch ? undefined : 0.5 }}>
            <DateFieldGrid
              t={t}
              fields={epochFields}
              values={view?.epochFields}
              onChange={(component, value) => run('changeEpoch', { date: currentDate(), component, value })}
            />
          </fieldset>
        </SettingGroup>
        <Setting glyph={''} title={t('TimeZoneTitle')}>
          <Select<string>
            value={timeZone}
            onChange={(value) => {
              setTimeZone(value);
              changeSetting({ timeZone: value });
            }}
            options={(initial?.timeZones ?? []).map((zone) => ({ value: zone.id, label: zone.displayName }))}
            ariaLabel={t('TimeZoneTitle')}
          />
        </Setting>
        <Setting glyph={''} title={t('FormatTitle')}>
          <Select<DateFormat>
            value={format}
            onChange={(value) => {
              setFormat(value);
              changeSetting({ format: value });
            }}
            options={[
              { value: 'ticks', label: t('Ticks') },
              { value: 'seconds', label: t('Seconds') },
              { value: 'milliseconds', label: t('Milliseconds') },
            ]}
            ariaLabel={t('FormatTitle')}
          />
        </Setting>
      </Stack>
      <Stack gap={8}>
        <Card>
          <Stack gap={8}>
            <Label>{view ? t(view.dst.daylightSaving) : ''}</Label>
            <div style={dstGridStyle}>
              <Label>{t('OffsetTitle')}</Label>
              <Label>{view?.dst.offset}</Label>
              <Label>{t('UtcTicksTitle')}</Label>
              <Label>{view?.dst.utcTicks}</Label>
              <Label>{t('LocalDateTime')}</Label>
              <Label>{view?.dst.localDateTime}</Label>
              <Label>{t('UTCDateTime')}</Label>
              <Label>{view?.dst.utcDateTime}</Label>
            </div>
          </Stack>
        </Card>
        <Stack horizontal gap={8} align="flex-end">
          <div style={{ flex: 1 }}>
            <TextInput title={t('TimestampTitle')} value={timestampText} onChange={changeTimestamp} copyable monospace />
          </div>
          {nowButton}
        </Stack>
        <Stack horizontal gap={8} align="flex-end">
          <div style={{ flex: 1 }}>
            <TextInput
              title={t('ISO8601Title')}
              value={isoText}
              onChange={(value) => {
                setIsoText(value);
                run('convertIso', { iso: value }, {}, 'iso');
              }}
              copyable
              monospace
            />
          </div>
          {nowButton}
        </Stack>
        <DateFieldGrid
          t={t}
          fields={dateFields}
          values={view?.fields}
          disabled={format === 'seconds' ? ['millisecond'] : []}
          onChange={(component, value) => run('changeDate', { date: currentDate(), component, value })}
        />
      </Stack>
    </Stack>
  );
}

const fieldsetStyle = { border: 0, margin: 0, padding: 0, minWidth: 0 };

const dstGridStyle = { display: 'grid', gridTemplateColumns: 'repeat(4, 1fr)', rowGap: 4, columnGap: 8 };

/** Year, month and day on one row, then hour, minutes, seconds and milliseconds, as in the original grids. */
function DateFieldGrid({
  t,
  fields,
  values,
  disabled = [],
  onChange,
}: {
  t: (key: string) => string;
  fields: FieldDefinition[];
  values: DateFields | undefined;
  disabled?: DateComponent[];
  onChange: (component: DateComponent, value: string) => void;
}) {
  const row = (definitions: FieldDefinition[]) => (
    <div style={{ display: 'grid', gridTemplateColumns: `repeat(${definitions.length}, 1fr)`, gap: 8 }}>
      {definitions.map((definition) => (
        <DateField
          key={definition.component}
          title={t(definition.title)}
          definition={definition}
          value={values?.[definition.component]}
          disabled={disabled.includes(definition.component)}
          onChange={(value) => onChange(definition.component, value)}
        />
      ))}
    </div>
  );
  return (
    <Stack gap={8}>
      {row(fields.slice(0, 3))}
      {row(fields.slice(3))}
    </Stack>
  );
}

/** A number box that keeps what is typed until the converted date replaces it. */
function DateField({
  title,
  definition,
  value,
  disabled,
  onChange,
}: {
  title: string;
  definition: FieldDefinition;
  value: number | undefined;
  disabled: boolean;
  onChange: (value: string) => void;
}) {
  const [text, setText] = useState(value === undefined ? '' : String(value));

  useEffect(() => {
    if (value !== undefined) setText(String(value));
  }, [value]);

  return (
    <div className="text-input-field">
      <div className="field-title">{title}</div>
      <input
        className="text-input number-input"
        type="number"
        aria-label={title}
        value={text}
        min={definition.min}
        max={definition.max}
        step={1}
        disabled={disabled}
        style={{ width: '100%', boxSizing: 'border-box', opacity: disabled ? 0.5 : undefined }}
        onChange={(event) => {
          const typed = event.target.value;
          setText(typed);
          const number = Number(typed);
          if (typed === '' || Number.isNaN(number)) return;
          onChange(String(Math.min(definition.max, Math.max(definition.min, number))));
        }}
      />
    </div>
  );
}
