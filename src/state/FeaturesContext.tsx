import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from 'react';
import {
  fetchSubscriptionInfo,
  getAutostart,
  getCurrentWifiSsid,
  isTauriEnv,
  listenEvent,
  setAutostart as nativeSetAutostart,
  updateTrayState,
  type SubscriptionUserInfoDto,
} from '../lib/windowBridge';
import { playConnectSound, playDisconnectSound } from '../lib/sound';
import type { TrafficSample } from '../components/TrafficChartPopover';
import type { QrModalMode } from '../components/QrModal';
import { useAether } from './AetherContext';
import { useTheme } from './ThemeContext';

export type WifiRuleAction =
  | 'auto-connect'
  | 'full-tun'
  | 'bypass-ru'
  | 'disconnect';

export interface WifiRule {
  ssid: string;
  action: WifiRuleAction;
}

export interface QrModalState {
  open: boolean;
  initialMode: QrModalMode;
  title?: string;
  shareLink?: string | null;
}

const PREFS_KEY = 'aether.features.v1';

interface StoredPrefs {
  autoFailover: boolean;
  resumeReconnect: boolean;
  startMinimized: boolean;
  favoriteProfileIds: number[];
  wifiRules: WifiRule[];
  subUrls: Record<number, string>;
}

const DEFAULT_PREFS: StoredPrefs = {
  autoFailover: true,
  resumeReconnect: true,
  startMinimized: false,
  favoriteProfileIds: [],
  wifiRules: [],
  subUrls: {},
};

function loadPrefs(): StoredPrefs {
  try {
    const raw = window.localStorage.getItem(PREFS_KEY);
    if (!raw) return DEFAULT_PREFS;
    const parsed = JSON.parse(raw) as Partial<StoredPrefs>;
    return {
      autoFailover:
        typeof parsed.autoFailover === 'boolean'
          ? parsed.autoFailover
          : DEFAULT_PREFS.autoFailover,
      resumeReconnect:
        typeof parsed.resumeReconnect === 'boolean'
          ? parsed.resumeReconnect
          : DEFAULT_PREFS.resumeReconnect,
      startMinimized:
        typeof parsed.startMinimized === 'boolean'
          ? parsed.startMinimized
          : DEFAULT_PREFS.startMinimized,
      favoriteProfileIds: Array.isArray(parsed.favoriteProfileIds)
        ? parsed.favoriteProfileIds.filter((n): n is number => typeof n === 'number')
        : [],
      wifiRules: Array.isArray(parsed.wifiRules)
        ? parsed.wifiRules.filter(
            (r): r is WifiRule =>
              typeof r?.ssid === 'string' &&
              (r.action === 'auto-connect' ||
                r.action === 'full-tun' ||
                r.action === 'bypass-ru' ||
                r.action === 'disconnect'),
          )
        : [],
      subUrls:
        parsed.subUrls && typeof parsed.subUrls === 'object'
          ? (parsed.subUrls as Record<number, string>)
          : {},
    };
  } catch {
    return DEFAULT_PREFS;
  }
}

function formatCountdown(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  const m = Math.floor(s / 60);
  const rem = s % 60;
  return `${String(m).padStart(2, '0')}:${String(rem).padStart(2, '0')}`;
}

export interface FeaturesContextValue {
  autoFailover: boolean;
  setAutoFailover: (enabled: boolean) => void;
  resumeReconnect: boolean;
  setResumeReconnect: (enabled: boolean) => void;
  autostartEnabled: boolean;
  startMinimized: boolean;
  updateAutostart: (enabled: boolean, minimized: boolean) => Promise<void>;

  favoriteProfileIds: number[];
  isFavorite: (profileId: number) => boolean;
  toggleFavorite: (profileId: number) => void;

  wifiRules: WifiRule[];
  currentWifiSsid: string | null;
  addWifiRule: (ssid: string, action: WifiRuleAction) => void;
  removeWifiRule: (ssid: string) => void;

  pausedUntil: number | null;
  pauseRemainingSec: number;
  pauseLabel: string | null;
  pauseFor: (minutes: number) => Promise<void>;
  resumeFromPause: () => Promise<void>;

  subscriptionInfo: Record<number, SubscriptionUserInfoDto>;
  rememberSubscriptionUrl: (groupId: number, url: string) => void;
  refreshSubscriptionInfo: (groupId: number, urlOverride?: string) => Promise<void>;

  trafficSamples: TrafficSample[];

  qrModal: QrModalState;
  openQrShow: (title: string, shareLink: string) => void;
  openQrScan: () => void;
  closeQr: () => void;
}

const FeaturesContext = createContext<FeaturesContextValue | null>(null);

export function FeaturesProvider({ children }: { children: ReactNode }) {
  const {
    status,
    liveStats,
    activeProfile,
    groups,
    routes,
    sidecarStatus,
    toggleConnection,
    selectOptimalAndConnect,
    setWindowMode,
    setModes,
    setActiveRouteProfile,
    notify,
  } = useAether();
  const { settings: themeSettings } = useTheme();
  const nativeMode = isTauriEnv();

  const [prefs, setPrefs] = useState<StoredPrefs>(loadPrefs);
  const [autostartEnabled, setAutostartEnabled] = useState(false);
  const [currentWifiSsid, setCurrentWifiSsid] = useState<string | null>(null);
  const [pausedUntil, setPausedUntil] = useState<number | null>(null);
  const [pauseRemainingSec, setPauseRemainingSec] = useState(0);
  const [subscriptionInfo, setSubscriptionInfo] = useState<
    Record<number, SubscriptionUserInfoDto>
  >({});
  const [trafficSamples, setTrafficSamples] = useState<TrafficSample[]>([]);
  const [qrModal, setQrModal] = useState<QrModalState>({
    open: false,
    initialMode: 'show',
  });

  const prevConnStateRef = useRef<string | undefined>(undefined);
  const wasConnectedBeforePauseRef = useRef(false);
  const lastWifiRef = useRef<string | null>(null);
  const failoverCooldownRef = useRef(0);
  const prefsRef = useRef(prefs);
  prefsRef.current = prefs;
  const connStateRef = useRef(status?.connectionState);
  connStateRef.current = status?.connectionState;
  const soundEnabledRef = useRef(themeSettings.soundEnabled);
  soundEnabledRef.current = themeSettings.soundEnabled;

  // Persist prefs
  useEffect(() => {
    try {
      window.localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
    } catch {
      // Ignore storage errors
    }
  }, [prefs]);

  // Load initial autostart state inside Tauri
  useEffect(() => {
    if (!nativeMode) return;
    void getAutostart().then(setAutostartEnabled);
  }, [nativeMode]);

  const lastTrayStateRef = useRef<string>('');
  const lastTrayTooltipRef = useRef<string>('');
  const lastTrayUpdateAtRef = useRef<number>(0);

  // Collect 60s rolling traffic history for TrafficChartPopover
  // Skip redundant zero-to-zero updates while idle so React never re-renders needlessly!
  useEffect(() => {
    if (!liveStats) return;
    const downBps = liveStats.traffic.downloadSpeedBps;
    const upBps = liveStats.traffic.uploadSpeedBps;
    setTrafficSamples((prev) => {
      const last = prev[prev.length - 1];
      if (last && last.downBps === 0 && last.upBps === 0 && downBps === 0 && upBps === 0) {
        return prev;
      }
      const next = [...prev, { ts: Date.now(), downBps, upBps }];
      return next.length > 60 ? next.slice(next.length - 60) : next;
    });
  }, [liveStats]);

  // Optional crystalline sound effects + throttled dynamic tray icon/tooltip
  // Never spam Shell_NotifyIconW every 500ms — only push on state change or every 4s!
  useEffect(() => {
    const connState = status?.connectionState ?? 'disconnected';
    const prev = prevConnStateRef.current;

    if (prev && prev !== connState && soundEnabledRef.current) {
      if (connState === 'connected') {
        playConnectSound();
      } else if (connState === 'disconnected' && prev === 'connected') {
        playDisconnectSound();
      }
    }
    prevConnStateRef.current = connState;

    if (nativeMode) {
      const trayState = pausedUntil
        ? 'paused'
        : sidecarStatus?.state === 'failed'
          ? 'error'
          : connState === 'connected'
            ? 'connected'
            : connState === 'connecting' || connState === 'disconnecting'
              ? 'connecting'
              : 'disconnected';

      const nodeText = activeProfile ? activeProfile.name : 'No node';
      const pingText =
        activeProfile?.latencyMs != null ? ` · ${activeProfile.latencyMs}ms` : '';
      const speedText =
        connState === 'connected' && liveStats
          ? ` · ↓ ${(liveStats.traffic.downloadSpeedBps / 1_000_000).toFixed(1)} MB/s`
          : '';
      const tooltip = pausedUntil
        ? `Aether · Paused`
        : connState === 'connected'
          ? `Aether · ${nodeText}${pingText}${speedText}`
          : `Aether · ${connState}`;

      const stateChanged = trayState !== lastTrayStateRef.current;
      const now = Date.now();
      const tooltipStale =
        tooltip !== lastTrayTooltipRef.current &&
        now - lastTrayUpdateAtRef.current >= 4000;

      if (stateChanged || tooltipStale) {
        lastTrayStateRef.current = trayState;
        lastTrayTooltipRef.current = tooltip;
        lastTrayUpdateAtRef.current = now;
        void updateTrayState(trayState, tooltip);
      }
    }
  }, [activeProfile, liveStats, nativeMode, pausedUntil, sidecarStatus?.state, status?.connectionState]);

  // Auto-failover: if active connected node drops out or fails health check, switch to next best
  useEffect(() => {
    if (!prefs.autoFailover || pausedUntil) return;
    const isDrop =
      sidecarStatus?.state === 'failed' ||
      (status?.connectionState === 'connected' && activeProfile?.latencyMs === -1);
    if (isDrop) {
      const now = Date.now();
      if (now - failoverCooldownRef.current > 20_000) {
        failoverCooldownRef.current = now;
        notify('Auto-Failover: switching to best node');
        void selectOptimalAndConnect();
      }
    }
  }, [activeProfile?.latencyMs, notify, pausedUntil, prefs.autoFailover, selectOptimalAndConnect, sidecarStatus?.state, status?.connectionState]);

  // Pause & resume actions
  const pauseFor = useCallback(
    async (minutes: number) => {
      const clamped = Math.max(1, Math.min(240, Math.round(minutes)));
      const wasConnected =
        connStateRef.current === 'connected' ||
        connStateRef.current === 'connecting';
      wasConnectedBeforePauseRef.current = wasConnected;
      setPausedUntil(Date.now() + clamped * 60_000);
      setPauseRemainingSec(clamped * 60);
      notify(`Paused for ${clamped}m`);
      if (wasConnected) {
        await toggleConnection();
      }
    },
    [notify, toggleConnection],
  );

  const resumeFromPause = useCallback(async () => {
    const shouldReconnect = wasConnectedBeforePauseRef.current;
    wasConnectedBeforePauseRef.current = false;
    setPausedUntil(null);
    setPauseRemainingSec(0);
    if (shouldReconnect && connStateRef.current !== 'connected') {
      notify('Resuming VPN');
      await toggleConnection();
    } else {
      notify('Pause cleared');
    }
  }, [notify, toggleConnection]);

  // Countdown tick for pause timer
  useEffect(() => {
    if (!pausedUntil) return;
    const tick = () => {
      const rem = Math.max(0, Math.ceil((pausedUntil - Date.now()) / 1000));
      setPauseRemainingSec(rem);
      if (rem <= 0) {
        void resumeFromPause();
      }
    };
    tick();
    const timer = window.setInterval(tick, 1000);
    return () => window.clearInterval(timer);
  }, [pausedUntil, resumeFromPause]);

  // Wi-Fi SSID polling + rule execution
  useEffect(() => {
    if (!nativeMode) return;
    let active = true;
    const checkWifi = async () => {
      const ssid = await getCurrentWifiSsid();
      if (!active) return;
      setCurrentWifiSsid(ssid);
      if (ssid && ssid !== lastWifiRef.current) {
        lastWifiRef.current = ssid;
        const rule = prefsRef.current.wifiRules.find(
          (r) => r.ssid.toLowerCase() === ssid.toLowerCase(),
        );
        if (rule) {
          if (rule.action === 'disconnect' && connStateRef.current === 'connected') {
            notify(`Wi-Fi ${ssid}: disconnecting`);
            void toggleConnection();
          } else if (rule.action === 'auto-connect' && connStateRef.current !== 'connected') {
            notify(`Wi-Fi ${ssid}: auto-connecting`);
            void selectOptimalAndConnect();
          } else if (rule.action === 'full-tun') {
            notify(`Wi-Fi ${ssid}: enabling TUN`);
            void setModes({ tunEnabled: true });
            if (connStateRef.current !== 'connected') {
              void selectOptimalAndConnect();
            }
          } else if (rule.action === 'bypass-ru') {
            const ruRoute = routes.find((r) =>
              r.name.toLowerCase().includes('ru') || r.name.toLowerCase().includes('russia'),
            );
            if (ruRoute) {
              void setActiveRouteProfile(ruRoute.id);
              notify(`Wi-Fi ${ssid}: switched to ${ruRoute.name}`);
            }
          }
        }
      }
    };
    void checkWifi();
    const timer = window.setInterval(() => void checkWifi(), 15_000);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [
    nativeMode,
    notify,
    routes,
    selectOptimalAndConnect,
    setActiveRouteProfile,
    setModes,
    toggleConnection,
  ]);

  // Listen to native global hotkeys, tray quick actions, and sleep/resume events
  const toggleConnRef = useRef(toggleConnection);
  toggleConnRef.current = toggleConnection;
  const optimalRef = useRef(selectOptimalAndConnect);
  optimalRef.current = selectOptimalAndConnect;
  const pauseForRef = useRef(pauseFor);
  pauseForRef.current = pauseFor;

  useEffect(() => {
    if (!nativeMode) return;
    let active = true;
    const unsubs: Array<() => void> = [];

    const bind = <T,>(ev: string, fn: (payload: T) => void) => {
      void listenEvent<T>(ev, (p) => {
        if (active) fn(p);
      }).then((u) => {
        if (active) unsubs.push(u);
        else u();
      });
    };

    bind('aether://hotkey-toggle', () => void toggleConnRef.current());
    bind('aether://hotkey-optimal', () => void optimalRef.current());
    bind('aether://tray-auto-best', () => void optimalRef.current());
    bind('aether://tray-mini-pill', () => setWindowMode('mini'));
    bind<number>('aether://tray-pause', (mins) => {
      const m = typeof mins === 'number' && mins > 0 ? mins : 15;
      void pauseForRef.current(m);
    });
    bind('aether://system-resumed', () => {
      if (prefsRef.current.resumeReconnect && connStateRef.current === 'connected') {
        notify('System resumed: refreshing tunnel');
        void optimalRef.current();
      }
    });

    return () => {
      active = false;
      for (const u of unsubs) u();
    };
  }, [nativeMode, notify, setWindowMode]);

  // Subscription userinfo fetch (traffic + expiration)
  const refreshSubscriptionInfo = useCallback(
    async (groupId: number, urlOverride?: string) => {
      const targetUrl =
        urlOverride ??
        prefsRef.current.subUrls[groupId] ??
        groups.find((g) => g.id === groupId)?.url;
      if (!targetUrl) return;
      const info = await fetchSubscriptionInfo(targetUrl);
      if (info) {
        setSubscriptionInfo((prev) => ({ ...prev, [groupId]: info }));
      }
    },
    [groups],
  );

  // Auto-fetch userinfo for groups that have known URLs
  useEffect(() => {
    for (const g of groups) {
      if (!g.isSubscription) continue;
      const url = g.url ?? prefs.subUrls[g.id];
      if (url && !subscriptionInfo[g.id]) {
        void refreshSubscriptionInfo(g.id, url);
      }
    }
  }, [groups, prefs.subUrls, refreshSubscriptionInfo, subscriptionInfo]);

  const setAutoFailover = useCallback((enabled: boolean) => {
    setPrefs((p) => ({ ...p, autoFailover: enabled }));
  }, []);

  const setResumeReconnect = useCallback((enabled: boolean) => {
    setPrefs((p) => ({ ...p, resumeReconnect: enabled }));
  }, []);

  const updateAutostart = useCallback(
    async (enabled: boolean, minimized: boolean) => {
      try {
        await nativeSetAutostart(enabled, minimized);
        setAutostartEnabled(enabled);
        setPrefs((p) => ({ ...p, startMinimized: minimized }));
        notify(enabled ? 'Autostart enabled' : 'Autostart disabled');
      } catch (err) {
        notify(err instanceof Error ? err.message : 'Autostart update failed');
      }
    },
    [notify],
  );

  const isFavorite = useCallback(
    (profileId: number) => prefs.favoriteProfileIds.includes(profileId),
    [prefs.favoriteProfileIds],
  );

  const toggleFavorite = useCallback((profileId: number) => {
    setPrefs((p) => ({
      ...p,
      favoriteProfileIds: p.favoriteProfileIds.includes(profileId)
        ? p.favoriteProfileIds.filter((id) => id !== profileId)
        : [...p.favoriteProfileIds, profileId],
    }));
  }, []);

  const addWifiRule = useCallback(
    (ssid: string, action: WifiRuleAction) => {
      const clean = ssid.trim();
      if (!clean) return;
      setPrefs((p) => {
        const filtered = p.wifiRules.filter(
          (r) => r.ssid.toLowerCase() !== clean.toLowerCase(),
        );
        return { ...p, wifiRules: [...filtered, { ssid: clean, action }] };
      });
      notify(`Saved Wi-Fi rule for ${clean}`);
    },
    [notify],
  );

  const removeWifiRule = useCallback((ssid: string) => {
    setPrefs((p) => ({
      ...p,
      wifiRules: p.wifiRules.filter((r) => r.ssid !== ssid),
    }));
  }, []);

  const rememberSubscriptionUrl = useCallback((groupId: number, url: string) => {
    const clean = url.trim();
    if (!clean) return;
    setPrefs((p) => ({
      ...p,
      subUrls: { ...p.subUrls, [groupId]: clean },
    }));
  }, []);

  const openQrShow = useCallback((title: string, shareLink: string) => {
    setQrModal({ open: true, initialMode: 'show', title, shareLink });
  }, []);

  const openQrScan = useCallback(() => {
    setQrModal({ open: true, initialMode: 'scan', title: 'Import QR', shareLink: null });
  }, []);

  const closeQr = useCallback(() => {
    setQrModal((prev) => ({ ...prev, open: false }));
  }, []);

  const pauseLabel = pausedUntil ? formatCountdown(pauseRemainingSec) : null;

  const value = useMemo<FeaturesContextValue>(
    () => ({
      autoFailover: prefs.autoFailover,
      setAutoFailover,
      resumeReconnect: prefs.resumeReconnect,
      setResumeReconnect,
      autostartEnabled,
      startMinimized: prefs.startMinimized,
      updateAutostart,
      favoriteProfileIds: prefs.favoriteProfileIds,
      isFavorite,
      toggleFavorite,
      wifiRules: prefs.wifiRules,
      currentWifiSsid,
      addWifiRule,
      removeWifiRule,
      pausedUntil,
      pauseRemainingSec,
      pauseLabel,
      pauseFor,
      resumeFromPause,
      subscriptionInfo,
      rememberSubscriptionUrl,
      refreshSubscriptionInfo,
      trafficSamples,
      qrModal,
      openQrShow,
      openQrScan,
      closeQr,
    }),
    [
      addWifiRule,
      autostartEnabled,
      closeQr,
      currentWifiSsid,
      isFavorite,
      openQrScan,
      openQrShow,
      pauseFor,
      pauseLabel,
      pauseRemainingSec,
      pausedUntil,
      prefs,
      qrModal,
      refreshSubscriptionInfo,
      rememberSubscriptionUrl,
      removeWifiRule,
      resumeFromPause,
      setAutoFailover,
      setResumeReconnect,
      subscriptionInfo,
      toggleFavorite,
      trafficSamples,
      updateAutostart,
    ],
  );

  return (
    <FeaturesContext.Provider value={value}>{children}</FeaturesContext.Provider>
  );
}

export function useFeatures(): FeaturesContextValue {
  const ctx = useContext(FeaturesContext);
  if (!ctx) throw new Error('useFeatures must be used inside FeaturesProvider');
  return ctx;
}
