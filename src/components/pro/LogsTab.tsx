import { useEffect, useMemo, useRef, useState } from 'react';
import { useAether } from '../../state/AetherContext';
import type { LogEntry, LogLevel } from '../../api/throneAdapter';

type LogFilter = 'all' | 'info' | 'warn' | 'error';

const FILTERS: { id: LogFilter; label: string }[] = [
  { id: 'all', label: 'ALL' },
  { id: 'info', label: 'INFO' },
  { id: 'warn', label: 'WARN' },
  { id: 'error', label: 'ERR' },
];

function formatTime(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso.slice(11, 19) || '00:00:00';
  return [date.getHours(), date.getMinutes(), date.getSeconds()]
    .map((n) => String(n).padStart(2, '0'))
    .join(':');
}

function getLevelMeta(level: LogLevel): { label: string; color: string } {
  switch (level) {
    case 'warn':
      return { label: 'WARN', color: 'text-[#C49B5F]' };
    case 'error':
      return { label: 'ERR', color: 'text-[#C06C6C]' };
    case 'debug':
      return { label: 'DBG', color: 'text-[#5A5A64]' };
    default:
      return { label: 'INFO', color: 'text-[#7A7A84]' };
  }
}

export function LogsTab() {
  const { logs, notify } = useAether();
  const [filter, setFilter] = useState<LogFilter>('all');
  const [paused, setPaused] = useState(false);
  const [frozenLogs, setFrozenLogs] = useState<LogEntry[]>([]);
  const [copied, setCopied] = useState(false);
  const endRef = useRef<HTMLDivElement>(null);

  const visibleSource = paused ? frozenLogs : logs;

  const filteredLogs = useMemo(() => {
    if (filter === 'all') return visibleSource;
    return visibleSource.filter((entry) => entry.level === filter);
  }, [filter, visibleSource]);

  useEffect(() => {
    if (!paused) {
      endRef.current?.scrollIntoView({ block: 'end' });
    }
  }, [filteredLogs.length, paused]);

  const handleTogglePause = () => {
    if (!paused) {
      setFrozenLogs(logs);
      setPaused(true);
    } else {
      setPaused(false);
    }
  };

  const handleCopy = async () => {
    const text = filteredLogs
      .map((entry) => {
        const meta = getLevelMeta(entry.level);
        return `${formatTime(entry.timestamp)}  ${meta.label.padEnd(4)}  ${entry.source}  ${entry.message}`;
      })
      .join('\n');
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      notify('Logs copied');
      window.setTimeout(() => setCopied(false), 1600);
    } catch {
      notify('Clipboard unavailable');
    }
  };

  return (
    <div className="flex flex-col flex-1 min-h-full">
      {/* Minimal top filter strip */}
      <div className="flex items-center justify-between pb-3 mb-2 border-b border-white/[0.04] shrink-0">
        <div className="flex items-center gap-4">
          {FILTERS.map((item) => {
            const isActive = filter === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setFilter(item.id)}
                className={`text-[10.5px] font-medium tracking-[0.08em] transition-colors ${
                  isActive
                    ? 'text-[#F4F4F6]'
                    : 'text-[#6E6E78] hover:text-[#B8B8C2]'
                }`}
              >
                {item.label}
              </button>
            );
          })}
        </div>

        <div className="flex items-center gap-4 text-[11.5px]">
          <button
            type="button"
            onClick={handleTogglePause}
            className="text-[#7E7E8A] hover:text-[#F4F4F6] transition-colors"
          >
            {paused ? 'Resume' : 'Pause'}
          </button>
          <button
            type="button"
            disabled={filteredLogs.length === 0}
            onClick={() => void handleCopy()}
            className="text-[#7E7E8A] hover:text-[#F4F4F6] disabled:text-[#4E4E58] transition-colors"
          >
            {copied ? 'Copied' : 'Copy'}
          </button>
        </div>
      </div>

      {/* Borderless monospace log stream */}
      {filteredLogs.length === 0 ? (
        <div className="flex-1 flex items-center justify-center py-14">
          <p className="text-[12.5px] text-[#6E6E78]">
            {logs.length === 0 ? 'No log entries.' : 'No matching log entries.'}
          </p>
        </div>
      ) : (
        <div className="flex flex-col font-mono text-[11px] leading-[1.65] selectable pb-2">
          {filteredLogs.map((entry) => {
            const meta = getLevelMeta(entry.level);
            return (
              <div
                key={entry.id}
                className="flex items-baseline gap-3 py-[1.5px] hover:bg-white/[0.02] px-1 -mx-1 rounded-[4px]"
              >
                <span className="tabular-nums text-[#5A5A64] shrink-0">
                  {formatTime(entry.timestamp)}
                </span>
                <span className={`w-[32px] shrink-0 ${meta.color}`}>
                  {meta.label}
                </span>
                <span className="w-[72px] shrink-0 truncate text-[#666670]">
                  {entry.source}
                </span>
                <span className="flex-1 min-w-0 break-words text-[#C4C4CE] selectable">
                  {entry.message}
                </span>
              </div>
            );
          })}
          <div ref={endRef} />
        </div>
      )}
    </div>
  );
}
