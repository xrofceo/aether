import { useCallback, useState, type PointerEvent } from 'react';
import { RibbonCanvas } from '../shaders';
import { useAether } from '../state/AetherContext';
import { ConnectOrb } from './ConnectOrb';
import { NodeSelectorPill } from './NodeSelectorPill';

export function CompactPane() {
  const { status, normalizedTrafficIntensity, pulseTrigger } = useAether();
  const [pointer, setPointer] = useState({ x: 0.5, y: 0.5 });

  const handlePointerMove = useCallback((e: PointerEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    const x = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    const y = Math.max(0, Math.min(1, (e.clientY - rect.top) / rect.height));
    setPointer((prev) =>
      Math.abs(prev.x - x) < 0.002 && Math.abs(prev.y - y) < 0.002
        ? prev
        : { x, y },
    );
  }, []);

  const handlePointerLeave = useCallback(() => {
    setPointer({ x: 0.5, y: 0.5 });
  }, []);

  const connectionState = status?.connectionState ?? 'disconnected';

  return (
    <section
      aria-label="Aether connection control"
      onPointerMove={handlePointerMove}
      onPointerLeave={handlePointerLeave}
      className="relative flex h-full w-[380px] shrink-0 flex-col overflow-hidden bg-[var(--bg-canvas)]"
    >
      <RibbonCanvas
        state={connectionState}
        trafficIntensity={normalizedTrafficIntensity}
        pulseTrigger={pulseTrigger}
        pointerX={pointer.x}
        pointerY={pointer.y}
        className="pointer-events-none absolute inset-0 z-0 h-full w-full"
      />

      <div className="relative z-10 flex h-full w-full flex-col justify-end">
        <div className="mb-[18px] flex w-full items-center justify-center">
          <ConnectOrb />
        </div>
        <NodeSelectorPill />
      </div>
    </section>
  );
}
