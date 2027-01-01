import { androidCall, isAndroidEnv } from '../lib/windowBridge';
import type {
  ActiveConnection,
  AppSettings,
  CoreAdapter,
  CoreEventMap,
  CoreModes,
  CoreStatus,
  LiveStats,
  LogEntry,
  Profile,
  ProfileGroup,
  RouteProfile,
  RouteRule,
  RouteSimple,
  UrlTestJob,
} from './coreAdapter';

type ListenerMap = {
  [K in keyof CoreEventMap]: Set<(payload: CoreEventMap[K]) => void>;
};

type DeepLinkListener = (uri: string) => void;

const deepLinkListeners = new Set<DeepLinkListener>();

function parseEventPayload(payloadJson: string): unknown {
  if (typeof payloadJson !== 'string') return payloadJson;
  if (!payloadJson) return undefined;
  try {
    return JSON.parse(payloadJson) as unknown;
  } catch {
    return payloadJson;
  }
}

class AndroidCoreApi implements CoreAdapter {
  private listeners: ListenerMap = {
    status: new Set(),
    stats: new Set(),
    logs: new Set(),
    urlTest: new Set(),
    connections: new Set(),
  };

  private eventHookBound = false;
  private activeStatus: CoreStatus | null = null;

  private emit<K extends keyof CoreEventMap>(
    event: K,
    payload: CoreEventMap[K],
  ): void {
    for (const listener of this.listeners[event]) {
      listener(payload);
    }
  }

  ensureEventBindings(): void {
    if (typeof window === 'undefined' || this.eventHookBound) return;
    this.eventHookBound = true;

    window.__aetherAndroidEvent = (eventName: string, payloadJson: string) => {
      const payload = parseEventPayload(payloadJson);

      if (eventName === 'status') {
        if (payload && typeof payload === 'object') {
          const status = payload as CoreStatus;
          this.activeStatus = status;
          this.emit('status', status);
        } else if (isAndroidEnv()) {
          void this.getStatus()
            .then((status) => {
              this.activeStatus = status;
              this.emit('status', status);
            })
            .catch(() => {});
        }
        return;
      }

      if (eventName === 'stats') {
        if (payload && typeof payload === 'object') {
          this.emit('stats', payload as LiveStats);
        }
        return;
      }

      if (eventName === 'logs') {
        if (Array.isArray(payload)) {
          for (const entry of payload) {
            if (entry) this.emit('logs', entry as LogEntry);
          }
        } else if (payload && typeof payload === 'object') {
          this.emit('logs', payload as LogEntry);
        }
        return;
      }

      if (eventName === 'urlTest') {
        if (payload && typeof payload === 'object') {
          this.emit('urlTest', payload as UrlTestJob);
        }
        return;
      }

      if (eventName === 'connections') {
        if (Array.isArray(payload)) {
          this.emit('connections', payload as ActiveConnection[]);
        }
        return;
      }

      if (eventName === 'deepLink') {
        const uri =
          typeof payload === 'string'
            ? payload
            : payload &&
                typeof payload === 'object' &&
                'uri' in payload &&
                typeof (payload as { uri?: unknown }).uri === 'string'
              ? (payload as { uri: string }).uri
              : null;
        if (uri) {
          for (const cb of deepLinkListeners) {
            cb(uri);
          }
        }
      }
    };
  }

  async getStatus(): Promise<CoreStatus> {
    this.ensureEventBindings();
    const status = await androidCall<CoreStatus>('getStatus');
    this.activeStatus = status;
    return status;
  }

  async connect(profileId: number): Promise<CoreStatus> {
    this.ensureEventBindings();
    const status = await androidCall<CoreStatus>('connect', { profileId });
    this.activeStatus = status;
    this.emit('status', status);
    return status;
  }

  async disconnect(): Promise<CoreStatus> {
    this.ensureEventBindings();
    const status = await androidCall<CoreStatus>('disconnect');
    this.activeStatus = status;
    this.emit('status', status);
    return status;
  }

  async setModes(modes: Partial<CoreModes>): Promise<CoreModes> {
    this.ensureEventBindings();
    const nextModes = await androidCall<CoreModes>('setModes', { modes });
    if (this.activeStatus) {
      this.activeStatus = { ...this.activeStatus, modes: nextModes };
      this.emit('status', this.activeStatus);
    } else {
      void this.getStatus()
        .then((status) => this.emit('status', status))
        .catch(() => {});
    }
    return nextModes;
  }

  async listGroups(): Promise<ProfileGroup[]> {
    return androidCall<ProfileGroup[]>('listGroups');
  }

  async listProfiles(groupId?: number): Promise<Profile[]> {
    return androidCall<Profile[]>('listProfiles', {
      groupId: groupId ?? null,
    });
  }

  async importProfile(uri: string, groupId?: number): Promise<Profile> {
    return androidCall<Profile>('importProfile', {
      uri,
      groupId: groupId ?? null,
    });
  }

  async deleteProfile(profileId: number): Promise<void> {
    await androidCall<void>('deleteProfile', { profileId });
  }

  async updateSubscription(groupId: number): Promise<ProfileGroup> {
    return androidCall<ProfileGroup>('updateSubscription', { groupId });
  }

  async addGroup(name: string, url?: string): Promise<ProfileGroup> {
    return androidCall<ProfileGroup>('addGroup', {
      name,
      url: url ?? null,
    });
  }

  async deleteGroup(groupId: number): Promise<void> {
    await androidCall<void>('deleteGroup', { groupId });
  }

  async listRouteProfiles(): Promise<RouteProfile[]> {
    return androidCall<RouteProfile[]>('listRouteProfiles');
  }

  async setActiveRouteProfile(routeProfileId: number): Promise<RouteProfile> {
    return androidCall<RouteProfile>('setActiveRouteProfile', {
      routeProfileId,
    });
  }

  async createRouteProfile(
    name: string,
    defaultOutbound = -1,
  ): Promise<RouteProfile> {
    return androidCall<RouteProfile>('createRouteProfile', {
      name,
      defaultOutbound,
    });
  }

  async updateRouteSimple(
    routeProfileId: number,
    simple: Partial<RouteSimple>,
    defaultOutbound?: number,
  ): Promise<RouteProfile> {
    return androidCall<RouteProfile>('updateRouteSimple', {
      routeProfileId,
      simple,
      defaultOutbound: defaultOutbound ?? null,
    });
  }

  async deleteRouteProfile(routeProfileId: number): Promise<void> {
    await androidCall<void>('deleteRouteProfile', { routeProfileId });
  }

  async saveRouteRule(
    routeProfileId: number,
    rule: RouteRule,
  ): Promise<RouteProfile> {
    return androidCall<RouteProfile>('saveRouteRule', {
      routeProfileId,
      rule,
    });
  }

  async updateRuleSets(): Promise<string> {
    return androidCall<string>('updateRuleSets');
  }

  async updateGeoAssets(): Promise<string> {
    return androidCall<string>('updateGeoAssets');
  }

  async startUrlTest(
    profileIds?: number[],
    onProgress?: (job: UrlTestJob) => void,
  ): Promise<UrlTestJob> {
    this.ensureEventBindings();
    const unsub = onProgress
      ? this.subscribe('urlTest', (job) => {
          onProgress(job);
        })
      : null;

    try {
      const finalJob = await androidCall<UrlTestJob>('startUrlTest', {
        profileIds: profileIds ?? null,
      }, 90_000);
      this.emit('urlTest', finalJob);
      return finalJob;
    } finally {
      unsub?.();
    }
  }

  async cancelUrlTest(jobId: string): Promise<void> {
    await androidCall<void>('cancelUrlTest', { jobId });
  }

  async getLiveStats(): Promise<LiveStats> {
    return androidCall<LiveStats>('getLiveStats');
  }

  async listConnections(): Promise<ActiveConnection[]> {
    const connections = await androidCall<ActiveConnection[]>('listConnections');
    this.emit('connections', connections);
    return connections;
  }

  async closeConnection(connectionId: string): Promise<void> {
    await androidCall<void>('closeConnection', { connectionId });
    const connections = await this.listConnections();
    this.emit('connections', connections);
  }

  async getLogs(limit?: number): Promise<LogEntry[]> {
    return androidCall<LogEntry[]>('getLogs', {
      limit: limit ?? null,
    });
  }

  async clearLogs(): Promise<void> {
    await androidCall<void>('clearLogs');
  }

  async getSettings(): Promise<AppSettings> {
    return androidCall<AppSettings>('getSettings');
  }

  async updateSettings(patch: Partial<AppSettings>): Promise<AppSettings> {
    return androidCall<AppSettings>('updateSettings', { patch });
  }

  async registerWarp(): Promise<{ registered: boolean; endpoint: string }> {
    return androidCall<{ registered: boolean; endpoint: string }>('registerWarp');
  }

  async restartCore(): Promise<void> {
    await androidCall<void>('restartCore');
  }

  async exportBackup(): Promise<string> {
    return androidCall<string>('exportBackup');
  }

  async restoreBackup(json: string): Promise<void> {
    await androidCall<void>('restoreBackup', { json });
  }

  subscribe<K extends keyof CoreEventMap>(
    event: K,
    listener: (payload: CoreEventMap[K]) => void,
  ): () => void {
    this.ensureEventBindings();
    const bucket = this.listeners[event];
    bucket.add(listener);
    return () => {
      bucket.delete(listener);
    };
  }
}

export const androidCoreApi = new AndroidCoreApi();

export function onAndroidDeepLink(cb: DeepLinkListener): () => void {
  androidCoreApi.ensureEventBindings();
  deepLinkListeners.add(cb);
  return () => {
    deepLinkListeners.delete(cb);
  };
}
