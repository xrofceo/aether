import { useEffect, useId, useMemo, useRef } from 'react';
import { AnimatePresence, motion, useReducedMotion } from 'framer-motion';
import { useI18n } from '../i18n';
import { AETHER_EASE_VELVET } from '../motion/presets';

export interface TrafficSample {
  ts: number;
  downBps: number;
  upBps: number;
}

export interface TrafficChartPopoverProps {
  open: boolean;
  onClose: () => void;
  samples: TrafficSample[];
}

const CHART_WIDTH = 248;
const CHART_HEIGHT = 80;
const CHART_PAD_TOP = 6;
const CHART_PAD_BOTTOM = 4;

function formatSpeed(bps: number): string {
  if (!Number.isFinite(bps) || bps <= 0) return '0 B/s';
  if (bps >= 1_000_000_000) return `${(bps / 1_000_000_000).toFixed(2)} GB/s`;
  if (bps >= 1_000_000) return `${(bps / 1_000_000).toFixed(1)} MB/s`;
  if (bps >= 1_000) return `${(bps / 1_000).toFixed(0)} KB/s`;
  return `${Math.round(bps)} B/s`;
}

function buildSmoothLinePath(points: Array<{ x: number; y: number }>): string {
  if (points.length === 0) return '';
  if (points.length === 1) {
    const p = points[0];
    return `M 0 ${p.y.toFixed(2)} L ${CHART_WIDTH} ${p.y.toFixed(2)}`;
  }

  let d = `M ${points[0].x.toFixed(2)} ${points[0].y.toFixed(2)}`;
  const minY = CHART_PAD_TOP;
  const maxY = CHART_HEIGHT - CHART_PAD_BOTTOM;

  for (let i = 0; i < points.length - 1; i += 1) {
    const p0 = points[Math.max(0, i - 1)];
    const p1 = points[i];
    const p2 = points[i + 1];
    const p3 = points[Math.min(points.length - 1, i + 2)];

    const cp1x = p1.x + (p2.x - p0.x) / 6;
    const cp1y = Math.max(minY, Math.min(maxY, p1.y + (p2.y - p0.y) / 6));
    const cp2x = p2.x - (p3.x - p1.x) / 6;
    const cp2y = Math.max(minY, Math.min(maxY, p2.y - (p3.y - p1.y) / 6));

    d += ` C ${cp1x.toFixed(2)} ${cp1y.toFixed(2)}, ${cp2x.toFixed(2)} ${cp2y.toFixed(2)}, ${p2.x.toFixed(2)} ${p2.y.toFixed(2)}`;
  }
  return d;
}

function buildAreaPath(linePath: string, firstX: number, lastX: number): string {
  if (!linePath) return '';
  const baseY = CHART_HEIGHT - CHART_PAD_BOTTOM;
  return `${linePath} L ${lastX.toFixed(2)} ${baseY.toFixed(2)} L ${firstX.toFixed(2)} ${baseY.toFixed(2)} Z`;
}

export function TrafficChartPopover({
  open,
  onClose,
  samples,
}: TrafficChartPopoverProps) {
  const { t } = useI18n();
  const prefersReducedMotion = Boolean(useReducedMotion());
  const containerRef = useRef<HTMLDivElement | null>(null);
  const gradientId = useId().replace(/:/g, '');

  useEffect(() => {
    if (!open) return;

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onClose();
      }
    };

    const handlePointerDown = (e: PointerEvent) => {
      const target = e.target as Node | null;
      if (containerRef.current && target && !containerRef.current.contains(target)) {
        onClose();
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    window.addEventListener('pointerdown', handlePointerDown, true);
    return () => {
      window.removeEventListener('keydown', handleKeyDown);
      window.removeEventListener('pointerdown', handlePointerDown, true);
    };
  }, [open, onClose]);

  const metrics = useMemo(() => {
    const safeSamples = samples.filter(
      (s) => Number.isFinite(s.downBps) && Number.isFinite(s.upBps),
    );
    const latest = safeSamples[safeSamples.length - 1] ?? { ts: 0, downBps: 0, upBps: 0 };
    const peakDown = safeSamples.reduce((max, s) => Math.max(max, s.downBps), 0);
    const peakUp = safeSamples.reduce((max, s) => Math.max(max, s.upBps), 0);
    const scaleMax = Math.max(peakDown, peakUp, 1024);

    const usableH = CHART_HEIGHT - CHART_PAD_TOP - CHART_PAD_BOTTOM;
    const toY = (val: number) => {
      const ratio = Math.max(0, Math.min(1, val / scaleMax));
      return CHART_PAD_TOP + (1 - ratio) * usableH;
    };

    const count = safeSamples.length;
    const downPoints = safeSamples.map((s, idx) => ({
      x: count <= 1 ? CHART_WIDTH : (idx / (count - 1)) * CHART_WIDTH,
      y: toY(s.downBps),
    }));
    const upPoints = safeSamples.map((s, idx) => ({
      x: count <= 1 ? CHART_WIDTH : (idx / (count - 1)) * CHART_WIDTH,
      y: toY(s.upBps),
    }));

    const downLine = buildSmoothLinePath(downPoints);
    const upLine = buildSmoothLinePath(upPoints);
    const firstX = downPoints.length <= 1 ? 0 : downPoints[0].x;
    const lastX = downPoints.length <= 1 ? CHART_WIDTH : downPoints[downPoints.length - 1].x;
    const downArea = buildAreaPath(downLine, firstX, lastX);

    return {
      hasSamples: safeSamples.length > 0,
      currentDown: latest.downBps,
      currentUp: latest.upBps,
      peakDown,
      peakUp,
      downLine,
      downArea,
      upLine,
    };
  }, [samples]);

  return (
    <AnimatePresence>
      {open ? (
        <motion.div
          ref={containerRef}
          role="dialog"
          aria-label={t.trafficChart.title}
          initial={prefersReducedMotion ? { opacity: 0 } : { opacity: 0, y: 6, scale: 0.98 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={prefersReducedMotion ? { opacity: 0 } : { opacity: 0, y: 4, scale: 0.98 }}
          transition={{ duration: 0.18, ease: AETHER_EASE_VELVET }}
          className="absolute bottom-[calc(100%+8px)] right-0 z-40 w-[276px] overflow-hidden rounded-[12px] border border-[var(--border-rim)] bg-[var(--bg-elevated)]/95 p-3 backdrop-blur-xl"
          style={{
            boxShadow:
              '0 18px 44px rgba(0, 0, 0, 0.48), inset 0 1px 0 rgba(255, 255, 255, 0.04)',
          }}
        >
          {/* Header */}
          <div className="mb-2 flex items-center justify-between">
            <span className="text-[10.5px] font-medium uppercase tracking-[0.09em] text-[var(--text-muted)]">
              {t.trafficChart.title}
            </span>
            <span className="text-[10px] text-[var(--text-dim)]">Esc</span>
          </div>

          {/* Sparkline frame */}
          <div className="relative overflow-hidden rounded-[8px] border border-[var(--border-hairline)] bg-[var(--surface-glass)]">
            <svg
              viewBox={`0 0 ${CHART_WIDTH} ${CHART_HEIGHT}`}
              className="block h-[80px] w-full"
              preserveAspectRatio="none"
              aria-hidden="true"
            >
              <defs>
                <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stopColor="var(--accent-color)" stopOpacity="0.22" />
                  <stop offset="100%" stopColor="var(--accent-color)" stopOpacity="0" />
                </linearGradient>
              </defs>

              {/* Subtle hairline grid */}
              <line
                x1="0"
                y1={CHART_HEIGHT * 0.33}
                x2={CHART_WIDTH}
                y2={CHART_HEIGHT * 0.33}
                stroke="var(--border-hairline)"
                strokeWidth="0.75"
              />
              <line
                x1="0"
                y1={CHART_HEIGHT * 0.66}
                x2={CHART_WIDTH}
                y2={CHART_HEIGHT * 0.66}
                stroke="var(--border-hairline)"
                strokeWidth="0.75"
              />

              {metrics.hasSamples ? (
                <>
                  <path d={metrics.downArea} fill={`url(#${gradientId})`} />
                  <path
                    d={metrics.upLine}
                    fill="none"
                    stroke="var(--text-muted)"
                    strokeWidth="1.25"
                    strokeDasharray="3 3"
                    strokeLinecap="round"
                    vectorEffect="non-scaling-stroke"
                  />
                  <path
                    d={metrics.downLine}
                    fill="none"
                    stroke="var(--accent-color)"
                    strokeWidth="1.6"
                    strokeLinecap="round"
                    vectorEffect="non-scaling-stroke"
                  />
                </>
              ) : (
                <line
                  x1="0"
                  y1={CHART_HEIGHT - CHART_PAD_BOTTOM}
                  x2={CHART_WIDTH}
                  y2={CHART_HEIGHT - CHART_PAD_BOTTOM}
                  stroke="var(--border-rim)"
                  strokeWidth="1"
                  strokeDasharray="2 3"
                />
              )}
            </svg>

            {!metrics.hasSamples ? (
              <div className="pointer-events-none absolute inset-0 flex items-center justify-center text-[11px] text-[var(--text-muted)]">
                {t.trafficChart.noSamples}
              </div>
            ) : null}
          </div>

          {/* Readouts */}
          <div className="mt-2.5 grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-0.5">
              <div className="flex items-center gap-1.5 text-[10.5px] text-[var(--text-muted)]">
                <span
                  aria-hidden="true"
                  className="inline-block h-[2px] w-2.5 rounded-full bg-[var(--accent-color)]"
                />
                <span>{t.trafficChart.download}</span>
              </div>
              <span className="tabular-nums text-[12.5px] font-medium text-[var(--text-primary)]">
                {formatSpeed(metrics.currentDown)}
              </span>
              <span className="tabular-nums text-[10px] text-[var(--text-dim)]">
                {t.trafficChart.peak} {formatSpeed(metrics.peakDown)}
              </span>
            </div>

            <div className="flex flex-col gap-0.5">
              <div className="flex items-center gap-1.5 text-[10.5px] text-[var(--text-muted)]">
                <span
                  aria-hidden="true"
                  className="inline-block h-0 w-2.5 border-t border-dashed border-[var(--text-muted)]"
                />
                <span>{t.trafficChart.upload}</span>
              </div>
              <span className="tabular-nums text-[12.5px] font-medium text-[var(--text-secondary)]">
                {formatSpeed(metrics.currentUp)}
              </span>
              <span className="tabular-nums text-[10px] text-[var(--text-dim)]">
                {t.trafficChart.peak} {formatSpeed(metrics.peakUp)}
              </span>
            </div>
          </div>
        </motion.div>
      ) : null}
    </AnimatePresence>
  );
}
