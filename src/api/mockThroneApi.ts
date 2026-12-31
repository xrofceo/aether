import type {
  ActiveConnection,
  AppSettings,
  ConnectionState,
  LiveStats,
  LogEntry,
  Profile,
  ProfileGroup,
  ProtocolType,
  RouteProfile,
  RouteRule,
  RouteSimple,
  ThroneAdapter,
  ThroneEventMap,
  ThroneModes,
  ThroneStatus,
  UrlTestJob,
  UrlTestResult,
} from './throneAdapter';

const INITIAL_PROFILES: Profile[] = [
  {
    id: 1,
    groupId: 1,
    name: 'DE · Frankfurt',
    countryCode: 'DE',
    city: 'Frankfurt',
    protocol: 'VLESS',
    address: 'fra-01.aether.example',
    port: 443,
    latencyMs: 16,
    uploadBytes: 184_220_100,
    downloadBytes: 1_942_880_420,
  },
  {
    id: 2,
    groupId: 1,
    name: 'NL · Amsterdam',
    countryCode: 'NL',
    city: 'Amsterdam',
    protocol: 'VLESS',
    address: 'ams-02.aether.example',
    port: 443,
    latencyMs: 24,
    uploadBytes: 92_410_300,
    downloadBytes: 780_512_000,
  },
  {
    id: 3,
    groupId: 1,
    name: 'FI · Helsinki',
    countryCode: 'FI',
    city: 'Helsinki',
    protocol: 'HYSTERIA2',
    address: 'hel-01.aether.example',
    port: 8443,
    latencyMs: 28,
    uploadBytes: 41_100_000,
    downloadBytes: 512_400_800,
  },
  {
    id: 4,
    groupId: 1,
    name: 'GB · London',
    countryCode: 'GB',
    city: 'London',
    protocol: 'TUIC',
    address: 'lhr-01.aether.example',
    port: 443,
    latencyMs: 32,
    uploadBytes: 28_640_120,
    downloadBytes: 344_120_900,
  },
  {
    id: 5,
    groupId: 1,
    name: 'US · New York',
    countryCode: 'US',
    city: 'New York',
    protocol: 'WIREGUARD',
    address: 'jfk-01.aether.example',
    port: 51820,
    latencyMs: 84,
    uploadBytes: 15_900_400,
    downloadBytes: 210_080_300,
  },
  {
    id: 6,
    groupId: 1,
    name: 'JP · Tokyo',
    countryCode: 'JP',
    city: 'Tokyo',
    protocol: 'VLESS',
    address: 'nrt-01.aether.example',
    port: 443,
    latencyMs: 142,
    uploadBytes: 9_820_500,
    downloadBytes: 128_400_000,
  },
];

const INITIAL_GROUPS: ProfileGroup[] = [
  {
    id: 1,
    name: 'Aether Core',
    url: 'https://sub.aether.example/core.yaml',
    lastUpdatedAt: new Date(Date.now() - 1000 * 60 * 18).toISOString(),
    profileCount: INITIAL_PROFILES.length,
    isSubscription: true,
  },
  {
    id: 2,
    name: 'Local Overrides',
    lastUpdatedAt: new Date(Date.now() - 1000 * 60 * 60 * 6).toISOString(),
    profileCount: 0,
    isSubscription: false,
  },
];

const INITIAL_ROUTES: RouteProfile[] = [
  {
    id: 1,
    name: 'Smart Split',
    description: 'Bypass LAN & private ranges, proxy external traffic.',
    isActive: true,
    defaultOutbound: -1,
    kind: 'rules',
    simple: {
      proxy: 'suffix:github.com\n',
      direct: 'ip:127.0.0.0/8\nip:192.168.0.0/16\nsuffix:localhost\n',
      block: 'ruleset:geosite-category-ads-all\n',
      warpBypass: '',
    },
    rules: [
      {
        id: 'r-lan',
        name: 'Private LAN',
        matchType: 'geoip',
        pattern: 'private',
        action: 'direct',
        enabled: true,
      },
      {
        id: 'r-local',
        name: 'Localhost',
        matchType: 'domain',
        pattern: 'localhost',
        action: 'direct',
        enabled: true,
      },
      {
        id: 'r-ads',
        name: 'Telemetry Block',
        matchType: 'geosite',
        pattern: 'category-ads-all',
        action: 'block',
        enabled: true,
      },
      {
        id: 'r-github',
        name: 'Developer Hosts',
        matchType: 'domain',
        pattern: 'github.com',
        action: 'proxy',
        enabled: true,
      },
    ],
  },
  {
    id: 2,
    name: 'Global Tunnel',
    description: 'Route all non-loopback traffic through the active node.',
    isActive: false,
    rules: [
      {
        id: 'r-global-lan',
        name: 'Loopback Direct',
        matchType: 'ip',
        pattern: '127.0.0.0/8',
        action: 'direct',
        enabled: true,
      },
    ],
  },
  {
    id: 3,
    name: 'Direct Bypass',
    description: 'Keep all system connections direct except selected domains.',
    isActive: false,
    rules: [
      {
        id: 'r-bypass-default',
        name: 'All Private Ranges',
        matchType: 'geoip',
        pattern: 'private',
        action: 'direct',
        enabled: true,
      },
    ],
  },
];

const INITIAL_SETTINGS: AppSettings = {
  inboundMixedPort: 2080,
  remoteDns: 'https://1.1.1.1/dns-query',
  directDns: 'https://223.5.5.5/dns-query',
  mtu: 1400,
  strictRoute: true,
  logLevel: 'info',
  autoConnect: false,
  startMinimized: false,
  testUrl: 'http://cp.cloudflare.com/',
  killSwitch: false,
  warpEnabled: false,
  warpRegistered: false,
};

function delay(ms: number): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

function nowIso(): string {
  return new Date().toISOString();
}

function detectProtocolFromUri(uri: string): ProtocolType {
  const lower = uri.trim().toLowerCase();
  if (lower.startsWith('vless://')) return 'VLESS';
  if (lower.startsWith('vmess://')) return 'VMESS';
  if (lower.startsWith('trojan://')) return 'TROJAN';
  if (lower.startsWith('hysteria2://') || lower.startsWith('hy2://')) return 'HYSTERIA2';
  if (lower.startsWith('tuic://')) return 'TUIC';
  if (lower.startsWith('wireguard://') || lower.startsWith('wg://')) return 'WIREGUARD';
  if (lower.startsWith('ss://')) return 'SHADOWSOCKS';
  if (lower.startsWith('naive+')) return 'NAIVE';
  return 'OTHER';
}

export class MockThroneApi implements ThroneAdapter {
  private profiles: Profile[] = INITIAL_PROFILES.map((p) => ({ ...p }));
  private groups: ProfileGroup[] = INITIAL_GROUPS.map((g) => ({ ...g }));
  private routes: RouteProfile[] = INITIAL_ROUTES.map((r) => ({
    ...r,
    rules: r.rules.map((rule) => ({ ...rule })),
  }));
  private settings: AppSettings = { ...INITIAL_SETTINGS };
  private modes: ThroneModes = {
    tunEnabled: true,
    systemProxyEnabled: false,
    allowLan: false,
  };
  private connectionState: ConnectionState = 'disconnected';
  private activeProfileId: number | null = 1;
  private activeRouteProfileId: number | null = 1;
  private logs: LogEntry[] = [];
  private connections: ActiveConnection[] = [];
  private nextLogId = 1;
  private nextProfileId = 7;
  private nextGroupId = 3;
  private nextRouteId = 4;
  private nextJobId = 1;
  private cancelledJobs = new Set<string>();
  private tickTimer: number | null = null;
  private uptimeSeconds = 0;
  private totalUploadBytes = 0;
  private totalDownloadBytes = 0;
  private uploadSpeedBps = 0;
  private downloadSpeedBps = 0;
  private speedPhase = 0;

  private listeners: { [K in keyof ThroneEventMap]: Set<(payload: ThroneEventMap[K]) => void> } = {
    status: new Set(),
    stats: new Set(),
    logs: new Set(),
    urlTest: new Set(),
    connections: new Set(),
  };

  constructor() {
    const t0 = Date.now() - 48_000;
    const seed: Array<{ offset: number; level: LogEntry['level']; source: string; message: string }> = [
      { offset: 0, level: 'info', source: 'api', message: 'Headless Throne control channel bound to 127.0.0.1:9095 (mock).' },
      { offset: 9_000, level: 'info', source: 'core', message: 'Loaded sing-box 1.11.0 routing engine with 2 geo assets.' },
      { offset: 19_000, level: 'info', source: 'sub', message: 'Synchronized subscription "Aether Core" (6 profiles).' },
      { offset: 31_000, level: 'warn', source: 'tun', message: 'System proxy is unavailable in headless mode; using TUN interface.' },
      { offset: 41_000, level: 'info', source: 'core', message: 'Standby ready. Active profile: DE · Frankfurt (16ms).' },
    ];
    for (const s of seed) {
      this.logs.push({
        id: this.nextLogId++,
        timestamp: new Date(t0 + s.offset).toISOString(),
        level: s.level,
        source: s.source,
        message: s.message,
      });
    }
    this.startStatsTicker();
  }

  private emit<K extends keyof ThroneEventMap>(event: K, payload: ThroneEventMap[K]): void {
    for (const listener of this.listeners[event]) {
      listener(payload);
    }
  }

  private pushLog(level: LogEntry['level'], source: string, message: string): void {
    const entry: LogEntry = {
      id: this.nextLogId++,
      timestamp: nowIso(),
      level,
      source,
      message,
    };
    this.logs.push(entry);
    if (this.logs.length > 300) {
      this.logs.shift();
    }
    this.emit('logs', entry);
  }

  private buildLiveStats(): LiveStats {
    return {
      uptimeSeconds: this.uptimeSeconds,
      traffic: {
        uploadSpeedBps: this.uploadSpeedBps,
        downloadSpeedBps: this.downloadSpeedBps,
        totalUploadBytes: this.totalUploadBytes,
        totalDownloadBytes: this.totalDownloadBytes,
      },
      activeConnectionsCount: this.connections.length,
      memoryBytes: 42_000_000 + (this.connectionState === 'connected' ? 14_500_000 : 0),
    };
  }

  private buildStatus(): ThroneStatus {
    return {
      connectionState: this.connectionState,
      activeProfileId: this.activeProfileId,
      activeRouteProfileId: this.activeRouteProfileId,
      coreVersion: 'sing-box 1.11.0 (mock)',
      modes: { ...this.modes },
      liveStats: this.buildLiveStats(),
    };
  }

  private startStatsTicker(): void {
    if (this.tickTimer !== null) return;
    this.tickTimer = window.setInterval(() => {
      if (this.connectionState === 'connected') {
        this.uptimeSeconds += 1;
        this.speedPhase += 0.38;
        const downBaseMB = 42 + Math.sin(this.speedPhase) * 7.5 + (Math.random() - 0.5) * 4.2;
        const upBaseMB = 5.8 + Math.cos(this.speedPhase * 0.85) * 1.4 + (Math.random() - 0.5) * 1.1;
        this.downloadSpeedBps = Math.max(1_200_000, Math.round(downBaseMB * 1_000_000));
        this.uploadSpeedBps = Math.max(300_000, Math.round(upBaseMB * 1_000_000));
        this.totalDownloadBytes += this.downloadSpeedBps;
        this.totalUploadBytes += this.uploadSpeedBps;
      } else {
        this.downloadSpeedBps = 0;
        this.uploadSpeedBps = 0;
      }
      this.emit('stats', this.buildLiveStats());
    }, 1000);
  }

  async getStatus(): Promise<ThroneStatus> {
    return this.buildStatus();
  }

  async connect(profileId: number): Promise<ThroneStatus> {
    const profile = this.profiles.find((p) => p.id === profileId);
    if (!profile) {
      throw new Error(`Profile ${profileId} not found`);
    }

    this.activeProfileId = profileId;
    this.connectionState = 'connecting';
    this.pushLog('info', 'core', `Establishing ${profile.protocol} handshake to ${profile.name}...`);
    this.emit('status', this.buildStatus());

    await delay(720);

    this.connectionState = 'connected';
    this.uptimeSeconds = 0;
    this.downloadSpeedBps = 48_200_000;
    this.uploadSpeedBps = 6_400_000;
    this.connections = [
      {
        id: 'conn-1',
        destination: 'api.github.com:443',
        network: 'tcp',
        protocol: 'tls',
        outbound: profile.name,
        processName: 'Code.exe',
        uploadBytes: 42_100,
        downloadBytes: 318_900,
        startedAt: nowIso(),
      },
      {
        id: 'conn-2',
        destination: '1.1.1.1:443',
        network: 'udp',
        protocol: 'quic',
        outbound: profile.name,
        processName: 'chrome.exe',
        uploadBytes: 12_400,
        downloadBytes: 64_200,
        startedAt: nowIso(),
      },
      {
        id: 'conn-3',
        destination: 'registry.npmjs.org:443',
        network: 'tcp',
        protocol: 'tls',
        outbound: profile.name,
        processName: 'node.exe',
        uploadBytes: 8_900,
        downloadBytes: 214_600,
        startedAt: nowIso(),
      },
      {
        id: 'conn-4',
        destination: '192.168.1.1:53',
        network: 'udp',
        protocol: 'dns',
        outbound: 'direct',
        processName: 'svchost.exe',
        uploadBytes: 1_240,
        downloadBytes: 2_480,
        startedAt: nowIso(),
      },
    ];
    this.pushLog('info', 'core', `Tunnel active on ${profile.name} (${profile.latencyMs ?? '--'}ms).`);
    this.emit('connections', [...this.connections]);
    const status = this.buildStatus();
    this.emit('status', status);
    return status;
  }

  async disconnect(): Promise<ThroneStatus> {
    this.connectionState = 'disconnecting';
    this.emit('status', this.buildStatus());
    await delay(280);
    this.connectionState = 'disconnected';
    this.uptimeSeconds = 0;
    this.uploadSpeedBps = 0;
    this.downloadSpeedBps = 0;
    this.connections = [];
    this.pushLog('info', 'core', 'Tunnel closed.');
    this.emit('connections', []);
    const status = this.buildStatus();
    this.emit('status', status);
    return status;
  }

  async setModes(modes: Partial<ThroneModes>): Promise<ThroneModes> {
    this.modes = { ...this.modes, ...modes };
    this.pushLog(
      'info',
      'mode',
      `Modes updated: TUN=${this.modes.tunEnabled ? 'on' : 'off'}, SystemProxy=${this.modes.systemProxyEnabled ? 'on' : 'off'}, LAN=${this.modes.allowLan ? 'on' : 'off'}.`,
    );
    this.emit('status', this.buildStatus());
    return { ...this.modes };
  }

  async listGroups(): Promise<ProfileGroup[]> {
    return this.groups.map((g) => ({ ...g }));
  }

  async listProfiles(groupId?: number): Promise<Profile[]> {
    const filtered =
      groupId === undefined ? this.profiles : this.profiles.filter((p) => p.groupId === groupId);
    return filtered.map((p) => ({ ...p }));
  }

  async importProfile(uri: string, groupId = 2): Promise<Profile> {
    const protocol = detectProtocolFromUri(uri);
    let label = `Custom ${this.nextProfileId}`;
    const hashIdx = uri.indexOf('#');
    if (hashIdx !== -1) {
      const decoded = decodeURIComponent(uri.slice(hashIdx + 1)).trim();
      if (decoded) label = decoded;
    }

    const profile: Profile = {
      id: this.nextProfileId++,
      groupId,
      name: label,
      countryCode: 'XX',
      city: label,
      protocol,
      address: 'custom.aether.example',
      port: 443,
      latencyMs: null,
      uploadBytes: 0,
      downloadBytes: 0,
      shareLink: uri,
    };
    this.profiles.push(profile);
    const group = this.groups.find((g) => g.id === groupId);
    if (group) group.profileCount = this.profiles.filter((p) => p.groupId === groupId).length;
    this.pushLog('info', 'profile', `Imported ${protocol} profile "${profile.name}".`);
    return { ...profile };
  }

  async deleteProfile(profileId: number): Promise<void> {
    const index = this.profiles.findIndex((p) => p.id === profileId);
    if (index === -1) return;
    const [removed] = this.profiles.splice(index, 1);
    const group = this.groups.find((g) => g.id === removed.groupId);
    if (group) group.profileCount = this.profiles.filter((p) => p.groupId === group.id).length;
    if (this.activeProfileId === profileId) {
      this.activeProfileId = this.profiles[0]?.id ?? null;
    }
    this.pushLog('info', 'profile', `Removed profile ${removed.name}.`);
  }

  async updateSubscription(groupId: number): Promise<ProfileGroup> {
    const group = this.groups.find((g) => g.id === groupId);
    if (!group) throw new Error(`Group ${groupId} not found`);
    await delay(520);
    group.lastUpdatedAt = nowIso();
    group.profileCount = this.profiles.filter((p) => p.groupId === groupId).length;
    this.pushLog('info', 'sub', `Subscription "${group.name}" synchronized (${group.profileCount} profiles).`);
    return { ...group };
  }

  async addGroup(name: string, url?: string): Promise<ProfileGroup> {
    const trimmedName = name.trim() || `Group ${this.nextGroupId}`;
    const trimmedUrl = url?.trim() || undefined;
    const group: ProfileGroup = {
      id: this.nextGroupId++,
      name: trimmedName,
      url: trimmedUrl,
      lastUpdatedAt: trimmedUrl ? nowIso() : undefined,
      profileCount: 0,
      isSubscription: Boolean(trimmedUrl),
    };
    this.groups.push(group);
    this.pushLog('info', 'sub', `Added group "${group.name}".`);
    return { ...group };
  }

  async deleteGroup(groupId: number): Promise<void> {
    const target = this.groups.find((g) => g.id === groupId);
    if (!target) return;
    this.groups = this.groups.filter((g) => g.id !== groupId);
    this.profiles = this.profiles.filter((p) => p.groupId !== groupId);
    if (this.activeProfileId && !this.profiles.some((p) => p.id === this.activeProfileId)) {
      this.activeProfileId = this.profiles[0]?.id ?? null;
    }
    this.pushLog('info', 'sub', `Deleted group "${target.name}".`);
  }

  async listRouteProfiles(): Promise<RouteProfile[]> {
    return this.routes.map((r) => ({
      ...r,
      rules: r.rules.map((rule) => ({ ...rule })),
      simple: r.simple ? { ...r.simple } : undefined,
    }));
  }

  async setActiveRouteProfile(routeProfileId: number): Promise<RouteProfile> {
    const target = this.routes.find((r) => r.id === routeProfileId);
    if (!target) throw new Error(`Route profile ${routeProfileId} not found`);
    for (const r of this.routes) {
      r.isActive = r.id === routeProfileId;
    }
    this.activeRouteProfileId = routeProfileId;
    this.pushLog('info', 'routing', `Activated route profile "${target.name}".`);
    this.emit('status', this.buildStatus());
    return {
      ...target,
      rules: target.rules.map((rule) => ({ ...rule })),
      simple: target.simple ? { ...target.simple } : undefined,
    };
  }

  async createRouteProfile(name: string, defaultOutbound = -1): Promise<RouteProfile> {
    const trimmed = name.trim() || `Route ${this.nextRouteId}`;
    const created: RouteProfile = {
      id: this.nextRouteId++,
      name: trimmed,
      description: 'Custom routing profile',
      isActive: false,
      defaultOutbound,
      kind: 'rules',
      simple: { proxy: '', direct: '', block: '', warpBypass: '' },
      rules: [],
    };
    this.routes.push(created);
    this.pushLog('info', 'routing', `Created route profile "${created.name}".`);
    return {
      ...created,
      rules: [],
      simple: { ...created.simple! },
    };
  }

  async updateRouteSimple(
    routeProfileId: number,
    simple: Partial<RouteSimple>,
    defaultOutbound?: number,
  ): Promise<RouteProfile> {
    const target = this.routes.find((r) => r.id === routeProfileId);
    if (!target) throw new Error(`Route profile ${routeProfileId} not found`);
    target.simple = {
      proxy: simple.proxy ?? target.simple?.proxy ?? '',
      direct: simple.direct ?? target.simple?.direct ?? '',
      block: simple.block ?? target.simple?.block ?? '',
      warpBypass: simple.warpBypass ?? target.simple?.warpBypass ?? '',
    };
    if (defaultOutbound !== undefined) {
      target.defaultOutbound = defaultOutbound;
    }
    this.pushLog('info', 'routing', `Updated simple rules in "${target.name}".`);
    return {
      ...target,
      rules: target.rules.map((rule) => ({ ...rule })),
      simple: { ...target.simple },
    };
  }

  async deleteRouteProfile(routeProfileId: number): Promise<void> {
    if (this.routes.length <= 1) {
      throw new Error('Cannot delete the last routing profile');
    }
    const target = this.routes.find((r) => r.id === routeProfileId);
    if (!target) return;
    this.routes = this.routes.filter((r) => r.id !== routeProfileId);
    if (target.isActive && this.routes[0]) {
      this.routes[0].isActive = true;
      this.activeRouteProfileId = this.routes[0].id;
    }
    this.pushLog('info', 'routing', `Deleted route profile "${target.name}".`);
  }

  async saveRouteRule(routeProfileId: number, rule: RouteRule): Promise<RouteProfile> {
    const target = this.routes.find((r) => r.id === routeProfileId);
    if (!target) throw new Error(`Route profile ${routeProfileId} not found`);
    const idx = target.rules.findIndex((r) => r.id === rule.id);
    if (idx === -1) {
      target.rules.push({ ...rule });
    } else {
      target.rules[idx] = { ...rule };
    }
    this.pushLog('info', 'routing', `Updated rule "${rule.name}" (${rule.action}) in "${target.name}".`);
    return { ...target, rules: target.rules.map((r) => ({ ...r })) };
  }

  async updateRuleSets(): Promise<string> {
    await delay(500);
    const msg = 'Rule-sets updated (sing-box SRS v2).';
    this.pushLog('info', 'routing', msg);
    return msg;
  }

  async updateGeoAssets(): Promise<string> {
    await delay(620);
    const msg = 'GeoIP and GeoSite assets updated.';
    this.pushLog('info', 'routing', msg);
    return msg;
  }

  async startUrlTest(
    profileIds?: number[],
    onProgress?: (job: UrlTestJob) => void,
  ): Promise<UrlTestJob> {
    const ids = profileIds ?? this.profiles.map((p) => p.id);
    const jobId = `job-${this.nextJobId++}`;
    const results: UrlTestResult[] = [];
    const job: UrlTestJob = {
      jobId,
      status: 'running',
      completedCount: 0,
      totalCount: ids.length,
      results,
    };

    this.pushLog('info', 'urltest', `Starting latency sweep for ${ids.length} nodes.`);
    onProgress?.({ ...job, results: [...results] });
    this.emit('urlTest', { ...job, results: [...results] });

    for (const id of ids) {
      if (this.cancelledJobs.has(jobId)) {
        job.status = 'cancelled';
        this.cancelledJobs.delete(jobId);
        break;
      }
      await delay(135 + Math.random() * 115);
      const profile = this.profiles.find((p) => p.id === id);
      if (!profile) continue;
      const base = profile.latencyMs ?? 48;
      const jittered = Math.max(10, Math.round(base + (Math.random() * 10 - 5)));
      profile.latencyMs = jittered;
      results.push({ profileId: id, latencyMs: jittered });
      job.completedCount = results.length;
      const snapshot: UrlTestJob = { ...job, results: [...results] };
      onProgress?.(snapshot);
      this.emit('urlTest', snapshot);
    }

    if (job.status === 'running') {
      job.status = 'completed';
    }
    const finalSnapshot: UrlTestJob = { ...job, results: [...results] };
    this.pushLog('info', 'urltest', `Latency sweep ${job.status} (${job.completedCount}/${job.totalCount}).`);
    onProgress?.(finalSnapshot);
    this.emit('urlTest', finalSnapshot);
    return finalSnapshot;
  }

  async cancelUrlTest(jobId: string): Promise<void> {
    this.cancelledJobs.add(jobId);
  }

  async getLiveStats(): Promise<LiveStats> {
    return this.buildLiveStats();
  }

  async listConnections(): Promise<ActiveConnection[]> {
    return this.connections.map((c) => ({ ...c }));
  }

  async closeConnection(connectionId: string): Promise<void> {
    this.connections = this.connections.filter((c) => c.id !== connectionId);
    this.emit('connections', [...this.connections]);
    this.pushLog('info', 'conn', `Closed connection ${connectionId}.`);
  }

  async getLogs(limit = 150): Promise<LogEntry[]> {
    return this.logs.slice(-limit).map((l) => ({ ...l }));
  }

  async clearLogs(): Promise<void> {
    this.logs = [];
  }

  async getSettings(): Promise<AppSettings> {
    return { ...this.settings };
  }

  async updateSettings(patch: Partial<AppSettings>): Promise<AppSettings> {
    this.settings = { ...this.settings, ...patch };
    const changed = Object.keys(patch).join(', ');
    this.pushLog('info', 'settings', `Updated settings: ${changed}.`);
    return { ...this.settings };
  }

  async registerWarp(): Promise<{ registered: boolean; endpoint: string }> {
    await delay(700);
    const endpoint = 'engage.cloudflareclient.com:2408';
    this.settings.warpRegistered = true;
    this.settings.warpEnabled = true;
    this.settings.warpEndpoint = endpoint;
    this.pushLog('info', 'warp', `Cloudflare WARP registered (${endpoint}).`);
    return { registered: true, endpoint };
  }

  async restartCore(): Promise<void> {
    this.pushLog('warn', 'core', 'Restarting Headless Throne core process...');
    await delay(650);
    this.pushLog('info', 'core', 'Core restarted cleanly (mock).');
  }

  async exportBackup(): Promise<string> {
    await delay(260);
    const payload = JSON.stringify(
      {
        version: '0.1.0',
        exportedAt: nowIso(),
        groups: this.groups,
        profiles: this.profiles,
        routes: this.routes,
        settings: this.settings,
      },
      null,
      2,
    );
    this.pushLog('info', 'backup', `Exported configuration snapshot (${payload.length} bytes).`);
    return payload;
  }

  async restoreBackup(json: string): Promise<void> {
    await delay(300);
    const parsed = JSON.parse(json) as {
      settings?: Partial<AppSettings>;
    };
    if (parsed.settings) {
      this.settings = { ...this.settings, ...parsed.settings };
    }
    this.pushLog('info', 'backup', 'Restored configuration snapshot.');
  }

  subscribe<K extends keyof ThroneEventMap>(
    event: K,
    listener: (payload: ThroneEventMap[K]) => void,
  ): () => void {
    this.listeners[event].add(listener);
    return () => {
      this.listeners[event].delete(listener);
    };
  }
}

export const mockThroneApi: ThroneAdapter = new MockThroneApi();
