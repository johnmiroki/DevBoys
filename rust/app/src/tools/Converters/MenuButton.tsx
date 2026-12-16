import { useEffect, useRef, useState } from 'react';
import { Button, FontIcon, Glyph } from '../../kit';

export interface MenuItem {
  label: string;
  onClick: () => void;
}

/** A button that opens a list of commands, like the original DropDownButton. */
export function MenuButton({ glyph, text, items, disabled }: { glyph: string; text: string; items: MenuItem[]; disabled?: boolean }) {
  const [open, setOpen] = useState(false);
  const container = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const close = (event: PointerEvent) => {
      if (!container.current?.contains(event.target as Node)) setOpen(false);
    };
    window.addEventListener('pointerdown', close);
    return () => window.removeEventListener('pointerdown', close);
  }, [open]);

  return (
    <div ref={container} style={{ position: 'relative' }}>
      <Button glyph={glyph} disabled={disabled} onClick={() => setOpen(!open)}>
        <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
          {text}
          <FontIcon glyph={Glyph.ChevronDown} size={12} />
        </span>
      </Button>
      {open && !disabled && (
        <div
          role="menu"
          style={{
            position: 'absolute',
            right: 0,
            top: 'calc(100% + 4px)',
            zIndex: 20,
            minWidth: '100%',
            padding: 4,
            border: '1px solid var(--border)',
            borderRadius: 'var(--radius)',
            background: 'var(--surface)',
            boxShadow: '0 8px 16px rgba(0, 0, 0, 0.14)',
          }}
        >
          {items.map((item) => (
            <button
              key={item.label}
              type="button"
              role="menuitem"
              className="icon-button"
              style={{ width: '100%', justifyContent: 'flex-start', padding: '0 12px', whiteSpace: 'nowrap' }}
              onClick={() => {
                setOpen(false);
                item.onClick();
              }}
            >
              {item.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
