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
import { getThroneAdapter } from '../api';
import type {
  ActiveConnection,
  AppSettings,
  LiveStats,
  LogEntry,
  Profile,
  ProfileGroup,
  RouteProfile,
  RouteRule,
  RouteSimple,
  SidecarStatusPayload,
  ThroneModes,
  ThroneStatus,
  UrlTestJob,
} from '../api/throneAdapter';
import {
  checkForUpdates as nativeCheckForUpdates,
  checkIsElevated,
  downloadAndInstallUpdate as nativeInstallUpdate,
  getSidecarStatus,
  isTauriEnv,
  listenEvent,
  relaunchAsAdmin as nativeRelaunchAsAdmin,
  setNativeWindowMode,
  type UpdateInfo,
  type UpdateProgress,
  type WindowMode,
} from '../lib/windowBridge';

export type ProTab = 'nodes' | 'routing' | 'subscriptions' | 'logs' | 'appearance' | 'settings';
export type ElevationPromptTarget = 'tun' | 'killSwitch' | null;

const DEEP_LINK_PROXY_SCHEMES = [
  'vless://',
  'vmess://',
  'trojan://',
  'ss://',
  'hysteria2://',
  'hy2://',
  'tuic://',
  'wg://',
];

function extractImportUri(raw: string): string | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  const lower = trimmed.toLowerCase();

  if (DEEP_LINK_PROXY_SCHEMES.some((s) => lower.startsWith(s))) {
    return trimmed;
  }

  if (lower.startsWith('aether://') || lower.startsWith('throne://')) {
    try {
      const parsed = new URL(trimmed);
      const param =
        parsed.searchParams.get('url') ??
        parsed.searchParams.get('uri') ??
        parsed.searchParams.get('link');
      if (param && param.trim()) {
        return param.trim();
      }
    } catch {
      return null;
    }
  }

  return null;
}

export interface AetherContextValue {
  status: ThroneStatus | null;
  liveStats: LiveStats | null;
  profiles: Profile[];
  groups: ProfileGroup[];
  routes: RouteProfile[];
  connections: ActiveConnection[];
  logs: LogEntry[];
  settings: AppSettings | null;
  activeProfile: Profile | null;
  windowMode: WindowMode;
  activeTab: ProTab;
  commandPaletteOpen: boolean;
  testingLatency: boolean;
  selectingOptimal: boolean;
  testingProgress: number;
  pulseTrigger: number;
  normalizedTrafficIntensity: number;
  actionNotice: string | null;
  isElevated: boolean;
  sidecarStatus: SidecarStatusPayload | null;
  elevationPromptFor: ElevationPromptTarget;
  updateInfo: UpdateInfo | null;
  updateProgress: UpdateProgress | null;
  checkingUpdate: boolean;
  installingUpdate: boolean;
  autoCheckUpdates: boolean;

  toggleConnection: () => Promise<void>;
  selectProfile: (profileId: number) => Promise<void>;
  setWindowMode: (mode: WindowMode) => void;
  toggleWindowMode: () => void;
  setActiveTab: (tab: ProTab) => void;
  setCommandPaletteOpen: (open: boolean) => void;
  runLatencyTest: () => Promise<void>;
  selectOptimalAndConnect: () => Promise<void>;
  importProfile: (uri: string, groupId?: number) => Promise<void>;
  deleteProfile: (profileId: number) => Promise<void>;
  setModes: (patch: Partial<ThroneModes>) => Promise<void>;
  setActiveRouteProfile: (routeProfileId: number) => Promise<void>;
  createRouteProfile: (name: string, defaultOutbound?: number) => Promise<RouteProfile | null>;
  updateRouteSimple: (
    routeProfileId: number,
    simple: Partial<RouteSimple>,
    defaultOutbound?: number,
  ) => Promise<RouteProfile | null>;
  deleteRouteProfile: (routeProfileId: number) => Promise<void>;
  toggleRouteRule: (routeProfileId: number, ruleId: string) => Promise<void>;
  saveRouteRule: (routeProfileId: number, rule: RouteRule) => Promise<void>;
  updateRuleSets: () => Promise<void>;
  updateGeoAssets: () => Promise<void>;
  closeConnection: (connectionId: string) => Promise<void>;
  updateSubscription: (groupId: number) => Promise<void>;
  syncAllSubscriptions: () => Promise<void>;
  addGroup: (name: string, url?: string) => Promise<void>;
  deleteGroup: (groupId: number) => Promise<void>;
  clearLogs: () => Promise<void>;
  updateSettings: (patch: Partial<AppSettings>) => Promise<void>;
  registerWarp: () => Promise<void>;
  restartCore: () => Promise<void>;
  exportBackup: () => Promise<string>;
  restoreBackup: (json: string) => Promise<void>;
  relaunchAsAdmin: () => Promise<void>;
  clearElevationPrompt: () => void;
  checkForUpdates: () => Promise<void>;
  installUpdate: () => Promise<void>;
  setAutoCheckUpdates: (enabled: boolean) => void;
  notify: (message: string) => void;
}

const AetherContext = createContext<AetherContextValue | null>(null);

export function formatUptime(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  const hrs = Math.floor(s / 3600);
  const mins = Math.floor((s % 3600) / 60);
  const secs = s % 60;
  return `${String(hrs).padStart(2, '0')}:${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
}

export function formatSpeedMBs(bytesPerSec: number): string {
  if (bytesPerSec <= 0) return '0.0 MB/s';
  if (bytesPerSec >= 1_000_000) {
    return `${(bytesPerSec / 1_000_000).toFixed(1)} MB/s`;
  }
  return `${(bytesPerSec / 1_000).toFixed(0)} KB/s`;
}

export function getLatencyDotColor(latencyMs: number | null): string {
  if (latencyMs === null) return 'var(--status-idle)';
  if (latencyMs < 100) return 'var(--status-low)';
  if (latencyMs <= 220) return 'var(--status-mid)';
  return 'var(--status-high)';
}

export function AetherProvider({ children }: { children: ReactNode }) {
  const api = useMemo(() => getThroneAdapter(), []);
  const nativeMode = isTauriEnv();

  const [status, setStatus] = useState<ThroneStatus | null>(null);
  const [liveStats, setLiveStats] = useState<LiveStats | null>(null);
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [groups, setGroups] = useState<ProfileGroup[]>([]);
  const [routes, setRoutes] = useState<RouteProfile[]>([]);
  const [connections, setConnections] = useState<ActiveConnection[]>([]);
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [windowMode, setWindowModeState] = useState<WindowMode>('compact');
  const [activeTab, setActiveTab] = useState<ProTab>('nodes');
  const [commandPaletteOpen, setCommandPaletteOpen] = useState(false);
  const [testingLatency, setTestingLatency] = useState(false);
  const [selectingOptimal, setSelectingOptimal] = useState(false);
  const [testingProgress, setTestingProgress] = useState(0);
  const [pulseTrigger, setPulseTrigger] = useState(0);
  const [actionNotice, setActionNotice] = useState<string | null>(null);
  const [isElevated, setIsElevated] = useState<boolean>(!nativeMode);
  const [sidecarStatus, setSidecarStatus] =
    useState<SidecarStatusPayload | null>(null);
  const [elevationPromptFor, setElevationPromptFor] =
    useState<ElevationPromptTarget>(null);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [updateProgress, setUpdateProgress] = useState<UpdateProgress | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [autoCheckUpdates, setAutoCheckUpdatesState] = useState<boolean>(() => {
    try {
      const saved = window.localStorage.getItem('aether.autoCheckUpdates');
      return saved === null ? true : saved === 'true';
    } catch {
      return true;
    }
  });
  const autoCheckUpdatesRef = useRef(autoCheckUpdates);
  autoCheckUpdatesRef.current = autoCheckUpdates;

  const noticeTimerRef = useRef<number | null>(null);
  const toggleConnectionRef = useRef<() => Promise<void>>(async () => {});
  const importProfileRef = useRef<(uri: string, groupId?: number) => Promise<void>>(
    async () => {},
  );

  const notify = useCallback((message: string) => {
    setActionNotice(message);
    if (noticeTimerRef.current !== null) {
      window.clearTimeout(noticeTimerRef.current);
    }
    noticeTimerRef.current = window.setTimeout(() => {
      setActionNotice(null);
      noticeTimerRef.current = null;
    }, 2400);
  }, []);

  const hydrateAll = useCallback(
    async (isCancelled?: () => boolean) => {
      const results = await Promise.allSettled([
        api.getStatus(),
        api.listProfiles(),
        api.listGroups(),
        api.listRouteProfiles(),
        api.listConnections(),
        api.getLogs(150),
        api.getSettings(),
      ]);
      if (isCancelled?.()) return;

      const [sRes, pRes, gRes, rRes, cRes, lRes, cfgRes] = results;
      if (sRes.status === 'fulfilled') {
        setStatus(sRes.value);
        setLiveStats(sRes.value.liveStats);
      }
      if (pRes.status === 'fulfilled') setProfiles(pRes.value);
      if (gRes.status === 'fulfilled') setGroups(gRes.value);
      if (rRes.status === 'fulfilled') setRoutes(rRes.value);
      if (cRes.status === 'fulfilled') setConnections(cRes.value);
      if (lRes.status === 'fulfilled') setLogs(lRes.value);
      if (cfgRes.status === 'fulfilled') setSettings(cfgRes.value);
    },
    [api],
  );

  useEffect(() => {
    let active = true;
    const isCancelled = () => !active;

    void hydrateAll(isCancelled);

    if (nativeMode) {
      void checkIsElevated().then((elevated) => {
        if (active) setIsElevated(elevated);
      });
      void getSidecarStatus().then((sc) => {
        if (active && sc) setSidecarStatus(sc);
      });
    }

    const unsubStatus = api.subscribe('status', (next) => {
      setStatus(next);
      setLiveStats(next.liveStats);
    });
    const unsubStats = api.subscribe('stats', setLiveStats);
    const unsubLogs = api.subscribe('logs', (entry) => {
      setLogs((prev) => [...prev.slice(-249), entry]);
    });
    const unsubConns = api.subscribe('connections', setConnections);
    const unsubTest = api.subscribe('urlTest', (job: UrlTestJob) => {
      const pct = job.totalCount > 0 ? job.completedCount / job.totalCount : 0;
      setTestingProgress(pct);
      if (job.results.length > 0) {
        setProfiles((prev) =>
          prev.map((profile) => {
            const match = job.results.find((res) => res.profileId === profile.id);
            return match ? { ...profile, latencyMs: match.latencyMs } : profile;
          }),
        );
      }
    });

    const nativeUnsubs: Array<() => void> = [];
    if (nativeMode) {
      void listenEvent<SidecarStatusPayload>('aether://core-status', (sc) => {
        if (!active || !sc) return;
        setSidecarStatus(sc);
        if (sc.state === 'running') {
          void hydrateAll(isCancelled);
        } else if (sc.state === 'failed' && sc.lastError) {
          notify(`Core error: ${sc.lastError}`);
        }
      }).then((fn) => {
        if (active) nativeUnsubs.push(fn);
        else fn();
      });

      void listenEvent<string[] | { changes?: string[] }>(
        'aether://events',
        (payload) => {
          if (!active) return;
          const changes = Array.isArray(payload)
            ? payload
            : Array.isArray(payload?.changes)
              ? payload.changes
              : [];
          const has = (topic: string) =>
            changes.length === 0 || changes.includes(topic);

          if (has('profiles')) {
            void api.listProfiles().then((p) => active && setProfiles(p)).catch(() => {});
          }
          if (has('groups')) {
            void api.listGroups().then((g) => active && setGroups(g)).catch(() => {});
          }
          if (has('status')) {
            void api.listRouteProfiles().then((r) => active && setRoutes(r)).catch(() => {});
          }
          if (has('settings')) {
            void api.getSettings().then((cfg) => active && setSettings(cfg)).catch(() => {});
          }
        },
      ).then((fn) => {
        if (active) nativeUnsubs.push(fn);
        else fn();
      });

      void listenEvent<unknown>('aether://tray-toggle-connection', () => {
        if (!active) return;
        void toggleConnectionRef.current();
      }).then((fn) => {
        if (active) nativeUnsubs.push(fn);
        else fn();
      });

      void listenEvent<string>('aether://deep-link', (rawUri) => {
        if (!active || typeof rawUri !== 'string') return;
        const uri = extractImportUri(rawUri);
        if (!uri) {
          notify('Opened Aether');
          return;
        }
        void importProfileRef.current(uri).catch((err) => {
          const msg = err instanceof Error ? err.message : 'Deep-link import failed';
          notify(msg);
        });
      }).then((fn) => {
        if (active) nativeUnsubs.push(fn);
        else fn();
      });

      void listenEvent<UpdateInfo>('aether://update-available', (info) => {
        if (!active || !info || !autoCheckUpdatesRef.current) return;
        setUpdateInfo(info);
        if (info.updateAvailable && info.latestVersion) {
          notify(`Update v${info.latestVersion} available`);
        }
      }).then((fn) => {
        if (active) nativeUnsubs.push(fn);
        else fn();
      });

      void listenEvent<UpdateProgress>('aether://update-progress', (prog) => {
        if (!active || !prog) return;
        setUpdateProgress(prog);
      }).then((fn) => {
        if (active) nativeUnsubs.push(fn);
        else fn();
      });
    }

    return () => {
      active = false;
      if (noticeTimerRef.current !== null) window.clearTimeout(noticeTimerRef.current);
      unsubStatus();
      unsubStats();
      unsubLogs();
      unsubConns();
      unsubTest();
      for (const fn of nativeUnsubs) fn();
    };
  }, [api, hydrateAll, nativeMode, notify]);

  // Poll live connections in Tauri while viewing the Routing (Connections) tab and connected.
  useEffect(() => {
    if (
      !nativeMode ||
      windowMode !== 'pro' ||
      activeTab !== 'routing' ||
      status?.connectionState !== 'connected'
    ) {
      return;
    }

    let cancelled = false;
    const poll = () => {
      void api
        .listConnections()
        .then((next) => {
          if (!cancelled) setConnections(next);
        })
        .catch(() => {});
    };
    poll();
    const timer = window.setInterval(poll, 1500);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [activeTab, api, nativeMode, status?.connectionState, windowMode]);

  const setWindowMode = useCallback((mode: WindowMode) => {
    setWindowModeState(mode);
    void setNativeWindowMode(mode);
  }, []);

  const toggleWindowMode = useCallback(() => {
    setWindowModeState((prev) => {
      const next: WindowMode = prev === 'compact' ? 'pro' : 'compact';
      void setNativeWindowMode(next);
      return next;
    });
  }, []);

  const activeProfile = useMemo(() => {
    if (!profiles.length) return null;
    if (status?.activeProfileId !== null && status?.activeProfileId !== undefined) {
      return profiles.find((p) => p.id === status.activeProfileId) ?? profiles[0];
    }
    return profiles[0];
  }, [profiles, status?.activeProfileId]);

  const normalizedTrafficIntensity = useMemo(() => {
    if (status?.connectionState !== 'connected' || !liveStats) return 0;
    const totalBps = liveStats.traffic.downloadSpeedBps + liveStats.traffic.uploadSpeedBps;
    const kbps = totalBps / 1000;
    return Math.min(1, Math.max(0, Math.log10(1 + kbps) / 5.0));
  }, [liveStats, status?.connectionState]);

  const toggleConnection = useCallback(async () => {
    if (!status) return;
    if (status.connectionState === 'connecting' || status.connectionState === 'disconnecting') {
      return;
    }
    if (status.connectionState === 'connected') {
      setPulseTrigger((n) => n + 1);
      try {
        await api.disconnect();
      } catch (err) {
        notify(err instanceof Error ? err.message : 'Disconnect failed');
      }
    } else if (activeProfile) {
      setPulseTrigger((n) => n + 1);
      try {
        await api.connect(activeProfile.id);
      } catch (err) {
        notify(err instanceof Error ? err.message : 'Connection failed');
      }
    } else {
      setActiveTab('nodes');
      if (windowMode === 'compact') {
        setWindowMode('pro');
      }
      notify('Import a server first');
    }
  }, [activeProfile, api, notify, setWindowMode, status, windowMode]);

  useEffect(() => {
    toggleConnectionRef.current = toggleConnection;
  }, [toggleConnection]);

  const selectProfile = useCallback(
    async (profileId: number) => {
      const target = profiles.find((p) => p.id === profileId);
      if (!target) return;
      if (status?.connectionState === 'connected' || status?.connectionState === 'connecting') {
        setPulseTrigger((n) => n + 1);
        try {
          await api.connect(profileId);
        } catch (err) {
          notify(err instanceof Error ? err.message : 'Failed to switch node');
        }
      } else {
        setStatus((prev) => (prev ? { ...prev, activeProfileId: profileId } : prev));
        notify(`Selected ${target.name}`);
      }
    },
    [api, notify, profiles, status?.connectionState],
  );

  const runLatencyTest = useCallback(async () => {
    if (testingLatency || selectingOptimal) return;
    setTestingLatency(true);
    setTestingProgress(0);
    try {
      await api.startUrlTest();
      const refreshed = await api.listProfiles();
      setProfiles(refreshed);
      notify('Latency sweep complete');
    } catch (err) {
      notify(err instanceof Error ? err.message : 'Latency test failed');
    } finally {
      setTestingLatency(false);
    }
  }, [api, notify, selectingOptimal, testingLatency]);

  const selectOptimalAndConnect = useCallback(async () => {
    if (selectingOptimal || testingLatency) return;
    if (profiles.length === 0) {
      setActiveTab('nodes');
      if (windowMode === 'compact') {
        setWindowMode('pro');
      }
      notify('Import a server or subscription first');
      return;
    }

    setSelectingOptimal(true);
    setTestingLatency(true);
    setTestingProgress(0);
    notify('Testing all servers...');

    try {
      await api.startUrlTest();
      const refreshed = await api.listProfiles();
      setProfiles(refreshed);

      const reachable = refreshed.filter(
        (p) => p.latencyMs !== null && p.latencyMs > 0,
      );
      if (reachable.length === 0) {
        notify('No reachable servers found');
        return;
      }

      reachable.sort(
        (a, b) => (a.latencyMs ?? 99999) - (b.latencyMs ?? 99999),
      );
      const best = reachable[0];

      setPulseTrigger((n) => n + 1);
      await api.connect(best.id);
      notify(`Optimal: ${best.name} (${best.latencyMs}ms)`);
    } catch (err) {
      notify(
        err instanceof Error ? err.message : 'Auto-select failed',
      );
    } finally {
      setSelectingOptimal(false);
      setTestingLatency(false);
    }
  }, [
    api,
    notify,
    profiles.length,
    selectingOptimal,
    setWindowMode,
    testingLatency,
    windowMode,
  ]);

  const importProfile = useCallback(
    async (uri: string, groupId?: number) => {
      await api.importProfile(uri, groupId);
      const [nextProfiles, nextGroups] = await Promise.all([
        api.listProfiles(),
        api.listGroups(),
      ]);
      setProfiles(nextProfiles);
      setGroups(nextGroups);
      notify('Profile imported');
    },
    [api, notify],
  );

  useEffect(() => {
    importProfileRef.current = importProfile;
  }, [importProfile]);

  const deleteProfile = useCallback(
    async (profileId: number) => {
      try {
        await api.deleteProfile(profileId);
        const [nextProfiles, nextGroups] = await Promise.all([
          api.listProfiles(),
          api.listGroups(),
        ]);
        setProfiles(nextProfiles);
        setGroups(nextGroups);
        notify('Profile removed');
      } catch (err) {
        notify(err instanceof Error ? err.message : 'Could not remove profile');
      }
    },
    [api, notify],
  );

  const setModes = useCallback(
    async (patch: Partial<ThroneModes>) => {
      if (nativeMode && !isElevated && patch.tunEnabled === true) {
        setElevationPromptFor('tun');
        return;
      }
      if (patch.tunEnabled !== undefined) {
        setElevationPromptFor((prev) => (prev === 'tun' ? null : prev));
      }
      try {
        await api.setModes(patch);
      } catch (err) {
        notify(err instanceof Error ? err.message : 'Failed to update mode');
      }
    },
    [api, isElevated, nativeMode, notify],
  );

  const setActiveRouteProfile = useCallback(
    async (routeProfileId: number) => {
      try {
        await api.setActiveRouteProfile(routeProfileId);
        setRoutes(await api.listRouteProfiles());
      } catch (err) {
        notify(err instanceof Error ? err.message : 'Failed to switch route');
      }
    },
    [api, notify],
  );

  const createRouteProfile = useCallback(
    async (name: string, defaultOutbound = -1): Promise<RouteProfile | null> => {
      try {
        const created = await api.createRouteProfile(name, defaultOutbound);
        await api.setActiveRouteProfile(created.id);
        setRoutes(await api.listRouteProfiles());
        notify(`Created route "${created.name}"`);
        return created;
      } catch (err) {
        notify(err instanceof Error ? err.message : 'Failed to create route');
        return null;
      }
    },
    [api, notify],
  );

  const updateRouteSimple = useCallback(
    async (
      routeProfileId: number,
      simple: Partial<RouteSimple>,
      defaultOutbound?: number,
    ): Promise<RouteProfile | null> => {
      try {
        const updated = await api.updateRouteSimple(
          routeProfileId,
          simple,
          defaultOutbound,
        );
        setRoutes(await api.listRouteProfiles());
        notify('Routing rules saved');
        return updated;
      } catch (err) {
        notify(err instanceof Error ? err.message : 'Failed to save routing rules');
        throw err;
      }
    },
    [api, notify],
  );

  const deleteRouteProfile = useCallback(
    async (routeProfileId: number) => {
      try {
        await api.deleteRouteProfile(routeProfileId);
        setRoutes(await api.listRouteProfiles());
        notify('Route profile deleted');
      } catch (err) {
        notify(err instanceof Error ? err.message : 'Cannot delete route profile');
      }
    },
    [api, notify],
  );

  const toggleRouteRule = useCallback(
    async (routeProfileId: number, ruleId: string) => {
      const profile = routes.find((r) => r.id === routeProfileId);
      const rule = profile?.rules.find((item) => item.id === ruleId);
      if (!rule) return;
      try {
        await api.saveRouteRule(routeProfileId, { ...rule, enabled: !rule.enabled });
        setRoutes(await api.listRouteProfiles());
      } catch (err) {
        notify(err instanceof Error ? err.message : 'Failed to update rule');
      }
    },
    [api, notify, routes],
  );

  const saveRouteRule = useCallback(
    async (routeProfileId: number, rule: RouteRule) => {
      try {
        await api.saveRouteRule(routeProfileId, rule);
        setRoutes(await api.listRouteProfiles());
        notify(`Saved rule ${rule.name}`);
      } catch (err) {
        notify(err instanceof Error ? err.message : 'Failed to save rule');
      }
    },
    [api, notify],
  );

  const updateRuleSets = useCallback(async () => {
    try {
      const msg = await api.updateRuleSets();
      notify(msg);
    } catch (err) {
      notify(err instanceof Error ? err.message : 'Rule-set update failed');
    }
  }, [api, notify]);

  const updateGeoAssets = useCallback(async () => {
    try {
      const msg = await api.updateGeoAssets();
      notify(msg);
    } catch (err) {
      notify(err instanceof Error ? err.message : 'Geo asset update failed');
    }
  }, [api, notify]);

  const closeConnection = useCallback(
    async (connectionId: string) => {
      try {
        await api.closeConnection(connectionId);
      } catch (err) {
        notify(err instanceof Error ? err.message : 'Failed to close connection');
      }
    },
    [api, notify],
  );

  const updateSubscription = useCallback(
    async (groupId: number) => {
      try {
        await api.updateSubscription(groupId);
        const [nextGroups, nextProfiles] = await Promise.all([
          api.listGroups(),
          api.listProfiles(),
        ]);
        setGroups(nextGroups);
        setProfiles(nextProfiles);
        notify('Subscription updated');
      } catch (err) {
        notify(err instanceof Error ? err.message : 'Subscription update failed');
      }
    },
    [api, notify],
  );

  const syncAllSubscriptions = useCallback(async () => {
    const subs = groups.filter((g) => g.isSubscription);
    for (const sub of subs) {
      try {
        await api.updateSubscription(sub.id);
      } catch {
        // Continue syncing remaining subscriptions.
      }
    }
    const [nextGroups, nextProfiles] = await Promise.all([
      api.listGroups(),
      api.listProfiles(),
    ]);
    setGroups(nextGroups);
    setProfiles(nextProfiles);
    notify(subs.length ? `Synced ${subs.length} subscription(s)` : 'No remote subscriptions');
  }, [api, groups, notify]);

  const addGroup = useCallback(
    async (name: string, url?: string) => {
      try {
        await api.addGroup(name, url);
        const [nextGroups, nextProfiles] = await Promise.all([
          api.listGroups(),
          api.listProfiles(),
        ]);
        setGroups(nextGroups);
        setProfiles(nextProfiles);
        notify(`Added ${name}`);
      } catch (err) {
        notify(err instanceof Error ? err.message : 'Failed to add group');
      }
    },
    [api, notify],
  );

  const deleteGroup = useCallback(
    async (groupId: number) => {
      try {
        await api.deleteGroup(groupId);
        const [nextGroups, nextProfiles] = await Promise.all([
          api.listGroups(),
          api.listProfiles(),
        ]);
        setGroups(nextGroups);
        setProfiles(nextProfiles);
        notify('Group deleted');
      } catch (err) {
        notify(err instanceof Error ? err.message : 'Failed to delete group');
      }
    },
    [api, notify],
  );

  const clearLogs = useCallback(async () => {
    try {
      await api.clearLogs();
      setLogs([]);
      notify('Logs cleared');
    } catch (err) {
      notify(err instanceof Error ? err.message : 'Failed to clear logs');
    }
  }, [api, notify]);

  const updateSettings = useCallback(
    async (patch: Partial<AppSettings>) => {
      if (nativeMode && !isElevated && patch.killSwitch === true) {
        setElevationPromptFor('killSwitch');
        return;
      }
      if (patch.killSwitch !== undefined) {
        setElevationPromptFor((prev) => (prev === 'killSwitch' ? null : prev));
      }
      try {
        const updated = await api.updateSettings(patch);
        setSettings(updated);
      } catch (err) {
        notify(err instanceof Error ? err.message : 'Failed to update settings');
      }
    },
    [api, isElevated, nativeMode, notify],
  );

  const registerWarp = useCallback(async () => {
    try {
      await api.registerWarp();
      setSettings(await api.getSettings());
      notify('Cloudflare WARP registered');
    } catch (err) {
      notify(err instanceof Error ? err.message : 'WARP registration failed');
    }
  }, [api, notify]);

  const restartCore = useCallback(async () => {
    try {
      await api.restartCore();
      await hydrateAll();
      notify('Core restarted');
    } catch (err) {
      notify(err instanceof Error ? err.message : 'Core restart failed');
    }
  }, [api, hydrateAll, notify]);

  const exportBackup = useCallback(async () => {
    const json = await api.exportBackup();
    notify('Backup snapshot ready');
    return json;
  }, [api, notify]);

  const restoreBackup = useCallback(
    async (json: string) => {
      await api.restoreBackup(json);
      setSettings(await api.getSettings());
      notify('Snapshot restored');
    },
    [api, notify],
  );

  const relaunchAsAdmin = useCallback(async () => {
    try {
      await nativeRelaunchAsAdmin();
    } catch (err) {
      notify(err instanceof Error ? err.message : 'Elevation cancelled');
    }
  }, [notify]);

  const clearElevationPrompt = useCallback(() => {
    setElevationPromptFor(null);
  }, []);

  const setAutoCheckUpdates = useCallback((enabled: boolean) => {
    setAutoCheckUpdatesState(enabled);
    try {
      window.localStorage.setItem('aether.autoCheckUpdates', String(enabled));
    } catch {
      // Ignore storage errors
    }
  }, []);

  const checkForUpdates = useCallback(async () => {
    if (checkingUpdate) return;
    setCheckingUpdate(true);
    try {
      const info = await nativeCheckForUpdates();
      setUpdateInfo(info);
      if (info.statusMessage) {
        notify(info.statusMessage);
      }
    } catch (err) {
      notify(err instanceof Error ? err.message : 'Update check failed');
    } finally {
      setCheckingUpdate(false);
    }
  }, [checkingUpdate, notify]);

  const installUpdate = useCallback(async () => {
    if (installingUpdate) return;
    setInstallingUpdate(true);
    setUpdateProgress({
      stage: 'downloading',
      downloadedBytes: 0,
      totalBytes: updateInfo?.assetSizeBytes ?? 0,
      percent: 0,
      message: 'Starting download...',
    });
    try {
      await nativeInstallUpdate();
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Update failed';
      setUpdateProgress({
        stage: 'error',
        downloadedBytes: 0,
        totalBytes: 0,
        percent: 0,
        message: msg,
      });
      notify(msg);
      setInstallingUpdate(false);
    }
  }, [installingUpdate, notify, updateInfo?.assetSizeBytes]);

  const value = useMemo<AetherContextValue>(
    () => ({
      status,
      liveStats,
      profiles,
      groups,
      routes,
      connections,
      logs,
      settings,
      activeProfile,
      windowMode,
      activeTab,
      commandPaletteOpen,
      testingLatency,
      selectingOptimal,
      testingProgress,
      pulseTrigger,
      normalizedTrafficIntensity,
      actionNotice,
      isElevated,
      sidecarStatus,
      elevationPromptFor,
      updateInfo,
      updateProgress,
      checkingUpdate,
      installingUpdate,
      autoCheckUpdates,
      toggleConnection,
      selectProfile,
      setWindowMode,
      toggleWindowMode,
      setActiveTab,
      setCommandPaletteOpen,
      runLatencyTest,
      selectOptimalAndConnect,
      importProfile,
      deleteProfile,
      setModes,
      setActiveRouteProfile,
      createRouteProfile,
      updateRouteSimple,
      deleteRouteProfile,
      toggleRouteRule,
      saveRouteRule,
      updateRuleSets,
      updateGeoAssets,
      closeConnection,
      updateSubscription,
      syncAllSubscriptions,
      addGroup,
      deleteGroup,
      clearLogs,
      updateSettings,
      registerWarp,
      restartCore,
      exportBackup,
      restoreBackup,
      relaunchAsAdmin,
      clearElevationPrompt,
      checkForUpdates,
      installUpdate,
      setAutoCheckUpdates,
      notify,
    }),
    [
      status,
      liveStats,
      profiles,
      groups,
      routes,
      connections,
      logs,
      settings,
      activeProfile,
      windowMode,
      activeTab,
      commandPaletteOpen,
      testingLatency,
      selectingOptimal,
      testingProgress,
      pulseTrigger,
      normalizedTrafficIntensity,
      actionNotice,
      isElevated,
      sidecarStatus,
      elevationPromptFor,
      updateInfo,
      updateProgress,
      checkingUpdate,
      installingUpdate,
      autoCheckUpdates,
      toggleConnection,
      selectProfile,
      setWindowMode,
      toggleWindowMode,
      runLatencyTest,
      selectOptimalAndConnect,
      importProfile,
      deleteProfile,
      setModes,
      setActiveRouteProfile,
      createRouteProfile,
      updateRouteSimple,
      deleteRouteProfile,
      toggleRouteRule,
      saveRouteRule,
      updateRuleSets,
      updateGeoAssets,
      closeConnection,
      updateSubscription,
      syncAllSubscriptions,
      addGroup,
      deleteGroup,
      clearLogs,
      updateSettings,
      registerWarp,
      restartCore,
      exportBackup,
      restoreBackup,
      relaunchAsAdmin,
      clearElevationPrompt,
      checkForUpdates,
      installUpdate,
      setAutoCheckUpdates,
      notify,
    ],
  );

  return <AetherContext.Provider value={value}>{children}</AetherContext.Provider>;
}

export function useAether(): AetherContextValue {
  const ctx = useContext(AetherContext);
  if (!ctx) throw new Error('useAether must be used inside AetherProvider');
  return ctx;
}
