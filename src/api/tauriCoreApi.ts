import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { isTauriEnv } from '../lib/windowBridge';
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
  CoreAdapter,
  CoreEventMap,
  CoreModes,
  CoreStatus,
  UrlTestJob,
} from './coreAdapter';

type ListenerMap = {
  [K in keyof CoreEventMap]: Set<(payload: CoreEventMap[K]) => void>;
};

class TauriCoreApi implements CoreAdapter {
  private listeners: ListenerMap = {
    status: new Set(),
    stats: new Set(),
    logs: new Set(),
    urlTest: new Set(),
    connections: new Set(),
  };

  private eventBindingsPromise: Promise<void> | null = null;
  private unlistenFns: UnlistenFn[] = [];
  private activeStatus: CoreStatus | null = null;

  private emit<K extends keyof CoreEventMap>(
    event: K,
    payload: CoreEventMap[K],
  ): void {
    for (const listener of this.listeners[event]) {
      listener(payload);
    }
  }

  private ensureEventBindings(): void {
    if (!isTauriEnv() || this.eventBindingsPromise) return;

    this.eventBindingsPromise = (async () => {
      try {
        const unlistenEvents = await listen<string[] | { changes?: string[] }>(
          'aether://events',
          (evt) => {
            const payload = evt.payload;
            const changes = Array.isArray(payload)
              ? payload
              : Array.isArray(payload?.changes)
                ? payload.changes
                : [];
            if (changes.length === 0 || changes.includes('status')) {
              void this.getStatus()
                .then((status) => {
                  this.activeStatus = status;
                  this.emit('status', status);
                })
                .catch(() => {
                  // Ignore transient errors while sidecar restarts.
                });
            }
          },
        );

        const unlistenLogs = await listen<LogEntry | LogEntry[]>(
          'aether://logs',
          (evt) => {
            const payload = evt.payload;
            if (Array.isArray(payload)) {
              for (const entry of payload) {
                this.emit('logs', entry);
              }
            } else if (payload) {
              this.emit('logs', payload);
            }
          },
        );

        const unlistenStats = await listen<LiveStats>('aether://stats', (evt) => {
          if (evt.payload) {
            this.emit('stats', evt.payload);
          }
        });

        const unlistenUrlTest = await listen<UrlTestJob>(
          'aether://url-test',
          (evt) => {
            if (evt.payload) {
              this.emit('urlTest', evt.payload);
            }
          },
        );

        const unlistenConnections = await listen<ActiveConnection[]>(
          'aether://connections',
          (evt) => {
            if (Array.isArray(evt.payload)) {
              this.emit('connections', evt.payload);
            }
          },
        );

        const unlistenCoreStatus = await listen<SidecarStatusPayload>(
          'aether://core-status',
          (evt) => {
            if (evt.payload?.state === 'running') {
              void this.getStatus()
                .then((status) => {
                  this.activeStatus = status;
                  this.emit('status', status);
                })
                .catch(() => {
                  // Ignore while RPC finishes coming up.
                });
            }
          },
        );

        this.unlistenFns.push(
          unlistenEvents,
          unlistenLogs,
          unlistenStats,
          unlistenUrlTest,
          unlistenConnections,
          unlistenCoreStatus,
        );
      } catch (err) {
        this.eventBindingsPromise = null;
        console.warn('[Aether] Failed to subscribe to Tauri events:', err);
      }
    })();
  }

  async getStatus(): Promise<CoreStatus> {
    this.ensureEventBindings();
    const status = await invoke<CoreStatus>('core_get_status');
    this.activeStatus = status;
    return status;
  }

  async connect(profileId: number): Promise<CoreStatus> {
    this.ensureEventBindings();
    const status = await invoke<CoreStatus>('core_connect', { profileId });
    this.activeStatus = status;
    this.emit('status', status);
    return status;
  }

  async disconnect(): Promise<CoreStatus> {
    this.ensureEventBindings();
    const status = await invoke<CoreStatus>('core_disconnect');
    this.activeStatus = status;
    this.emit('status', status);
    return status;
  }

  async setModes(modes: Partial<CoreModes>): Promise<CoreModes> {
    this.ensureEventBindings();
    const nextModes = await invoke<CoreModes>('core_set_modes', { modes });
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
    return invoke<ProfileGroup[]>('core_list_groups');
  }

  async listProfiles(groupId?: number): Promise<Profile[]> {
    return invoke<Profile[]>('core_list_profiles', {
      groupId: groupId ?? null,
    });
  }

  async importProfile(uri: string, groupId?: number): Promise<Profile> {
    return invoke<Profile>('core_import_profile', {
      uri,
      groupId: groupId ?? null,
    });
  }

  async deleteProfile(profileId: number): Promise<void> {
    await invoke<void>('core_delete_profile', { profileId });
  }

  async updateSubscription(groupId: number): Promise<ProfileGroup> {
    return invoke<ProfileGroup>('core_update_subscription', { groupId });
  }

  async addGroup(name: string, url?: string): Promise<ProfileGroup> {
    return invoke<ProfileGroup>('core_add_group', {
      name,
      url: url ?? null,
    });
  }

  async deleteGroup(groupId: number): Promise<void> {
    await invoke<void>('core_delete_group', { groupId });
  }

  async listRouteProfiles(): Promise<RouteProfile[]> {
    return invoke<RouteProfile[]>('core_list_route_profiles');
  }

  async setActiveRouteProfile(routeProfileId: number): Promise<RouteProfile> {
    return invoke<RouteProfile>('core_set_active_route_profile', {
      routeProfileId,
    });
  }

  async createRouteProfile(
    name: string,
    defaultOutbound = -1,
  ): Promise<RouteProfile> {
    return invoke<RouteProfile>('core_create_route_profile', {
      name,
      defaultOutbound,
    });
  }

  async updateRouteSimple(
    routeProfileId: number,
    simple: Partial<RouteSimple>,
    defaultOutbound?: number,
  ): Promise<RouteProfile> {
    return invoke<RouteProfile>('core_update_route_simple', {
      routeProfileId,
      simple,
      defaultOutbound: defaultOutbound ?? null,
    });
  }

  async deleteRouteProfile(routeProfileId: number): Promise<void> {
    await invoke<void>('core_delete_route_profile', { routeProfileId });
  }

  async saveRouteRule(
    routeProfileId: number,
    rule: RouteRule,
  ): Promise<RouteProfile> {
    return invoke<RouteProfile>('core_save_route_rule', {
      routeProfileId,
      rule,
    });
  }

  async updateRuleSets(): Promise<string> {
    return invoke<string>('core_update_rule_sets');
  }

  async updateGeoAssets(): Promise<string> {
    return invoke<string>('core_update_geo_assets');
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
      const finalJob = await invoke<UrlTestJob>('core_start_url_test', {
        profileIds: profileIds ?? null,
      });
      this.emit('urlTest', finalJob);
      return finalJob;
    } finally {
      unsub?.();
    }
  }

  async cancelUrlTest(jobId: string): Promise<void> {
    await invoke<void>('core_cancel_url_test', { jobId });
  }

  async getLiveStats(): Promise<LiveStats> {
    return invoke<LiveStats>('core_get_live_stats');
  }

  async listConnections(): Promise<ActiveConnection[]> {
    const connections = await invoke<ActiveConnection[]>(
      'core_list_connections',
    );
    this.emit('connections', connections);
    return connections;
  }

  async closeConnection(connectionId: string): Promise<void> {
    await invoke<void>('core_close_connection', { connectionId });
    const connections = await this.listConnections();
    this.emit('connections', connections);
  }

  async getLogs(limit?: number): Promise<LogEntry[]> {
    return invoke<LogEntry[]>('core_get_logs', {
      limit: limit ?? null,
    });
  }

  async clearLogs(): Promise<void> {
    await invoke<void>('core_clear_logs');
  }

  async getSettings(): Promise<AppSettings> {
    return invoke<AppSettings>('core_get_settings');
  }

  async updateSettings(patch: Partial<AppSettings>): Promise<AppSettings> {
    return invoke<AppSettings>('core_update_settings', { patch });
  }

  async registerWarp(): Promise<{ registered: boolean; endpoint: string }> {
    return invoke<{ registered: boolean; endpoint: string }>(
      'core_register_warp',
    );
  }

  async restartCore(): Promise<void> {
    await invoke<void>('core_restart_core');
  }

  async exportBackup(): Promise<string> {
    return invoke<string>('core_export_backup');
  }

  async restoreBackup(json: string): Promise<void> {
    await invoke<void>('core_restore_backup', { json });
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

export const tauriCoreApi = new TauriCoreApi();
