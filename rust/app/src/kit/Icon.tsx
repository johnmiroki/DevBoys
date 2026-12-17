import type { Icon as IconInfo } from '../api';

/** FluentSystemIcons glyphs used by the shell and the component kit. */
export const Glyph = {
  AllTools: '\uE70F',
  Paste: '\uF2D5',
  OpenFile: '\uF378',
  Clear: '\uF369',
  SaveAs: '\uF67F',
  Copy: '\uF32B',
  More: '\uE823',
  Expand: '\uF15F',
  Shrink: '\uF165',
  View: '\uE5F2',
  FavoriteOff: '\uF70F',
  FavoriteOn: '\uF71A',
  CompactOverlayEnter: '\uF364',
  CompactOverlayExit: '\uF42C',
  Search: '\uF68F',
  Settings: '\uF6A9',
  SupportDevelopment: '\uE6FF',
  SmartDetection: '\uF4D5',
  Language: '\uF4F2',
  Theme: '\uF591',
  ChevronDown: '\uF2A3',
  Warning: '\uF869',
  Error: '\uF3F1',
  Info: '\uF4A2',
  Success: '\uF298',
  Dismiss: '\uF369',
  Recent: '\uED83',
  TextEditor: '\uE3BB',
  Folder: '\uF418',
  Bot: '\uE1B8',
  CompactMode: '\uE0DC',
  Links: '\uF4E4',
  Conversion: '\uF18D',
} as const;

export function FontIcon({ icon, glyph, size, className }: { icon?: IconInfo; glyph?: string; size?: number; className?: string }) {
  const font = icon?.font ?? 'FluentSystemIcons';
  return (
    <span
      aria-hidden
      className={`font-icon ${className ?? ''}`}
      style={{ fontFamily: `'${font}'`, fontSize: size ? `${size}px` : undefined }}
    >
      {icon?.glyph ?? glyph}
    </span>
  );
}
