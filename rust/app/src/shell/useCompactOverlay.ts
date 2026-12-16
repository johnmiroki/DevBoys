import { useState } from 'react';
import { getCurrentWindow, LogicalSize } from '@tauri-apps/api/window';

/** "Keep on top" mode: a small always-on-top window showing only the current tool. */
export function useCompactOverlay(): [boolean, () => Promise<void>] {
  const [active, setActive] = useState(false);
  const [previousSize, setPreviousSize] = useState<LogicalSize | null>(null);

  async function toggle() {
    const window = getCurrentWindow();
    if (!active) {
      const factor = await window.scaleFactor();
      setPreviousSize((await window.innerSize()).toLogical(factor));
      await window.setAlwaysOnTop(true);
      await window.setSize(new LogicalSize(420, 560));
      setActive(true);
    } else {
      await window.setAlwaysOnTop(false);
      if (previousSize) await window.setSize(previousSize);
      setActive(false);
    }
  }

  return [active, toggle];
}
