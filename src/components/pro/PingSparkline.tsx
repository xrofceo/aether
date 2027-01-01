import { memo, useMemo } from 'react';
import { useI18n } from '../../i18n';

export interface PingStats {
  min: number | null;
  avg: number | null;
  max: number | null;
  jitter: number | null;
  lossPct: number;
  latest: number | null;
  count: number;
  validCount: number;
}

/**
 * Computes basic latency statistics from a chronological series of ping samples.
 * Values `<= 0` (or non-finite) represent timeouts / packet loss.
 */
export function computeJitterAndLoss(samples: number[]): PingStats {
  if (samples.length === 0) {
    return {
      min: null,
      avg: null,
      max: null,
      jitter: null,
      lossPct: 0,
      latest: null,
      count: 0,
      validCount: 0,
    };
  }

  const valid = samples.filter((v) => Number.isFinite(v) && v > 0);
  const lossCount = samples.length - valid.length;
  const lossPct = Math.round((lossCount / samples.length) * 100);
  const latest = samples[samples.length - 1] ?? null;

  if (valid.length === 0) {
    return {
      min: null,
      avg: null,
      max: null,
      jitter: null,
      lossPct,
      latest,
      count: samples.length,
      validCount: 0,
    };
  }

  let min = valid[0];
  let max = valid[0];
  let sum = 0;
  for (let i = 0; i < valid.length; i += 1) {
    const v = valid[i];
    if (v < min) min = v;
    if (v > max) max = v;
    sum += v;
  }
  const avg = Math.round(sum / valid.length);

  let jitter: number | null = null;
  if (valid.length >= 2) {
    let diffSum = 0;
    for (let i = 1; i < valid.length; i += 1) {
      diffSum += Math.abs(valid[i] - valid[i - 1]);
    }
    jitter = Math.round(diffSum / (valid.length - 1));
  }

  return {
    min: Math.round(min),
    avg,
    max: Math.round(max),
    jitter,
    lossPct,
    latest,
    count: samples.length,
    validCount: valid.length,
  };
}

function getSparkColor(latest: number | null): string {
  if (latest === null || !Number.isFinite(latest) || latest <= 0) {
    return '#C06C6C';
  }
  if (latest < 100) return '#4EA885';
  if (latest <= 220) return '#C49B5F';
  return '#C06C6C';
}

export interface PingSparklineProps {
  samples: number[];
  width?: number;
  height?: number;
  className?: string;
}

export const PingSparkline = memo(function PingSparkline({
  samples,
  width = 44,
  height = 14,
  className = '',
}: PingSparklineProps) {
  const { locale } = useI18n();
  const isRu = locale === 'ru';

  const stats = useMemo(() => computeJitterAndLoss(samples), [samples]);

  const geometry = useMemo(() => {
    const n = samples.length;
    if (n < 2) return null;

    const padX = 2;
    const padY = 2.25;
    const innerW = Math.max(1, width - padX * 2);
    const innerH = Math.max(1, height - padY * 2);

    const minVal = stats.min ?? 0;
    const maxVal = stats.max ?? 100;
    const span = Math.max(12, maxVal - minVal);

    const segments: string[] = [];
    let currentSegment: string[] = [];
    const lossDots: Array<{ x: number; y: number }> = [];
    let lastPoint: { x: number; y: number; isLoss: boolean } | null = null;

    for (let i = 0; i < n; i += 1) {
      const value = samples[i];
      const x = padX + (i / (n - 1)) * innerW;

      if (!Number.isFinite(value) || value <= 0) {
        const y = height - padY;
        lossDots.push({ x, y });
        if (currentSegment.length > 0) {
          segments.push(currentSegment.join(' '));
          currentSegment = [];
        }
        lastPoint = { x, y, isLoss: true };
      } else {
        const normalized = stats.validCount === 1 ? 0.5 : (value - minVal) / span;
        const y = padY + (1 - normalized) * innerH;
        currentSegment.push(`${x.toFixed(1)},${y.toFixed(1)}`);
        lastPoint = { x, y, isLoss: false };
      }
    }

    if (currentSegment.length > 0) {
      segments.push(currentSegment.join(' '));
    }

    return { segments, lossDots, lastPoint };
  }, [height, samples, stats.max, stats.min, stats.validCount, width]);

  if (!geometry) return null;

  const strokeColor = getSparkColor(stats.latest);
  const unit = isRu ? 'мс' : 'ms';
  const tooltip = isRu
    ? `мин ${stats.min ?? '—'}${unit} · сред ${stats.avg ?? '—'}${unit} · джиттер ${stats.jitter ?? '—'}${unit} · потери ${stats.lossPct}%`
    : `min ${stats.min ?? '—'}${unit} · avg ${stats.avg ?? '—'}${unit} · jitter ${stats.jitter ?? '—'}${unit} · loss ${stats.lossPct}%`;

  return (
    <svg
      width={width}
      height={height}
      viewBox={`0 0 ${width} ${height}`}
      role="img"
      aria-label={tooltip}
      className={`shrink-0 overflow-visible ${className}`}
    >
      <title>{tooltip}</title>
      {geometry.segments.map((points, idx) => (
        <polyline
          key={idx}
          fill="none"
          points={points}
          stroke={strokeColor}
          strokeOpacity={0.72}
          strokeWidth={1.1}
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      ))}
      {geometry.lossDots.map((dot, idx) => (
        <circle
          key={`loss-${idx}`}
          cx={dot.x}
          cy={dot.y}
          r={1}
          fill="#C06C6C"
          fillOpacity={0.85}
        />
      ))}
      {geometry.lastPoint && (
        <circle
          cx={geometry.lastPoint.x}
          cy={geometry.lastPoint.y}
          r={1.55}
          fill={geometry.lastPoint.isLoss ? '#C06C6C' : strokeColor}
          fillOpacity={0.95}
        />
      )}
    </svg>
  );
});
