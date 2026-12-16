import { useRef, useState, type ReactNode } from 'react';

/** Two panes separated by a draggable splitter, side by side (horizontal) or stacked (vertical). */
export function SplitView({
  first,
  second,
  vertical,
  initialRatio = 0.5,
  minPaneSize = 120,
}: {
  first: ReactNode;
  second: ReactNode;
  vertical?: boolean;
  initialRatio?: number;
  minPaneSize?: number;
}) {
  const container = useRef<HTMLDivElement>(null);
  const [ratio, setRatio] = useState(initialRatio);

  function startDrag(event: React.PointerEvent<HTMLDivElement>) {
    event.currentTarget.setPointerCapture(event.pointerId);
    const move = (moveEvent: PointerEvent) => {
      const rect = container.current?.getBoundingClientRect();
      if (!rect) return;
      const size = vertical ? rect.height : rect.width;
      const offset = vertical ? moveEvent.clientY - rect.top : moveEvent.clientX - rect.left;
      const clamped = Math.min(size - minPaneSize, Math.max(minPaneSize, offset));
      setRatio(clamped / size);
    };
    const stop = () => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', stop);
    };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', stop);
  }

  return (
    <div ref={container} className={`split-view ${vertical ? 'vertical' : 'horizontal'}`}>
      <div className="split-pane" style={{ flexBasis: `${ratio * 100}%` }}>
        {first}
      </div>
      <div className="splitter" onPointerDown={startDrag} role="separator" />
      <div className="split-pane" style={{ flexBasis: `${(1 - ratio) * 100}%` }}>
        {second}
      </div>
    </div>
  );
}
