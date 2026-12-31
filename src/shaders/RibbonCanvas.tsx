import { useMemo, useRef } from 'react';
import { hexToRgb01, useTheme } from '../state/ThemeContext';
import {
  useRibbonShader,
  type RibbonConnectionState,
} from './useRibbonShader';

export interface RibbonCanvasProps {
  state?: RibbonConnectionState;
  trafficIntensity?: number;
  pulseTrigger?: number;
  pointerX?: number;
  pointerY?: number;
  pointerRef?: React.RefObject<{ x: number; y: number }>;
  className?: string;
}

function RibbonShaderSurface({
  state = 'disconnected',
  trafficIntensity = 0,
  pulseTrigger = 0,
  pointerX = 0.5,
  pointerY = 0.5,
  pointerRef,
  className = '',
}: RibbonCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const { settings, effectiveBgHex, isLightTheme, heroShaderMode } = useTheme();

  const tintColor = useMemo(
    () => hexToRgb01(settings.ribbonColor),
    [settings.ribbonColor],
  );
  const bgColor = useMemo(
    () => hexToRgb01(effectiveBgHex),
    [effectiveBgHex],
  );

  const isTransparent = settings.backdrop !== 'none';

  const { isFallback } = useRibbonShader(canvasRef, {
    state,
    trafficIntensity,
    pulseTrigger,
    pointerX,
    pointerY,
    pointerRef,
    heroMode: Math.max(0, heroShaderMode),
    tintColor,
    tintStrength: settings.ribbonTintStrength,
    brightness: settings.ribbonBrightness,
    speed: settings.ribbonSpeed,
    bgColor,
    isLight: isLightTheme,
    transparent: isTransparent,
  });

  if (isFallback) {
    const isConnected = state === 'connected';
    const isConnecting = state === 'connecting';
    const opacity = isConnected ? 0.72 : isConnecting ? 0.55 : 0.35;

    return (
      <div
        aria-hidden="true"
        className={`pointer-events-none absolute inset-0 overflow-hidden ${isTransparent ? '' : 'bg-[var(--bg-canvas)]'} ${className}`}
      >
        <svg
          viewBox="0 0 380 580"
          fill="none"
          className="h-full w-full"
          preserveAspectRatio="xMidYMid slice"
          style={{ opacity }}
        >
          <defs>
            <linearGradient id="aether-fallback-edge" x1="0%" y1="70%" x2="100%" y2="5%">
              <stop offset="0%" stopColor={settings.ribbonColor} stopOpacity="0.12" />
              <stop offset="42%" stopColor="#F5F7FA" stopOpacity="0.72" />
              <stop offset="72%" stopColor={settings.ribbonColor} stopOpacity="0.45" />
              <stop offset="100%" stopColor="#F5F7FA" stopOpacity="0.18" />
            </linearGradient>
          </defs>
          <path
            d="M -24 300 C 48 210, 128 310, 212 280 C 266 260, 152 178, 224 128 C 282 88, 336 168, 404 62"
            stroke="url(#aether-fallback-edge)"
            strokeWidth="1.5"
            strokeLinecap="round"
          />
          <path
            d="M -20 332 C 56 238, 148 334, 226 296 C 282 268, 174 198, 240 150 C 294 110, 344 184, 408 86"
            stroke="url(#aether-fallback-edge)"
            strokeWidth="1"
            strokeOpacity="0.52"
            strokeLinecap="round"
          />
        </svg>
      </div>
    );
  }

  return (
    <canvas
      ref={canvasRef}
      aria-hidden="true"
      className={`pointer-events-none block h-full w-full ${className}`}
    />
  );
}

export function RibbonCanvas(props: RibbonCanvasProps) {
  const { settings } = useTheme();

  // Unmount WebGL completely when user chooses "Minimal Off" -> 0% GPU
  if (settings.heroVisual === 'none') {
    return null;
  }

  return <RibbonShaderSurface {...props} />;
}
