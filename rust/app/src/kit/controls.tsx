import { useState, type CSSProperties, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { FontIcon, Glyph } from './Icon';

export function Button({
  children,
  onClick,
  glyph,
  accent,
  disabled,
  title,
}: {
  children?: ReactNode;
  onClick?: () => void;
  glyph?: string;
  accent?: boolean;
  disabled?: boolean;
  title?: string;
}) {
  return (
    <button type="button" className={`button ${accent ? 'accent' : ''}`} onClick={onClick} disabled={disabled} title={title}>
      {glyph && <FontIcon glyph={glyph} />}
      {children && <span>{children}</span>}
    </button>
  );
}

export function IconButton({ glyph, title, onClick, active }: { glyph: string; title: string; onClick: () => void; active?: boolean }) {
  return (
    <button type="button" className={`icon-button ${active ? 'active' : ''}`} title={title} aria-label={title} onClick={onClick}>
      <FontIcon glyph={glyph} />
    </button>
  );
}

export function CopyButton({ text, label }: { text: string; label?: boolean }) {
  const { t } = useTranslation('UITextInputWrapper');
  return (
    <Button glyph={Glyph.Copy} title={t('CopyButtonText')} onClick={() => void writeText(text)}>
      {label ? t('CopyButtonText') : undefined}
    </Button>
  );
}

export function Switch({
  checked,
  onChange,
  onText,
  offText,
  disabled,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  onText?: string;
  offText?: string;
  disabled?: boolean;
}) {
  const { t } = useTranslation('ToggleSwitch');
  return (
    <label className="switch">
      <span className="switch-text">{checked ? (onText ?? t('On')) : (offText ?? t('Off'))}</span>
      <input type="checkbox" role="switch" checked={checked} disabled={disabled} onChange={(event) => onChange(event.target.checked)} />
      <span className="switch-track" />
    </label>
  );
}

export interface SelectOption<T extends string | number> {
  value: T;
  label: string;
}

export function Select<T extends string | number>({
  value,
  options,
  onChange,
  ariaLabel,
}: {
  value: T;
  options: SelectOption<T>[];
  onChange: (value: T) => void;
  ariaLabel?: string;
}) {
  const index = options.findIndex((option) => option.value === value);
  return (
    <select className="select" aria-label={ariaLabel} value={index} onChange={(event) => onChange(options[Number(event.target.value)].value)}>
      {options.map((option, i) => (
        <option key={String(option.value)} value={i}>
          {option.label}
        </option>
      ))}
    </select>
  );
}

export function NumberInput({
  value,
  onChange,
  min,
  max,
  step,
  ariaLabel,
}: {
  value: number;
  onChange: (value: number) => void;
  min?: number;
  max?: number;
  step?: number;
  ariaLabel?: string;
}) {
  return (
    <input
      className="text-input number-input"
      type="number"
      aria-label={ariaLabel}
      value={Number.isFinite(value) ? value : ''}
      min={min}
      max={max}
      step={step}
      onChange={(event) => {
        const parsed = Number(event.target.value);
        if (event.target.value === '' || Number.isNaN(parsed)) return;
        onChange(Math.min(max ?? Infinity, Math.max(min ?? -Infinity, parsed)));
      }}
    />
  );
}

export function TextInput({
  value,
  onChange,
  title,
  placeholder,
  readOnly,
  copyable,
  password,
  error,
  monospace,
}: {
  value: string;
  onChange?: (value: string) => void;
  title?: string;
  placeholder?: string;
  readOnly?: boolean;
  copyable?: boolean;
  password?: boolean;
  error?: boolean;
  monospace?: boolean;
}) {
  const [revealed, setRevealed] = useState(false);
  return (
    <div className="text-input-field">
      {title && <div className="field-title">{title}</div>}
      <div className="text-input-row">
        <input
          className={`text-input ${error ? 'error' : ''} ${monospace ? 'monospace' : ''}`}
          type={password && !revealed ? 'password' : 'text'}
          value={value}
          placeholder={placeholder}
          readOnly={readOnly}
          aria-label={title ?? placeholder}
          spellCheck={false}
          onChange={(event) => onChange?.(event.target.value)}
        />
        {password && <IconButton glyph={Glyph.View} title="" onClick={() => setRevealed(!revealed)} active={revealed} />}
        {copyable && <CopyButton text={value} />}
      </div>
    </div>
  );
}

export function Label({ children, style, variant }: { children: ReactNode; style?: CSSProperties; variant?: 'title' | 'subtitle' | 'body' | 'caption' }) {
  return (
    <div className={`label label-${variant ?? 'body'}`} style={style}>
      {children}
    </div>
  );
}

export type Severity = 'informational' | 'success' | 'warning' | 'error';

export function InfoBar({ severity, title, message, onClose }: { severity: Severity; title?: string; message?: ReactNode; onClose?: () => void }) {
  const { t } = useTranslation('GlobalStrings');
  const glyph = { informational: Glyph.Info, success: Glyph.Success, warning: Glyph.Warning, error: Glyph.Error }[severity];
  return (
    <div className={`info-bar info-bar-${severity}`} role={severity === 'error' ? 'alert' : 'status'}>
      <FontIcon glyph={glyph} className="info-bar-icon" />
      <div className="info-bar-content">
        {title && <strong>{title}</strong>}
        {message && <span>{message}</span>}
      </div>
      {onClose && <IconButton glyph={Glyph.Dismiss} title={t('Close')} onClick={onClose} />}
    </div>
  );
}

export function ProgressRing({ size = 16 }: { size?: number }) {
  return <span className="progress-ring" style={{ width: size, height: size }} role="progressbar" />;
}

export function ProgressBar({ value }: { value?: number }) {
  return (
    <div className="progress-bar" role="progressbar" aria-valuenow={value}>
      <div className={`progress-bar-fill ${value === undefined ? 'indeterminate' : ''}`} style={{ width: value === undefined ? undefined : `${value}%` }} />
    </div>
  );
}

export function Stack({
  children,
  horizontal,
  gap = 8,
  wrap,
  align,
  style,
  className,
}: {
  children: ReactNode;
  horizontal?: boolean;
  gap?: number;
  wrap?: boolean;
  align?: CSSProperties['alignItems'];
  style?: CSSProperties;
  className?: string;
}) {
  return (
    <div
      className={`${horizontal ? 'stack-horizontal' : 'stack-vertical'} ${className ?? ''}`}
      style={{ display: 'flex', flexDirection: horizontal ? 'row' : 'column', gap, flexWrap: wrap ? 'wrap' : undefined, alignItems: align, minHeight: 0, minWidth: 0, ...style }}
    >
      {children}
    </div>
  );
}

export function Card({ children, style }: { children: ReactNode; style?: CSSProperties }) {
  return (
    <div className="card" style={style}>
      {children}
    </div>
  );
}
