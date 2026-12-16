import { useEffect, useRef, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { readText } from '@tauri-apps/plugin-clipboard-manager';
import { detect, type DetectedTool } from '../api';

/**
 * Re-runs smart detection on the clipboard text each time the window gains focus, as DevToys does
 * when its window is activated. Unchanged clipboard content is not detected twice.
 */
export function useSmartDetection(enabled: boolean, onNewDetection: (detected: DetectedTool[]) => void): DetectedTool[] {
  const [detected, setDetected] = useState<DetectedTool[]>([]);
  const lastText = useRef<string | null>(null);
  const callback = useRef(onNewDetection);
  callback.current = onNewDetection;

  useEffect(() => {
    if (!enabled) {
      setDetected([]);
      lastText.current = null;
      return;
    }
    let disposed = false;
    const run = async () => {
      const text = await readText().catch(() => '');
      if (disposed || text === lastText.current) return;
      lastText.current = text;
      const result = text ? await detect(text).catch(() => []) : [];
      if (disposed) return;
      setDetected(result);
      callback.current(result);
    };
    void run();
    const unlisten = getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (focused) void run();
    });
    return () => {
      disposed = true;
      void unlisten.then((stop) => stop());
    };
  }, [enabled]);

  return detected;
}
