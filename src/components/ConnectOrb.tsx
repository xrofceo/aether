import { useCallback, useRef, type PointerEvent } from 'react';
import {
  AnimatePresence,
  motion,
  useMotionValue,
  useReducedMotion,
  useSpring,
  useTransform,
} from 'framer-motion';
import { AETHER_EASE_VELVET, AETHER_SPRING } from '../motion/presets';
import { formatUptime, useAether } from '../state/AetherContext';
import { useTheme } from '../state/ThemeContext';

function RollingUptime({
  value,
  reducedMotion,
}: {
  value: string;
  reducedMotion: boolean;
}) {
  if (reducedMotion) {
    return (
      <span className="tabular-nums text-[11.5px] leading-none tracking-[0.06em] text-[#8A8A94]">
        {value}
      </span>
    );
  }

  return (
    <span
      aria-label={value}
      className="tabular-nums inline-flex items-center text-[11.5px] leading-none tracking-[0.06em] text-[#8A8A94]"
    >
      {value.split('').map((char, index) => {
        if (char === ':') {
          return (
            <span key={`sep-${index}`} className="inline-block px-[0.5px]">
              :
            </span>
          );
        }
        return (
          <span
            key={`slot-${index}`}
            className="relative inline-flex h-[13px] w-[7.5px] items-center justify-center overflow-hidden"
          >
            <AnimatePresence mode="popLayout" initial={false}>
              <motion.span
                key={`${index}-${char}`}
                initial={{ y: 7, opacity: 0 }}
                animate={{ y: 0, opacity: 1 }}
                exit={{ y: -7, opacity: 0 }}
                transition={{ duration: 0.22, ease: AETHER_EASE_VELVET }}
                className="inline-block"
              >
                {char}
              </motion.span>
            </AnimatePresence>
          </span>
        );
      })}
    </span>
  );
}

const STATE_LABEL = {
  disconnected: 'Disconnected',
  connecting: 'Connecting',
  connected: 'Connected',
  disconnecting: 'Disconnecting',
} as const;

export function ConnectOrb() {
  const { status, liveStats, toggleConnection } = useAether();
  const { settings: themeSettings, isLightTheme } = useTheme();
  const prefersReducedMotion = Boolean(useReducedMotion());
  const buttonRef = useRef<HTMLButtonElement | null>(null);
  const orbStyle = themeSettings.orbStyle;

  const connectionState = status?.connectionState ?? 'disconnected';
  const isConnected = connectionState === 'connected';
  const isConnecting = connectionState === 'connecting';
  const isDisconnecting = connectionState === 'disconnecting';
  const isBusy = isConnecting || isDisconnecting;

  const rawX = useMotionValue(0);
  const rawY = useMotionValue(0);
  const springX = useSpring(rawX, { stiffness: 260, damping: 24 });
  const springY = useSpring(rawY, { stiffness: 260, damping: 24 });
  const haloX = useTransform(springX, (v) => v * 0.45);
  const haloY = useTransform(springY, (v) => v * 0.45);

  const handlePointerMove = useCallback(
    (e: PointerEvent<HTMLButtonElement>) => {
      if (prefersReducedMotion || !buttonRef.current) return;
      const rect = buttonRef.current.getBoundingClientRect();
      const relX = (e.clientX - (rect.left + rect.width / 2)) / (rect.width / 2);
      const relY = (e.clientY - (rect.top + rect.height / 2)) / (rect.height / 2);
      const clamp = (n: number) => Math.max(-5, Math.min(5, n * 5));
      rawX.set(clamp(relX));
      rawY.set(clamp(relY));
    },
    [prefersReducedMotion, rawX, rawY],
  );

  const handlePointerLeave = useCallback(() => {
    rawX.set(0);
    rawY.set(0);
  }, [rawX, rawY]);

  const outerRimGradient = isLightTheme
    ? isConnected || isConnecting
      ? 'linear-gradient(172deg, rgba(18,22,34,0.58) 0%, rgba(18,22,34,0.22) 30%, rgba(18,22,34,0.08) 60%, rgba(18,22,34,0.20) 100%)'
      : 'linear-gradient(172deg, rgba(18,22,34,0.24) 0%, rgba(18,22,34,0.10) 40%, rgba(18,22,34,0.05) 70%, rgba(18,22,34,0.12) 100%)'
    : isConnected || isConnecting
      ? 'linear-gradient(172deg, color-mix(in srgb, var(--accent-color) 82%, white) 0%, rgba(255,255,255,0.28) 24%, rgba(255,255,255,0.09) 52%, rgba(255,255,255,0.16) 78%, rgba(255,255,255,0.32) 100%)'
      : 'linear-gradient(172deg, rgba(255,255,255,0.30) 0%, rgba(255,255,255,0.11) 28%, rgba(255,255,255,0.05) 55%, rgba(255,255,255,0.09) 82%, rgba(255,255,255,0.16) 100%)';

  const innerDiscBackground =
    orbStyle === 'minimal'
      ? isLightTheme
        ? 'rgba(255,255,255,0.36)'
        : 'rgba(6,6,8,0.28)'
      : orbStyle === 'matte'
        ? isLightTheme
          ? 'linear-gradient(180deg, rgba(255,255,255,0.92) 0%, rgba(235,238,244,0.96) 100%)'
          : 'linear-gradient(180deg, rgba(22,23,29,0.96) 0%, rgba(11,11,15,0.98) 100%)'
        : isLightTheme
          ? isConnected || isConnecting
            ? 'radial-gradient(circle at 50% 90%, rgba(255,255,255,0.88) 0%, rgba(242,244,249,0.80) 68%, rgba(226,230,238,0.92) 100%)'
            : 'radial-gradient(circle at 50% 90%, rgba(255,255,255,0.75) 0%, rgba(240,242,247,0.72) 68%, rgba(230,233,240,0.86) 100%)'
          : isConnected || isConnecting
            ? 'radial-gradient(circle at 50% 92%, rgba(255,255,255,0.11) 0%, rgba(255,255,255,0.035) 36%, rgba(16,17,22,0.82) 72%, rgba(7,7,10,0.92) 100%)'
            : 'radial-gradient(circle at 50% 90%, rgba(255,255,255,0.045) 0%, rgba(14,14,18,0.86) 55%, rgba(6,6,8,0.94) 100%)';

  const haloAnimate = prefersReducedMotion
    ? { opacity: isConnected ? 0.85 : isConnecting ? 0.7 : 0.35, scale: 1 }
    : isConnected
      ? { opacity: [0.65, 1, 0.65], scale: [1, 1.025, 1] }
      : isConnecting
        ? { opacity: [0.55, 1, 0.55], scale: [0.99, 1.03, 0.99] }
        : { opacity: 0.38, scale: 1 };

  const haloTransition = prefersReducedMotion
    ? { duration: 0.25 }
    : isConnected
      ? { duration: 4.8, repeat: Infinity, ease: 'easeInOut' as const }
      : isConnecting
        ? { duration: 2.0, repeat: Infinity, ease: 'easeInOut' as const }
        : { duration: 0.45, ease: AETHER_EASE_VELVET };

  const subLabel = isConnecting
    ? 'Handshaking'
    : isDisconnecting
      ? 'Closing'
      : 'Standby';

  const uptimeText = formatUptime(liveStats?.uptimeSeconds ?? 0);

  return (
    <div className="relative flex h-[160px] w-[160px] items-center justify-center">
      {/* Layer 1: Ambient Halo */}
      {orbStyle !== 'minimal' && (
        <motion.div
          aria-hidden="true"
          style={{ x: haloX, y: haloY }}
          animate={haloAnimate}
          transition={haloTransition}
          className="pointer-events-none absolute h-[160px] w-[160px] rounded-full"
        >
          <div
            className="h-full w-full rounded-full"
            style={{
              background: isLightTheme
                ? isConnected || isConnecting
                  ? 'radial-gradient(circle, rgba(18,22,34,0.12) 0%, rgba(18,22,34,0.035) 45%, rgba(243,244,247,0) 72%)'
                  : 'radial-gradient(circle, rgba(18,22,34,0.05) 0%, rgba(243,244,247,0) 72%)'
                : isConnected || isConnecting
                  ? 'radial-gradient(circle, color-mix(in srgb, var(--accent-color) 16%, transparent) 0%, rgba(255,255,255,0.045) 42%, transparent 72%)'
                  : 'radial-gradient(circle, rgba(255,255,255,0.05) 0%, rgba(255,255,255,0.014) 45%, transparent 72%)',
            }}
          />
        </motion.div>
      )}

      <motion.button
        ref={buttonRef}
        type="button"
        onClick={() => void toggleConnection()}
        onPointerMove={handlePointerMove}
        onPointerLeave={handlePointerLeave}
        aria-pressed={isConnected}
        aria-label={isConnected ? 'Disconnect VPN' : 'Connect VPN'}
        aria-busy={isBusy}
        style={{ x: springX, y: springY }}
        whileTap={prefersReducedMotion ? undefined : { scale: 0.96 }}
        transition={AETHER_SPRING}
        className="group relative flex h-[124px] w-[124px] items-center justify-center rounded-full focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-white/40"
      >
        {/* Layer 2: Outer Specular Rim */}
        <span
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 rounded-full transition-opacity duration-500"
          style={{
            padding: '1.25px',
            background: outerRimGradient,
            WebkitMask:
              'linear-gradient(#fff 0 0) content-box, linear-gradient(#fff 0 0)',
            WebkitMaskComposite: 'xor',
            mask: 'linear-gradient(#fff 0 0) content-box, linear-gradient(#fff 0 0)',
            maskComposite: 'exclude',
          }}
        />

        {/* Connecting: Delicate rotating 1px conic specular shimmer arc */}
        <AnimatePresence>
          {isConnecting && !prefersReducedMotion ? (
            <motion.span
              aria-hidden="true"
              initial={{ opacity: 0 }}
              animate={{ opacity: 1, rotate: 360 }}
              exit={{ opacity: 0 }}
              transition={{
                opacity: { duration: 0.25 },
                rotate: { duration: 1.6, repeat: Infinity, ease: 'linear' },
              }}
              className="pointer-events-none absolute inset-0 rounded-full"
              style={{
                padding: '1px',
                background:
                  'conic-gradient(from 0deg, rgba(255,255,255,0) 0deg, rgba(255,255,255,0) 210deg, rgba(245,247,250,0.82) 320deg, rgba(191,230,242,0.5) 345deg, rgba(255,255,255,0) 360deg)',
                WebkitMask:
                  'linear-gradient(#fff 0 0) content-box, linear-gradient(#fff 0 0)',
                WebkitMaskComposite: 'xor',
                mask: 'linear-gradient(#fff 0 0) content-box, linear-gradient(#fff 0 0)',
                maskComposite: 'exclude',
              }}
            />
          ) : null}
        </AnimatePresence>

        {/* Layer 3: Recessed Channel */}
        {orbStyle === 'frosted' && (
          <span
            aria-hidden="true"
            className="pointer-events-none absolute inset-[1px] rounded-full bg-[var(--bg-canvas)]/60"
          />
        )}

        {/* Layer 4: Inner Disc */}
        <span
          className={`relative flex h-[108px] w-[108px] flex-col items-center justify-center rounded-full ${
            orbStyle === 'frosted' ? 'backdrop-blur-[18px]' : ''
          } transition-all duration-300 border ${
            orbStyle === 'minimal'
              ? isConnected || isConnecting
                ? 'border-[var(--border-rim-bright)]'
                : 'border-[var(--border-rim)] group-hover:border-[var(--border-rim-bright)]'
              : isConnected || isConnecting
                ? 'border-[var(--border-rim-bright)]'
                : 'border-[var(--border-hairline)] group-hover:border-[var(--border-rim)]'
          }`}
          style={{
            background: innerDiscBackground,
            boxShadow:
              orbStyle === 'minimal'
                ? 'none'
                : isLightTheme
                  ? isConnected || isConnecting
                    ? '0 8px 24px rgba(15,18,28,0.10), inset 0 1px 0 rgba(255,255,255,0.9)'
                    : '0 4px 14px rgba(15,18,28,0.06), inset 0 1px 0 rgba(255,255,255,0.8)'
                  : isConnected || isConnecting
                    ? 'inset 0 1px 0 rgba(255,255,255,0.22), inset 0 -1px 0 rgba(255,255,255,0.09), 0 0 24px rgba(255,255,255,0.04)'
                    : 'inset 0 1px 0 rgba(255,255,255,0.09)',
          }}
        >
          {/* Layer 5: Content */}
          <span
            aria-live="polite"
            className="flex flex-col items-center justify-center"
          >
            <AnimatePresence mode="wait" initial={false}>
              <motion.span
                key={connectionState}
                initial={
                  prefersReducedMotion
                    ? { opacity: 0 }
                    : { opacity: 0, y: 4, filter: 'blur(2px)' }
                }
                animate={
                  prefersReducedMotion
                    ? { opacity: 1 }
                    : { opacity: 1, y: 0, filter: 'blur(0px)' }
                }
                exit={
                  prefersReducedMotion
                    ? { opacity: 0 }
                    : { opacity: 0, y: -4, filter: 'blur(2px)' }
                }
                transition={{ duration: 0.22, ease: AETHER_EASE_VELVET }}
                className={`text-[16.5px] font-normal leading-tight tracking-[-0.015em] transition-colors ${
                  isConnected || isConnecting
                    ? 'text-[var(--text-primary)]'
                    : 'text-[var(--text-secondary)] group-hover:text-[var(--text-primary)]'
                }`}
              >
                {STATE_LABEL[connectionState]}
              </motion.span>
            </AnimatePresence>

            <span className="mt-1.5 flex h-[14px] items-center justify-center">
              <AnimatePresence mode="wait" initial={false}>
                {isConnected ? (
                  <motion.span
                    key="uptime"
                    initial={{ opacity: 0, y: 3 }}
                    animate={{ opacity: 1, y: 0 }}
                    exit={{ opacity: 0, y: -3 }}
                    transition={{ duration: 0.2, ease: AETHER_EASE_VELVET }}
                    className="flex items-center"
                  >
                    <RollingUptime
                      value={uptimeText}
                      reducedMotion={prefersReducedMotion}
                    />
                  </motion.span>
                ) : (
                  <motion.span
                    key={subLabel}
                    initial={{ opacity: 0, y: 3 }}
                    animate={{ opacity: 1, y: 0 }}
                    exit={{ opacity: 0, y: -3 }}
                    transition={{ duration: 0.2, ease: AETHER_EASE_VELVET }}
                    className="text-[10.5px] leading-none tracking-[0.04em] text-[#5C5C66]"
                  >
                    {subLabel}
                  </motion.span>
                )}
              </AnimatePresence>
            </span>
          </span>
        </span>
      </motion.button>
    </div>
  );
}
