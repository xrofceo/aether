import { useCallback, useRef, type PointerEvent } from 'react';
import { RibbonCanvas } from '../shaders';
import { androidHaptic, isAndroidEnv } from '../lib/windowBridge';
import { useAether } from '../state/AetherContext';
import { ConnectOrb } from './ConnectOrb';
import { ConnectedAppsFlowOverlay } from './ConnectedAppsFlowOverlay';
import { NodeSelectorPill } from './NodeSelectorPill';

export interface CompactPaneProps {
  onSelectNodePill?: () => void;
  onOpenFlow?: () => void;
}

export function CompactPane({
  onSelectNodePill,
  onOpenFlow,
}: CompactPaneProps = {}) {
  const { status, normalizedTrafficIntensity, pulseTrigger } = useAether();
  const pointerRef = useRef({ x: 0.5, y: 0.5 });
  const android = isAndroidEnv();

  const handlePointerMove = useCallback((e: PointerEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    pointerRef.current.x = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    pointerRef.current.y = Math.max(0, Math.min(1, (e.clientY - rect.top) / rect.height));
  }, []);

  const handlePointerLeave = useCallback(() => {
    pointerRef.current.x = 0.5;
    pointerRef.current.y = 0.5;
  }, []);

  const connectionState = status?.connectionState ?? 'disconnected';

  return (
    <section
      aria-label="Aether connection control"
      onPointerMove={handlePointerMove}
      onPointerLeave={handlePointerLeave}
      onPointerDown={() => {
        if (android) androidHaptic();
      }}
      className={`relative flex h-full shrink-0 flex-col overflow-hidden bg-[var(--bg-canvas)] ${
        android ? 'w-full' : 'w-[380px] min-[1180px]:w-[clamp(380px,31vw,468px)]'
      }`}
    >
      <RibbonCanvas
        state={connectionState}
        trafficIntensity={normalizedTrafficIntensity}
        pulseTrigger={pulseTrigger}
        pointerRef={pointerRef}
        className="pointer-events-none absolute inset-0 z-0 h-full w-full"
      />

      <ConnectedAppsFlowOverlay onOpenFlow={onOpenFlow} />

      <div className="relative z-10 flex h-full w-full flex-col justify-end">
        <div
          className={`flex w-full items-center justify-center ${
            android ? 'mb-8' : 'mb-[18px] min-[760px]:mb-[36px]'
          }`}
        >
          <ConnectOrb />
        </div>
        <NodeSelectorPill onSelectOverride={onSelectNodePill} />
      </div>
    </section>
  );
}
