import { useEffect, useMemo, useRef, useState } from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import { Search } from 'lucide-react';
import {
  MODAL_BACKDROP_VARIANTS,
  MODAL_PANEL_VARIANTS,
} from '../motion/presets';
import { getLatencyDotColor, useAether } from '../state/AetherContext';

interface PaletteItem {
  id: string;
  section: 'Actions' | 'Nodes';
  label: string;
  meta?: string;
  hint?: string;
  dotColor?: string;
  active?: boolean;
  keywords: string;
  onSelect: () => void;
}

export function CommandPalette() {
  const {
    commandPaletteOpen,
    setCommandPaletteOpen,
    profiles,
    activeProfile,
    status,
    windowMode,
    toggleConnection,
    runLatencyTest,
    selectOptimalAndConnect,
    setModes,
    toggleWindowMode,
    setWindowMode,
    setActiveTab,
    selectProfile,
  } = useAether();

  const [query, setQuery] = useState('');
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const itemRefs = useRef<(HTMLButtonElement | null)[]>([]);

  const isConnected = status?.connectionState === 'connected';
  const tunEnabled = Boolean(status?.modes.tunEnabled);
  const proxyEnabled = Boolean(status?.modes.systemProxyEnabled);

  const items = useMemo<PaletteItem[]>(() => {
    const activeLabel = activeProfile
      ? activeProfile.countryCode && activeProfile.countryCode !== '—'
        ? `${activeProfile.countryCode} · ${activeProfile.city}`
        : activeProfile.name
      : 'active node';

    const actions: PaletteItem[] = [
      {
        id: 'action-toggle-conn',
        section: 'Actions',
        label: isConnected ? `Disconnect ${activeLabel}` : `Connect ${activeLabel}`,
        meta: isConnected ? 'Connected' : 'Standby',
        keywords: `connect disconnect toggle vpn ${activeLabel}`,
        onSelect: () => void toggleConnection(),
      },
      {
        id: 'action-select-optimal',
        section: 'Actions',
        label: 'Select Optimal Server (Best Ping)',
        meta: 'Auto Best',
        keywords: 'optimal best fastest lowest ping auto select connect оптимальный лучший',
        onSelect: () => void selectOptimalAndConnect(),
      },
      {
        id: 'action-test-latency',
        section: 'Actions',
        label: 'Test Latency',
        meta: 'All nodes',
        keywords: 'test latency ping url rtt speed sweep',
        onSelect: () => void runLatencyTest(),
      },
      {
        id: 'action-toggle-tun',
        section: 'Actions',
        label: 'Toggle TUN Mode',
        meta: tunEnabled ? 'On' : 'Off',
        keywords: 'tun virtual adapter interface mode',
        onSelect: () => void setModes({ tunEnabled: !tunEnabled }),
      },
      {
        id: 'action-toggle-proxy',
        section: 'Actions',
        label: 'Toggle System Proxy',
        meta: proxyEnabled ? 'On' : 'Off',
        keywords: 'system proxy http socks mode',
        onSelect: () => void setModes({ systemProxyEnabled: !proxyEnabled }),
      },
      {
        id: 'action-toggle-pro',
        section: 'Actions',
        label: windowMode === 'pro' ? 'Switch to Compact Mode' : 'Toggle Pro Mode',
        hint: 'Ctrl+\\',
        keywords: 'pro compact expand collapse window mode',
        onSelect: () => toggleWindowMode(),
      },
      {
        id: 'action-open-routing',
        section: 'Actions',
        label: 'Open Routing',
        keywords: 'routing rules split tunnel direct proxy block',
        onSelect: () => {
          setActiveTab('routing');
          setWindowMode('pro');
        },
      },
      {
        id: 'action-open-subs',
        section: 'Actions',
        label: 'Open Subscriptions',
        keywords: 'subscriptions groups import link url sync',
        onSelect: () => {
          setActiveTab('subscriptions');
          setWindowMode('pro');
        },
      },
      {
        id: 'action-open-logs',
        section: 'Actions',
        label: 'Open Logs',
        keywords: 'logs console diagnostics events',
        onSelect: () => {
          setActiveTab('logs');
          setWindowMode('pro');
        },
      },
      {
        id: 'action-open-appearance',
        section: 'Actions',
        label: 'Open Appearance & Theme',
        keywords: 'appearance theme color ribbon font shader custom customize тема цвет лента шрифт',
        onSelect: () => {
          setActiveTab('appearance');
          setWindowMode('pro');
        },
      },
      {
        id: 'action-open-settings',
        section: 'Actions',
        label: 'Open Settings',
        keywords: 'settings dns mtu warp core preferences',
        onSelect: () => {
          setActiveTab('settings');
          setWindowMode('pro');
        },
      },
    ];

    const nodes: PaletteItem[] = profiles.map((profile) => {
      const label =
        profile.countryCode && profile.countryCode !== '—'
          ? `${profile.countryCode} · ${profile.city}`
          : profile.name;
      return {
        id: `node-${profile.id}`,
        section: 'Nodes',
        label,
        meta: profile.protocol,
        hint: profile.latencyMs !== null ? `${profile.latencyMs}ms` : '—',
        dotColor: getLatencyDotColor(profile.latencyMs),
        active: activeProfile?.id === profile.id,
        keywords: `${profile.countryCode} ${profile.city} ${profile.name} ${profile.protocol} node server`,
        onSelect: () => void selectProfile(profile.id),
      };
    });

    return [...actions, ...nodes];
  }, [
    activeProfile,
    isConnected,
    profiles,
    proxyEnabled,
    runLatencyTest,
    selectOptimalAndConnect,
    selectProfile,
    setActiveTab,
    setModes,
    setWindowMode,
    toggleConnection,
    toggleWindowMode,
    tunEnabled,
    windowMode,
  ]);

  const filteredItems = useMemo(() => {
    const trimmed = query.trim().toLowerCase();
    if (!trimmed) return items;
    return items.filter(
      (item) =>
        item.label.toLowerCase().includes(trimmed) ||
        item.section.toLowerCase().includes(trimmed) ||
        item.keywords.toLowerCase().includes(trimmed) ||
        (item.meta && item.meta.toLowerCase().includes(trimmed)),
    );
  }, [items, query]);

  useEffect(() => {
    if (commandPaletteOpen) {
      setQuery('');
      setSelectedIndex(0);
      const id = window.setTimeout(() => {
        inputRef.current?.focus();
      }, 20);
      return () => window.clearTimeout(id);
    }
    return undefined;
  }, [commandPaletteOpen]);

  useEffect(() => {
    if (selectedIndex >= filteredItems.length) {
      setSelectedIndex(Math.max(0, filteredItems.length - 1));
    }
  }, [filteredItems.length, selectedIndex]);

  useEffect(() => {
    if (!commandPaletteOpen) return;
    itemRefs.current[selectedIndex]?.scrollIntoView({ block: 'nearest' });
  }, [commandPaletteOpen, selectedIndex]);

  const executeItem = (item: PaletteItem) => {
    setCommandPaletteOpen(false);
    item.onSelect();
  };

  useEffect(() => {
    if (!commandPaletteOpen) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        setCommandPaletteOpen(false);
      } else if (e.key === 'ArrowDown') {
        e.preventDefault();
        setSelectedIndex((prev) =>
          filteredItems.length ? (prev + 1) % filteredItems.length : 0,
        );
      } else if (e.key === 'ArrowUp') {
        e.preventDefault();
        setSelectedIndex((prev) =>
          filteredItems.length
            ? (prev - 1 + filteredItems.length) % filteredItems.length
            : 0,
        );
      } else if (e.key === 'Enter') {
        const target = filteredItems[selectedIndex];
        if (target) {
          e.preventDefault();
          executeItem(target);
        }
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  });

  const actionItems = filteredItems.filter((item) => item.section === 'Actions');
  const nodeItems = filteredItems.filter((item) => item.section === 'Nodes');

  return (
    <AnimatePresence>
      {commandPaletteOpen ? (
        <motion.div
          role="dialog"
          aria-modal="true"
          aria-label="Command palette"
          variants={MODAL_BACKDROP_VARIANTS}
          initial="hidden"
          animate="visible"
          exit="exit"
          onClick={() => setCommandPaletteOpen(false)}
          className="fixed inset-0 z-50 flex items-start justify-center bg-[rgba(6,6,8,0.72)] px-4 pt-[72px] backdrop-blur-[10px]"
        >
          <motion.div
            variants={MODAL_PANEL_VARIANTS}
            initial="hidden"
            animate="visible"
            exit="exit"
            onClick={(e) => e.stopPropagation()}
            className="flex w-[440px] max-w-[calc(100%-32px)] flex-col overflow-hidden rounded-[12px] border border-[var(--border-rim)] bg-[var(--bg-elevated)]/95 shadow-[0_24px_80px_rgba(0,0,0,0.45)]"
          >
            {/* Top Search Input */}
            <div className="flex h-[48px] items-center gap-2.5 border-b border-[var(--border-hairline)] px-4">
              <Search
                aria-hidden="true"
                strokeWidth={1.5}
                className="h-3.5 w-3.5 shrink-0 text-[var(--text-muted)]"
              />
              <input
                ref={inputRef}
                type="text"
                value={query}
                onChange={(e) => {
                  setQuery(e.target.value);
                  setSelectedIndex(0);
                }}
                placeholder="Search nodes or actions"
                aria-label="Search nodes or actions"
                className="w-full bg-transparent text-[13.5px] text-[var(--text-primary)] placeholder-[var(--text-dim)] focus:outline-none focus-visible:shadow-none"
              />
              <span className="shrink-0 text-[10.5px] tracking-[0.02em] text-[#4E4E58]">
                Esc
              </span>
            </div>

            {/* Filtered Results */}
            <div className="aether-scroll max-h-[360px] overflow-y-auto px-2 py-1.5">
              {filteredItems.length === 0 ? (
                <div className="py-8 text-center text-[12.5px] text-[#6E6E78]">
                  No matching commands or nodes
                </div>
              ) : (
                <>
                  {actionItems.length > 0 ? (
                    <div className="mb-1.5">
                      <div className="px-2.5 pb-1 pt-1 text-[10px] font-medium uppercase tracking-[0.09em] text-[#5C5C66]">
                        Actions
                      </div>
                      {actionItems.map((item) => {
                        const globalIndex = filteredItems.indexOf(item);
                        const isSelected = globalIndex === selectedIndex;
                        return (
                          <button
                            key={item.id}
                            ref={(el) => {
                              itemRefs.current[globalIndex] = el;
                            }}
                            type="button"
                            onMouseEnter={() => setSelectedIndex(globalIndex)}
                            onClick={() => executeItem(item)}
                            className={`flex h-[34px] w-full items-center justify-between rounded-[7px] px-2.5 text-left transition-colors ${
                              isSelected
                                ? 'bg-white/[0.065] text-[#F4F4F6]'
                                : 'text-[#C8C8D2]'
                            }`}
                          >
                            <span className="truncate text-[13px] tracking-[-0.008em]">
                              {item.label}
                            </span>
                            <span className="ml-3 flex shrink-0 items-center gap-2.5">
                              {item.meta ? (
                                <span className="text-[11px] text-[#6E6E78]">
                                  {item.meta}
                                </span>
                              ) : null}
                              {item.hint ? (
                                <span className="text-[10.5px] text-[#5C5C66]">
                                  {item.hint}
                                </span>
                              ) : null}
                            </span>
                          </button>
                        );
                      })}
                    </div>
                  ) : null}

                  {nodeItems.length > 0 ? (
                    <div>
                      <div className="px-2.5 pb-1 pt-1.5 text-[10px] font-medium uppercase tracking-[0.09em] text-[#5C5C66]">
                        Nodes
                      </div>
                      {nodeItems.map((item) => {
                        const globalIndex = filteredItems.indexOf(item);
                        const isSelected = globalIndex === selectedIndex;
                        return (
                          <button
                            key={item.id}
                            ref={(el) => {
                              itemRefs.current[globalIndex] = el;
                            }}
                            type="button"
                            onMouseEnter={() => setSelectedIndex(globalIndex)}
                            onClick={() => executeItem(item)}
                            className={`grid h-[36px] w-full grid-cols-[minmax(0,1.4fr)_minmax(72px,0.8fr)_54px] items-center rounded-[7px] px-2.5 text-left transition-colors ${
                              isSelected
                                ? 'bg-white/[0.065] text-[#F4F4F6]'
                                : item.active
                                  ? 'text-[#F4F4F6]'
                                  : 'text-[#C8C8D2]'
                            }`}
                          >
                            <span className="flex min-w-0 items-center gap-2.5">
                              <span
                                aria-hidden="true"
                                className="h-[5px] w-[5px] shrink-0 rounded-full"
                                style={{ backgroundColor: item.dotColor }}
                              />
                              <span className="truncate text-[13px] tracking-[-0.008em]">
                                {item.label}
                              </span>
                            </span>
                            <span className="text-[10px] font-medium uppercase tracking-[0.09em] text-[#6E6E78]">
                              {item.meta}
                            </span>
                            <span className="tabular-nums text-right text-[12px] text-[#9A9AA4]">
                              {item.hint}
                            </span>
                          </button>
                        );
                      })}
                    </div>
                  ) : null}
                </>
              )}
            </div>

            {/* Minimal Keyboard Hint Footer */}
            <div className="flex items-center justify-between border-t border-white/[0.05] px-4 py-2 text-[10.5px] text-[#5C5C66]">
              <span>↑↓ Navigate</span>
              <span className="flex items-center gap-3">
                <span>↵ Select</span>
                <span>Esc Close</span>
              </span>
            </div>
          </motion.div>
        </motion.div>
      ) : null}
    </AnimatePresence>
  );
}
