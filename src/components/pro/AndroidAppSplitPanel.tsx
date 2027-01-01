import { useCallback, useEffect, useMemo, useState } from 'react';
import { Check, Search } from 'lucide-react';
import { androidCall, androidHaptic } from '../../lib/windowBridge';
import { useAether } from '../../state/AetherContext';
import { useI18n } from '../../i18n';
import { HairlineToggle } from './SettingsTab';

export type AndroidSplitMode = 'bypass' | 'proxy' | 'all';

interface InstalledAppDto {
  packageName: string;
  name: string;
  isSystem: boolean;
  icon: string | null;
}

interface AppRoutingConfig {
  mode: AndroidSplitMode;
  packages: string[];
  hideSystem: boolean;
}

export function AndroidAppSplitPanel() {
  const { locale } = useI18n();
  const isRu = locale === 'ru';
  const { status, restartCore, notify } = useAether();

  const [apps, setApps] = useState<InstalledAppDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [mode, setMode] = useState<AndroidSplitMode>('bypass');
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [hideSystem, setHideSystem] = useState(true);
  const [query, setQuery] = useState('');
  const [dirty, setDirty] = useState(false);

  useEffect(() => {
    let active = true;
    setLoading(true);
    void Promise.all([
      androidCall<InstalledAppDto[]>('listInstalledApps'),
      androidCall<AppRoutingConfig>('getAppRouting'),
    ])
      .then(([installed, cfg]) => {
        if (!active) return;
        setApps(Array.isArray(installed) ? installed : []);
        if (cfg) {
          setMode(cfg.mode === 'proxy' || cfg.mode === 'all' ? cfg.mode : 'bypass');
          setSelected(new Set(Array.isArray(cfg.packages) ? cfg.packages : []));
          setHideSystem(typeof cfg.hideSystem === 'boolean' ? cfg.hideSystem : true);
        }
      })
      .catch(() => {
        if (!active) return;
        setApps([]);
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, []);

  const persist = useCallback(
    (nextMode: AndroidSplitMode, nextSelected: Set<string>, nextHideSystem: boolean) => {
      setDirty(true);
      void androidCall<AppRoutingConfig>('setAppRouting', {
        mode: nextMode,
        packages: Array.from(nextSelected),
        hideSystem: nextHideSystem,
      }).catch(() => {});
    },
    [],
  );

  const handleModeChange = (nextMode: AndroidSplitMode) => {
    androidHaptic();
    setMode(nextMode);
    persist(nextMode, selected, hideSystem);
  };

  const handleToggleHideSystem = () => {
    androidHaptic();
    const next = !hideSystem;
    setHideSystem(next);
    persist(mode, selected, next);
  };

  const handleToggleApp = (pkg: string) => {
    androidHaptic();
    const next = new Set(selected);
    if (next.has(pkg)) next.delete(pkg);
    else next.add(pkg);
    setSelected(next);
    persist(mode, next, hideSystem);
  };

  const handleClear = () => {
    androidHaptic();
    const empty = new Set<string>();
    setSelected(empty);
    persist(mode, empty, hideSystem);
  };

  const handleReconnect = async () => {
    androidHaptic();
    setDirty(false);
    await restartCore();
    notify(isRu ? 'Правила приложений применены' : 'App routing applied');
  };

  const filteredApps = useMemo(() => {
    const q = query.trim().toLowerCase();
    return apps.filter((app) => {
      if (hideSystem && app.isSystem) return false;
      if (!q) return true;
      return (
        app.name.toLowerCase().includes(q) ||
        app.packageName.toLowerCase().includes(q)
      );
    });
  }, [apps, hideSystem, query]);

  const modeOptions: Array<{ id: AndroidSplitMode; label: string }> = [
    { id: 'bypass', label: isRu ? 'В обход VPN' : 'Bypass VPN' },
    { id: 'proxy', label: isRu ? 'Только VPN' : 'VPN only' },
    { id: 'all', label: isRu ? 'Все' : 'All apps' },
  ];

  const isConnected = status?.connectionState === 'connected';

  return (
    <div className="flex flex-col flex-1 gap-3 pb-2">
      {/* Mode selector (Incy-style) */}
      <div className="grid grid-cols-3 gap-1 rounded-[9px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] p-0.5">
        {modeOptions.map((opt) => {
          const active = mode === opt.id;
          return (
            <button
              key={opt.id}
              type="button"
              onClick={() => handleModeChange(opt.id)}
              className={`h-[30px] rounded-[7px] text-[11px] font-medium transition-colors ${
                active
                  ? 'bg-[var(--surface-glass-active)] text-[var(--text-primary)]'
                  : 'text-[var(--text-muted)] hover:text-[var(--text-secondary)]'
              }`}
            >
              {opt.label}
            </button>
          );
        })}
      </div>

      {/* Mode hint */}
      <p className="text-[11px] leading-[1.35] text-[var(--text-muted)]">
        {mode === 'bypass'
          ? isRu
            ? 'Отмеченные приложения пойдут напрямую мимо VPN.'
            : 'Checked apps bypass the VPN and connect directly.'
          : mode === 'proxy'
            ? isRu
              ? 'Только отмеченные приложения пойдут через VPN.'
              : 'Only checked apps will route through the VPN.'
            : isRu
              ? 'Весь трафик телефона идёт через VPN.'
              : 'All device apps route through the VPN.'}
      </p>

      {/* Hide system apps toggle */}
      <div className="flex items-center justify-between border-b border-[var(--border-hairline)] pb-2.5">
        <span className="text-[12px] text-[var(--text-secondary)]">
          {isRu ? 'Скрыть системные приложения' : 'Hide system apps'}
        </span>
        <HairlineToggle
          size="sm"
          checked={hideSystem}
          onChange={handleToggleHideSystem}
          label={isRu ? 'Скрыть системные приложения' : 'Hide system apps'}
        />
      </div>

      {/* Search + quick stats */}
      <div className="flex items-center gap-2 border-b border-[var(--border-hairline)] pb-2">
        <Search className="h-3.5 w-3.5 shrink-0 text-[var(--text-muted)]" strokeWidth={1.6} />
        <input
          type="text"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={isRu ? 'Поиск приложения...' : 'Search apps...'}
          className="flex-1 bg-transparent text-[12.5px] text-[var(--text-primary)] placeholder:text-[var(--text-dim)] focus:outline-none"
        />
        {selected.size > 0 && mode !== 'all' && (
          <button
            type="button"
            onClick={handleClear}
            className="shrink-0 text-[11px] text-[var(--text-muted)] hover:text-[var(--text-primary)]"
          >
            {isRu ? `Сброс (${selected.size})` : `Clear (${selected.size})`}
          </button>
        )}
      </div>

      {/* Apply banner when changed while connected */}
      {dirty && isConnected && (
        <div className="flex items-center justify-between rounded-[8px] border border-[var(--border-rim)] bg-[var(--surface-glass-active)] px-3 py-2">
          <span className="text-[11px] text-[var(--text-secondary)]">
            {isRu ? 'Нужно переподключить VPN' : 'Reconnect to apply'}
          </span>
          <button
            type="button"
            onClick={() => void handleReconnect()}
            style={{ color: 'var(--accent-color)' }}
            className="text-[11px] font-medium"
          >
            {isRu ? 'Применить' : 'Apply'}
          </button>
        </div>
      )}

      {/* Checkbox list */}
      {loading ? (
        <div className="py-10 text-center text-[12px] text-[var(--text-muted)]">
          {isRu ? 'Загрузка приложений...' : 'Loading apps...'}
        </div>
      ) : filteredApps.length === 0 ? (
        <div className="py-10 text-center text-[12px] text-[var(--text-muted)]">
          {isRu ? 'Ничего не найдено' : 'No matching apps'}
        </div>
      ) : (
        <div className="flex flex-col">
          {filteredApps.map((app) => {
            const checked = selected.has(app.packageName);
            const disabled = mode === 'all';
            return (
              <button
                key={app.packageName}
                type="button"
                disabled={disabled}
                onClick={() => handleToggleApp(app.packageName)}
                className={`flex h-[52px] w-full items-center gap-3 border-b border-white/[0.04] text-left transition-opacity ${
                  disabled ? 'opacity-40' : 'active:bg-white/[0.04]'
                }`}
              >
                {app.icon ? (
                  <img
                    src={app.icon}
                    alt=""
                    loading="lazy"
                    className="h-8 w-8 shrink-0 rounded-[8px] object-cover"
                  />
                ) : (
                  <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-[8px] bg-white/[0.06] text-[12px] font-medium text-[var(--text-secondary)]">
                    {app.name.slice(0, 1).toUpperCase()}
                  </span>
                )}

                <div className="min-w-0 flex-1">
                  <div className="truncate text-[13px] text-[var(--text-primary)] leading-[1.2]">
                    {app.name}
                  </div>
                  <div className="truncate font-mono text-[10px] text-[var(--text-muted)] leading-[1.3] mt-0.5">
                    {app.packageName}
                  </div>
                </div>

                <span
                  aria-hidden="true"
                  style={
                    checked && !disabled
                      ? {
                          backgroundColor: 'var(--accent-color)',
                          borderColor: 'var(--accent-color)',
                        }
                      : undefined
                  }
                  className={`flex h-[18px] w-[18px] shrink-0 items-center justify-center rounded-[5px] border transition-colors ${
                    checked && !disabled
                      ? 'text-[#060608]'
                      : 'border-white/[0.20] bg-white/[0.03]'
                  }`}
                >
                  {checked && !disabled && <Check className="h-3 w-3" strokeWidth={2.8} />}
                </span>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
