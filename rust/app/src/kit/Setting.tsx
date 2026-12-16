import { useState, type ReactNode } from 'react';
import { FontIcon, Glyph } from './Icon';
import type { Icon } from '../api';

interface SettingProps {
  title: string;
  description?: string;
  glyph?: string;
  icon?: Icon;
  children?: ReactNode;
}

/** A settings row: icon, title and description on the left, the interactive control on the right. */
export function Setting({ title, description, glyph, icon, children }: SettingProps) {
  return (
    <div className="setting">
      <div className="setting-icon">{(glyph || icon) && <FontIcon glyph={glyph} icon={icon} size={20} />}</div>
      <div className="setting-text">
        <div className="setting-title">{title}</div>
        {description && <div className="setting-description">{description}</div>}
      </div>
      <div className="setting-control">{children}</div>
    </div>
  );
}

/** An expandable settings row whose nested settings appear below it. */
export function SettingGroup({ title, description, glyph, icon, children, control }: SettingProps & { control?: ReactNode }) {
  const [expanded, setExpanded] = useState(false);
  return (
    <div className={`setting-group ${expanded ? 'expanded' : ''}`}>
      <div className="setting setting-group-header" onClick={() => setExpanded(!expanded)}>
        <div className="setting-icon">{(glyph || icon) && <FontIcon glyph={glyph} icon={icon} size={20} />}</div>
        <div className="setting-text">
          <div className="setting-title">{title}</div>
          {description && <div className="setting-description">{description}</div>}
        </div>
        <div className="setting-control" onClick={(event) => event.stopPropagation()}>
          {control}
        </div>
        <button type="button" className="setting-group-chevron" aria-expanded={expanded} aria-label={title}>
          <FontIcon glyph={Glyph.ChevronDown} />
        </button>
      </div>
      {expanded && <div className="setting-group-children">{children}</div>}
    </div>
  );
}
