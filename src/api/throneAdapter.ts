export type ConnectionState =
  | 'disconnected'
  | 'connecting'
  | 'connected'
  | 'disconnecting';

export type ProtocolType =
  | 'VLESS'
  | 'VMESS'
  | 'TROJAN'
  | 'HYSTERIA2'
  | 'TUIC'
  | 'WIREGUARD'
  | 'SHADOWSOCKS'
  | 'NAIVE'
  | 'XRAY'
  | 'CUSTOM'
  | 'CHAIN'
  | 'AUTO'
  | 'OTHER'
  | (string & {});

export interface Profile {
  id: number;
  groupId: number;
  name: string;
  countryCode: string;
  city: string;
  protocol: ProtocolType;
  address: string;
  port: number;
  latencyMs: number | null;
  uploadBytes: number;
  downloadBytes: number;
  shareLink?: string;
}

export interface ProfileGroup {
  id: number;
  name: string;
  url?: string;
  lastUpdatedAt?: string;
  profileCount: number;
  isSubscription: boolean;
}

export type RouteAction = 'proxy' | 'direct' | 'block';

export interface RouteRule {
  id: string;
  name: string;
  matchType: 'domain' | 'ip' | 'process' | 'geosite' | 'geoip';
  pattern: string;
  action: RouteAction;
  enabled: boolean;
}

export interface RouteSimple {
  proxy: string;
  direct: string;
  block: string;
  warpBypass: string;
}

export interface RouteProfile {
  id: number;
  name: string;
  description: string;
  isActive: boolean;
  rules: RouteRule[];
  simple?: RouteSimple;
  defaultOutbound?: number;
  kind?: string;
}

export interface TrafficStats {
  uploadSpeedBps: number;
  downloadSpeedBps: number;
  totalUploadBytes: number;
  totalDownloadBytes: number;
}

export interface LiveStats {
  uptimeSeconds: number;
  traffic: TrafficStats;
  activeConnectionsCount: number;
  memoryBytes: number;
}

export interface ActiveConnection {
  id: string;
  destination: string;
  network: 'tcp' | 'udp';
  protocol: string;
  outbound: string;
  processName?: string;
  uploadBytes: number;
  downloadBytes: number;
  startedAt: string;
}

export interface UrlTestResult {
  profileId: number;
  latencyMs: number | null;
  error?: string;
}

export interface UrlTestJob {
  jobId: string;
  groupId?: number;
  status: 'running' | 'completed' | 'cancelled';
  completedCount: number;
  totalCount: number;
  results: UrlTestResult[];
}

export type LogLevel = 'debug' | 'info' | 'warn' | 'error';

export interface LogEntry {
  id: number;
  timestamp: string;
  level: LogLevel;
  source: string;
  message: string;
}

export interface ThroneModes {
  tunEnabled: boolean;
  systemProxyEnabled: boolean;
  allowLan: boolean;
}

export interface AppSettings {
  inboundMixedPort: number;
  remoteDns: string;
  directDns: string;
  mtu: number;
  strictRoute: boolean;
  logLevel: LogLevel;
  autoConnect: boolean;
  startMinimized: boolean;
  testUrl: string;
  killSwitch: boolean;
  warpEnabled: boolean;
  warpRegistered: boolean;
  warpEndpoint?: string;
}

export type SidecarState =
  | 'stopped'
  | 'starting'
  | 'running'
  | 'stopping'
  | 'failed';

export interface SidecarStatusPayload {
  state: SidecarState;
  pid: number | null;
  rpcPort: number;
  protocolVersion: number;
  jobObjectActive: boolean;
  mockMode: boolean;
  lastError: string | null;
  binariesPresent: boolean;
}

export interface ThroneStatus {
  connectionState: ConnectionState;
  activeProfileId: number | null;
  activeRouteProfileId: number | null;
  coreVersion: string;
  modes: ThroneModes;
  liveStats: LiveStats;
}

export type ThroneEventMap = {
  status: ThroneStatus;
  stats: LiveStats;
  logs: LogEntry;
  urlTest: UrlTestJob;
  connections: ActiveConnection[];
};

export interface ThroneAdapter {
  getStatus(): Promise<ThroneStatus>;
  connect(profileId: number): Promise<ThroneStatus>;
  disconnect(): Promise<ThroneStatus>;
  setModes(modes: Partial<ThroneModes>): Promise<ThroneModes>;

  listGroups(): Promise<ProfileGroup[]>;
  listProfiles(groupId?: number): Promise<Profile[]>;
  importProfile(uri: string, groupId?: number): Promise<Profile>;
  deleteProfile(profileId: number): Promise<void>;
  updateSubscription(groupId: number): Promise<ProfileGroup>;
  addGroup(name: string, url?: string): Promise<ProfileGroup>;
  deleteGroup(groupId: number): Promise<void>;

  listRouteProfiles(): Promise<RouteProfile[]>;
  setActiveRouteProfile(routeProfileId: number): Promise<RouteProfile>;
  createRouteProfile(name: string, defaultOutbound?: number): Promise<RouteProfile>;
  updateRouteSimple(
    routeProfileId: number,
    simple: Partial<RouteSimple>,
    defaultOutbound?: number,
  ): Promise<RouteProfile>;
  deleteRouteProfile(routeProfileId: number): Promise<void>;
  saveRouteRule(routeProfileId: number, rule: RouteRule): Promise<RouteProfile>;
  updateRuleSets(): Promise<string>;
  updateGeoAssets(): Promise<string>;

  startUrlTest(
    profileIds?: number[],
    onProgress?: (job: UrlTestJob) => void,
  ): Promise<UrlTestJob>;
  cancelUrlTest(jobId: string): Promise<void>;

  getLiveStats(): Promise<LiveStats>;
  listConnections(): Promise<ActiveConnection[]>;
  closeConnection(connectionId: string): Promise<void>;

  getLogs(limit?: number): Promise<LogEntry[]>;
  clearLogs(): Promise<void>;

  getSettings(): Promise<AppSettings>;
  updateSettings(patch: Partial<AppSettings>): Promise<AppSettings>;
  registerWarp(): Promise<{ registered: boolean; endpoint: string }>;
  restartCore(): Promise<void>;
  exportBackup(): Promise<string>;
  restoreBackup(json: string): Promise<void>;

  subscribe<K extends keyof ThroneEventMap>(
    event: K,
    listener: (payload: ThroneEventMap[K]) => void,
  ): () => void;
}
