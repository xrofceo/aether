import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { motion, useReducedMotion } from 'framer-motion';
import { useAether } from '../../state/AetherContext';
import { useI18n } from '../../i18n';
import { isTauriEnv, listRunningApps, type RunningAppDto } from '../../lib/windowBridge';
import { AETHER_SPRING_SNAPPY } from '../../motion/presets';

export const SMART_PROFILES_KEY = 'aether.smartProfiles.v1';
const SMART_PROFILES_EVENT = 'aether:smart-profiles-changed';
const POLL_INTERVAL_MS = 3000;
const TRIGGER_COOLDOWN_MS = 15_000;

export type SmartProfileAction = 'disconnect' | 'auto-best' | 'connect' | 'bypass-ru';

export interface SmartProfileRule {
  id: string;
  exe: string;
  action: SmartProfileAction;
}

export interface SmartProfilesConfig {
  enabled: boolean;
  rules: SmartProfileRule[];
}

const DEFAULT_CONFIG: SmartProfilesConfig = {
  enabled: false,
  rules: [],
};

const QUICK_PRESETS = ['cs2.exe', 'valorant.exe', 'discord.exe', 'chrome.exe'];

function normalizeExe(raw: string): string {
  const trimmed = raw.trim().replace(/^.*[/\\]/, '');
  return trimmed.toLowerCase();
}

function isValidAction(value: unknown): value is SmartProfileAction {
  return (
    value === 'disconnect' ||
    value === 'auto-best' ||
    value === 'connect' ||
    value === 'bypass-ru'
  );
}

function loadConfig(): SmartProfilesConfig {
  try {
    const raw = window.localStorage.getItem(SMART_PROFILES_KEY);
    if (!raw) return DEFAULT_CONFIG;
    const parsed = JSON.parse(raw) as Partial<SmartProfilesConfig>;
    const rules: SmartProfileRule[] = Array.isArray(parsed.rules)
      ? parsed.rules
          .filter(
            (r): r is SmartProfileRule =>
              typeof r?.exe === 'string' &&
              r.exe.trim().length > 0 &&
              isValidAction(r.action),
          )
          .map((r) => ({
            id: typeof r.id === 'string' && r.id ? r.id : normalizeExe(r.exe),
            exe: normalizeExe(r.exe),
            action: r.action,
          }))
      : [];
    return {
      enabled: typeof parsed.enabled === 'boolean' ? parsed.enabled : false,
      rules,
    };
  } catch {
    return DEFAULT_CONFIG;
  }
}

function saveConfig(config: SmartProfilesConfig): void {
  try {
    window.localStorage.setItem(SMART_PROFILES_KEY, JSON.stringify(config));
    window.dispatchEvent(new Event(SMART_PROFILES_EVENT));
  } catch {
    // Ignore storage errors
  }
}

function formatActionLabel(action: SmartProfileAction, isRu: boolean): string {
  switch (action) {
    case 'disconnect':
      return isRu ? 'Автоотключение' : 'Auto-disconnect';
    case 'auto-best':
      return isRu ? 'Лучший по пингу' : 'Auto Best';
    case 'connect':
      return isRu ? 'Автоподключение' : 'Auto-connect';
    case 'bypass-ru':
      return isRu ? 'RU без VPN' : 'Bypass RU';
  }
}

/**
 * Background runner hook for Smart Profiles.
 * Mount once at app root (e.g. App.tsx) so rules stay active even when SettingsTab is closed.
 */
export function useSmartProfilesRunner(): void {
  const {
    status,
    routes,
    toggleConnection,
    selectOptimalAndConnect,
    setActiveRouteProfile,
    notify,
  } = useAether();
  const { locale } = useI18n();
  const nativeMode = isTauriEnv();

  const [config, setConfig] = useState<SmartProfilesConfig>(loadConfig);

  const connStateRef = useRef(status?.connectionState);
  connStateRef.current = status?.connectionState;
  const routesRef = useRef(routes);
  routesRef.current = routes;
  const localeRef = useRef(locale);
  localeRef.current = locale;
  const toggleRef = useRef(toggleConnection);
  toggleRef.current = toggleConnection;
  const autoBestRef = useRef(selectOptimalAndConnect);
  autoBestRef.current = selectOptimalAndConnect;
  const setRouteRef = useRef(setActiveRouteProfile);
  setRouteRef.current = setActiveRouteProfile;
  const notifyRef = useRef(notify);
  notifyRef.current = notify;

  const cooldownRef = useRef<Record<string, number>>({});
  const lastMatchedExeRef = useRef<string | null>(null);

  useEffect(() => {
    const sync = () => setConfig(loadConfig());
    window.addEventListener(SMART_PROFILES_EVENT, sync);
    window.addEventListener('storage', sync);
    return () => {
      window.removeEventListener(SMART_PROFILES_EVENT, sync);
      window.removeEventListener('storage', sync);
    };
  }, []);

  useEffect(() => {
    if (!nativeMode || !config.enabled || config.rules.length === 0) {
      lastMatchedExeRef.current = null;
      return;
    }

    let cancelled = false;
    const poll = async () => {
      try {
        const fg = await invoke<string | null>('get_foreground_process_name');
        if (cancelled || !fg) return;

        const exe = normalizeExe(fg);
        const rule = config.rules.find((r) => normalizeExe(r.exe) === exe);
        if (!rule) {
          lastMatchedExeRef.current = null;
          return;
        }

        if (lastMatchedExeRef.current === exe) return;
        const now = Date.now();
        const lastAt = cooldownRef.current[exe] ?? 0;
        if (now - lastAt < TRIGGER_COOLDOWN_MS) return;

        cooldownRef.current[exe] = now;
        lastMatchedExeRef.current = exe;

        const isRu = localeRef.current === 'ru';
        const connState = connStateRef.current;

        if (rule.action === 'disconnect') {
          if (connState === 'connected' || connState === 'connecting') {
            notifyRef.current(
              isRu ? `${rule.exe}: отключение VPN` : `${rule.exe}: disconnecting`,
            );
            void toggleRef.current();
          }
        } else if (rule.action === 'connect') {
          if (connState !== 'connected' && connState !== 'connecting') {
            notifyRef.current(
              isRu ? `${rule.exe}: подключение VPN` : `${rule.exe}: connecting`,
            );
            void toggleRef.current();
          }
        } else if (rule.action === 'auto-best') {
          notifyRef.current(
            isRu ? `${rule.exe}: выбор лучшего узла` : `${rule.exe}: Auto Best`,
          );
          void autoBestRef.current();
        } else if (rule.action === 'bypass-ru') {
          const ruRoute = routesRef.current.find(
            (r) =>
              r.name.toLowerCase().includes('ru') ||
              r.name.toLowerCase().includes('russia'),
          );
          if (ruRoute && !ruRoute.isActive) {
            void setRouteRef.current(ruRoute.id);
            notifyRef.current(
              isRu
                ? `${rule.exe}: маршрут ${ruRoute.name}`
                : `${rule.exe}: ${ruRoute.name}`,
            );
          }
        }
      } catch {
        // Silently ignore polling errors
      }
    };

    void poll();
    const timer = window.setInterval(() => void poll(), POLL_INTERVAL_MS);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [config.enabled, config.rules, nativeMode]);
}

function LocalHairlineToggle({
  checked,
  onChange,
  label,
}: {
  checked: boolean;
  onChange: () => void;
  label: string;
}) {
  const prefersReducedMotion = Boolean(useReducedMotion());
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      onClick={onChange}
      className={`w-8 h-[18px] shrink-0 rounded-full relative inline-flex items-center px-[2px] border transition-colors ${
        checked
          ? 'bg-[var(--surface-glass-active)] border-[var(--border-rim-bright)]'
          : 'bg-[var(--surface-glass)] border-[var(--border-rim)] hover:border-[var(--border-rim-bright)]'
      }`}
    >
      <motion.span
        aria-hidden="true"
        animate={{ x: checked ? 14 : 0 }}
        transition={prefersReducedMotion ? { duration: 0.01 } : AETHER_SPRING_SNAPPY}
        style={checked ? { backgroundColor: 'var(--accent-color)' } : undefined}
        className={`w-3 h-3 rounded-full transition-colors ${
          checked ? '' : 'bg-[var(--text-muted)]'
        }`}
      />
    </button>
  );
}

export function SmartProfilesSection() {
  const { locale } = useI18n();
  const isRu = locale === 'ru';

  const [config, setConfig] = useState<SmartProfilesConfig>(loadConfig);
  const [exeInput, setExeInput] = useState('');
  const [action, setAction] = useState<SmartProfileAction>('disconnect');
  const [runningApps, setRunningApps] = useState<RunningAppDto[]>([]);
  const [loadingApps, setLoadingApps] = useState(false);

  useEffect(() => {
    const sync = () => setConfig(loadConfig());
    window.addEventListener(SMART_PROFILES_EVENT, sync);
    window.addEventListener('storage', sync);
    return () => {
      window.removeEventListener(SMART_PROFILES_EVENT, sync);
      window.removeEventListener('storage', sync);
    };
  }, []);

  const refreshApps = useCallback(async () => {
    if (loadingApps) return;
    setLoadingApps(true);
    try {
      const apps = await listRunningApps();
      const unique = new Map<string, RunningAppDto>();
      for (const app of apps) {
        const key = normalizeExe(app.exe);
        if (key && !unique.has(key)) {
          unique.set(key, app);
        }
      }
      setRunningApps(Array.from(unique.values()));
    } catch {
      // Ignore app list failures
    } finally {
      setLoadingApps(false);
    }
  }, [loadingApps]);

  useEffect(() => {
    void refreshApps();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const updateConfig = useCallback((next: SmartProfilesConfig) => {
    setConfig(next);
    saveConfig(next);
  }, []);

  const handleToggleEnabled = () => {
    updateConfig({ ...config, enabled: !config.enabled });
  };

  const handleAddRule = () => {
    const normalized = normalizeExe(exeInput);
    if (!normalized) return;
    const filtered = config.rules.filter((r) => normalizeExe(r.exe) !== normalized);
    updateConfig({
      ...config,
      rules: [
        ...filtered,
        { id: normalized, exe: normalized, action },
      ],
    });
    setExeInput('');
  };

  const handleRemoveRule = (id: string) => {
    updateConfig({
      ...config,
      rules: config.rules.filter((r) => r.id !== id),
    });
  };

  return (
    <div className="py-2.5 border-b border-white/[0.04]">
      <div className="flex items-center justify-between gap-6">
        <div className="min-w-0">
          <div className="text-[13px] font-normal text-[#E8E8EE] leading-[1.2]">
            {isRu ? 'Умные профили' : 'Smart Profiles'}
          </div>
          <div className="text-[11px] text-[#6E6E78] leading-[1.3] mt-0.5">
            {isRu
              ? 'Автоматические действия при запуске и фокусе приложений'
              : 'Automatic VPN actions when specific apps are focused'}
          </div>
        </div>
        <div className="shrink-0 flex items-center gap-4">
          <LocalHairlineToggle
            checked={config.enabled}
            label={isRu ? 'Переключить умные профили' : 'Toggle Smart Profiles'}
            onChange={handleToggleEnabled}
          />
        </div>
      </div>

      <div className="mt-2.5 flex flex-col gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <input
            type="text"
            value={exeInput}
            onChange={(e) => setExeInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                handleAddRule();
              }
            }}
            placeholder="cs2.exe"
            aria-label={isRu ? 'Имя процесса' : 'Executable name'}
            className="w-[128px] bg-transparent border-b border-white/[0.12] focus:border-white/[0.32] py-1 font-mono text-[11px] text-[var(--text-primary)] placeholder:text-[var(--text-dim)] focus-visible:outline-none focus-visible:shadow-none transition-colors"
          />

          <select
            value=""
            onChange={(e) => {
              if (e.target.value) setExeInput(e.target.value);
            }}
            onFocus={() => {
              if (runningApps.length === 0) void refreshApps();
            }}
            aria-label={isRu ? 'Выбрать запущенное приложение' : 'Pick running app'}
            className="max-w-[140px] bg-[var(--bg-elevated)] border border-[var(--border-hairline)] rounded-[6px] px-2 py-1 text-[11px] text-[var(--text-secondary)]"
          >
            <option value="">
              {loadingApps
                ? '...'
                : isRu
                  ? 'Из запущенных'
                  : 'Running apps'}
            </option>
            {runningApps.map((app) => (
              <option key={app.exe} value={app.exe}>
                {app.name || app.exe}
              </option>
            ))}
          </select>

          <select
            value={action}
            onChange={(e) => setAction(e.target.value as SmartProfileAction)}
            aria-label={isRu ? 'Действие' : 'Action'}
            className="bg-[var(--bg-elevated)] border border-[var(--border-hairline)] rounded-[6px] px-2 py-1 text-[11px] text-[var(--text-primary)]"
          >
            <option value="disconnect">
              {formatActionLabel('disconnect', isRu)}
            </option>
            <option value="auto-best">
              {formatActionLabel('auto-best', isRu)}
            </option>
            <option value="connect">
              {formatActionLabel('connect', isRu)}
            </option>
            <option value="bypass-ru">
              {formatActionLabel('bypass-ru', isRu)}
            </option>
          </select>

          <button
            type="button"
            disabled={!exeInput.trim()}
            onClick={handleAddRule}
            className="text-[11.5px] text-[var(--text-secondary)] hover:text-[var(--text-primary)] disabled:text-[var(--text-dim)] transition-colors"
          >
            {isRu ? '+ Добавить' : '+ Add'}
          </button>
        </div>

        {config.rules.length > 0 ? (
          <div className="flex flex-wrap gap-2 pt-0.5">
            {config.rules.map((rule) => (
              <button
                key={rule.id}
                type="button"
                onClick={() => handleRemoveRule(rule.id)}
                title={isRu ? 'Нажмите, чтобы удалить правило' : 'Click to remove rule'}
                className="text-[10.5px] font-mono px-2 py-0.5 rounded-[5px] border border-[var(--border-hairline)] text-[var(--text-secondary)] hover:text-[#C06C6C] transition-colors"
              >
                {rule.exe} → {formatActionLabel(rule.action, isRu)} ×
              </button>
            ))}
          </div>
        ) : (
          <div className="flex flex-wrap items-center gap-2 pt-0.5">
            {QUICK_PRESETS.map((preset) => (
              <button
                key={preset}
                type="button"
                onClick={() => setExeInput(preset)}
                className="text-[10.5px] font-mono text-[var(--text-dim)] hover:text-[var(--text-secondary)] transition-colors"
              >
                {preset}
              </button>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
