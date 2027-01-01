import { useEffect, useMemo, useState } from 'react';
import { AnimatePresence, motion, useReducedMotion } from 'framer-motion';
import { GripVertical, Search, Share2 } from 'lucide-react';
import { useAether } from '../../state/AetherContext';
import { useFeatures } from '../../state/FeaturesContext';
import { useI18n } from '../../i18n';
import { matchRouteQuery } from '../../lib/routeMatcher';
import { encodeShareBundle } from '../../lib/shareBundle';
import { isAndroidEnv, listRunningApps, type RunningAppDto } from '../../lib/windowBridge';
import { AETHER_EASE_VELVET, TAB_HAIRLINE_TRANSITION } from '../../motion/presets';
import { AndroidAppSplitPanel } from './AndroidAppSplitPanel';
import { LiveTrafficFlow } from './LiveTrafficFlow';
import { HairlineToggle } from './SettingsTab';

type RoutingSubView = 'editor' | 'flow' | 'rules' | 'apps' | 'connections';
type SimpleBucket = 'direct' | 'proxy' | 'block';

const RU_BYPASS_LINES = [
  'suffix:ru',
  'suffix:рф',
  'suffix:xn--p1ai',
  'suffix:su',
  'ruleset:geosite-ru',
  'ruleset:geosite-category-ru',
  'ruleset:geoip-ru',
  'ruleset:geosite-ru-available-only-inside',
];

const RU_BLOCKED_PROXY_LINES = ['ruleset:geosite-ru-blocked'];

const SOCIAL_AI_PROXY_LINES = [
  'suffix:youtube.com',
  'suffix:googlevideo.com',
  'suffix:youtu.be',
  'suffix:discord.com',
  'suffix:discordapp.com',
  'suffix:discord.gg',
  'suffix:chatgpt.com',
  'suffix:openai.com',
  'suffix:oaistatic.com',
  'suffix:claude.ai',
  'suffix:gemini.google.com',
];

const BANKS_GOS_DIRECT_LINES = [
  'suffix:gosuslugi.ru',
  'suffix:sberbank.ru',
  'suffix:tbank.ru',
  'suffix:tinkoff.ru',
  'suffix:vtb.ru',
  'suffix:alfabank.ru',
  'suffix:ozon.ru',
  'suffix:wildberries.ru',
  'suffix:yandex.ru',
  'suffix:ya.ru',
  'suffix:vk.com',
  'suffix:avito.ru',
];

const GAMES_LOW_PING_DIRECT_LINES = [
  'suffix:steampowered.com',
  'suffix:steamcommunity.com',
  'suffix:steamserver.net',
  'suffix:epicgames.com',
  'suffix:battle.net',
  'suffix:faceit.com',
];

const LAN_DIRECT_LINES = [
  'ip:127.0.0.0/8',
  'ip:10.0.0.0/8',
  'ip:172.16.0.0/12',
  'ip:192.168.0.0/16',
  'suffix:local',
  'suffix:lan',
];

const ADS_BLOCK_LINES = ['ruleset:geosite-category-ads-all'];

function mergeLines(existing: string, additions: string[]): string {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const raw of [...existing.split(/\r?\n/), ...additions]) {
    const line = raw.trim();
    if (!line) continue;
    const key = line.toLowerCase();
    if (seen.has(key)) continue;
    seen.add(key);
    out.push(line);
  }
  return out.length > 0 ? `${out.join('\n')}\n` : '';
}

function hasAllLines(existing: string, targets: string[]): boolean {
  const set = new Set(
    existing
      .split(/\r?\n/)
      .map((l) => l.trim().toLowerCase())
      .filter(Boolean),
  );
  return targets.every((t) => set.has(t.toLowerCase()));
}

function formatBytesCompact(bytes: number): string {
  if (bytes <= 0) return '0 B';
  if (bytes >= 1_000_000_000) return `${(bytes / 1_000_000_000).toFixed(1)} GB`;
  if (bytes >= 1_000_000) return `${(bytes / 1_000_000).toFixed(1)} MB`;
  if (bytes >= 1_000) return `${(bytes / 1_000).toFixed(0)} KB`;
  return `${bytes} B`;
}

const BUCKET_META: Record<
  SimpleBucket,
  { label: string; placeholder: string; hint: string }
> = {
  direct: {
    label: 'Direct (Bypass)',
    placeholder: 'suffix:ru\nsuffix:рф\nruleset:geoip-ru\ndomain:yandex.ru',
    hint: 'One entry per line. Goes directly without VPN: suffix:, domain:, keyword:, regex:, ruleset:, or CIDR.',
  },
  proxy: {
    label: 'Proxy (VPN)',
    placeholder: 'suffix:youtube.com\nsuffix:chatgpt.com\nruleset:geosite-ru-blocked',
    hint: 'Forces matching domains, IPs, or rule-sets through the active VPN server.',
  },
  block: {
    label: 'Block',
    placeholder: 'ruleset:geosite-category-ads-all\nsuffix:ads.example.com',
    hint: 'Rejects matching ads, trackers, or hosts cleanly.',
  },
};

export function RoutingTab() {
  const {
    routes,
    connections,
    status,
    activeProfile,
    groups,
    setActiveRouteProfile,
    createRouteProfile,
    updateRouteSimple,
    deleteRouteProfile,
    toggleRouteRule,
    updateRuleSets,
    updateGeoAssets,
    closeConnection,
  } = useAether();
  const { openQrShow } = useFeatures();
  const { t, locale } = useI18n();
  const prefersReducedMotion = Boolean(useReducedMotion());

  const [subView, setSubView] = useState<RoutingSubView>('editor');
  const [bucket, setBucket] = useState<SimpleBucket>('direct');
  const [draftDirect, setDraftDirect] = useState('');
  const [draftProxy, setDraftProxy] = useState('');
  const [draftBlock, setDraftBlock] = useState('');
  const [draftDefaultOut, setDraftDefaultOut] = useState<number>(-1);
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [saveOk, setSaveOk] = useState<string | null>(null);

  const [checkQuery, setCheckQuery] = useState('');
  const [runningApps, setRunningApps] = useState<RunningAppDto[]>([]);
  const [loadingApps, setLoadingApps] = useState(false);
  const [dragRuleIdx, setDragRuleIdx] = useState<number | null>(null);
  const [ruleOrder, setRuleOrder] = useState<string[]>([]);

  const [creating, setCreating] = useState(false);
  const [newName, setNewName] = useState('');
  const [creatingBusy, setCreatingBusy] = useState(false);

  const [updatingRuleSets, setUpdatingRuleSets] = useState(false);
  const [updatingGeo, setUpdatingGeo] = useState(false);

  const activeRoute = useMemo(
    () => routes.find((r) => r.isActive) ?? routes[0] ?? null,
    [routes],
  );

  // Sync draft editor when active route profile changes
  useEffect(() => {
    if (!activeRoute) return;
    setDraftDirect(activeRoute.simple?.direct ?? '');
    setDraftProxy(activeRoute.simple?.proxy ?? '');
    setDraftBlock(activeRoute.simple?.block ?? '');
    setDraftDefaultOut(activeRoute.defaultOutbound ?? -1);
    setDirty(false);
    setSaveError(null);
  }, [activeRoute?.id, activeRoute?.simple?.direct, activeRoute?.simple?.proxy, activeRoute?.simple?.block, activeRoute?.defaultOutbound]);

  const currentText =
    bucket === 'direct' ? draftDirect : bucket === 'proxy' ? draftProxy : draftBlock;

  const setCurrentText = (next: string) => {
    if (bucket === 'direct') setDraftDirect(next);
    else if (bucket === 'proxy') setDraftProxy(next);
    else setDraftBlock(next);
    setDirty(true);
    setSaveError(null);
    setSaveOk(null);
  };

  const ruPresetActive =
    hasAllLines(draftDirect, ['suffix:ru', 'suffix:рф', 'ruleset:geoip-ru']) &&
    hasAllLines(draftProxy, RU_BLOCKED_PROXY_LINES);
  const socialAiActive = hasAllLines(draftProxy, ['suffix:youtube.com', 'suffix:discord.com', 'suffix:chatgpt.com']);
  const banksActive = hasAllLines(draftDirect, ['suffix:gosuslugi.ru', 'suffix:sberbank.ru']);
  const gamesActive = hasAllLines(draftDirect, ['suffix:steampowered.com', 'suffix:epicgames.com']);
  const lanPresetActive = hasAllLines(draftDirect, ['ip:192.168.0.0/16', 'ip:10.0.0.0/8']);
  const adsPresetActive = hasAllLines(draftBlock, ADS_BLOCK_LINES);

  const checkResult = useMemo(() => {
    if (!checkQuery.trim()) return null;
    const previewRoute = activeRoute
      ? {
          ...activeRoute,
          defaultOutbound: draftDefaultOut,
          simple: {
            direct: draftDirect,
            proxy: draftProxy,
            block: draftBlock,
            warpBypass: activeRoute.simple?.warpBypass ?? '',
          },
        }
      : null;
    return matchRouteQuery(checkQuery, previewRoute);
  }, [activeRoute, checkQuery, draftBlock, draftDefaultOut, draftDirect, draftProxy]);

  useEffect(() => {
    if (!activeRoute) return;
    setRuleOrder(activeRoute.rules.map((r) => r.id));
  }, [activeRoute?.id, activeRoute?.rules.length]);

  useEffect(() => {
    if (subView !== 'apps') return;
    let active = true;
    setLoadingApps(true);
    void listRunningApps()
      .then((apps) => {
        if (active) setRunningApps(apps);
      })
      .catch(() => {})
      .finally(() => {
        if (active) setLoadingApps(false);
      });
    return () => {
      active = false;
    };
  }, [subView]);

  const orderedRules = useMemo(() => {
    if (!activeRoute) return [];
    if (!ruleOrder.length) return activeRoute.rules;
    const map = new Map(activeRoute.rules.map((r) => [r.id, r]));
    const out = ruleOrder.map((id) => map.get(id)).filter((r): r is NonNullable<typeof r> => Boolean(r));
    for (const r of activeRoute.rules) {
      if (!ruleOrder.includes(r.id)) out.push(r);
    }
    return out;
  }, [activeRoute, ruleOrder]);

  const setAppRule = (exe: string, target: SimpleBucket) => {
    const line = `process:${exe}`;
    const strip = (txt: string) =>
      txt
        .split(/\r?\n/)
        .filter((l) => l.trim().toLowerCase() !== line.toLowerCase())
        .join('\n');
    const nextDirect = target === 'direct' ? mergeLines(strip(draftDirect), [line]) : strip(draftDirect);
    const nextProxy = target === 'proxy' ? mergeLines(strip(draftProxy), [line]) : strip(draftProxy);
    const nextBlock = target === 'block' ? mergeLines(strip(draftBlock), [line]) : strip(draftBlock);
    setDraftDirect(nextDirect);
    setDraftProxy(nextProxy);
    setDraftBlock(nextBlock);
    setDirty(true);
    void persistSimple(nextDirect, nextProxy, nextBlock, draftDefaultOut, `${exe} → ${target.toUpperCase()}`);
  };

  const getAppBucket = (exe: string): SimpleBucket | null => {
    const line = `process:${exe.toLowerCase()}`;
    if (draftDirect.toLowerCase().split(/\r?\n/).some((l) => l.trim() === line)) return 'direct';
    if (draftProxy.toLowerCase().split(/\r?\n/).some((l) => l.trim() === line)) return 'proxy';
    if (draftBlock.toLowerCase().split(/\r?\n/).some((l) => l.trim() === line)) return 'block';
    return null;
  };

  const persistSimple = async (
    nextDirect: string,
    nextProxy: string,
    nextBlock: string,
    nextDefaultOut: number,
    okLabel: string,
  ) => {
    if (!activeRoute || saving) return;
    setSaving(true);
    setSaveError(null);
    setSaveOk(null);
    try {
      await updateRouteSimple(
        activeRoute.id,
        {
          direct: nextDirect,
          proxy: nextProxy,
          block: nextBlock,
          warpBypass: activeRoute.simple?.warpBypass ?? '',
        },
        nextDefaultOut,
      );
      setDirty(false);
      setSaveOk(okLabel);
    } catch (err) {
      setSaveError(err instanceof Error ? err.message : 'Invalid routing rules.');
    } finally {
      setSaving(false);
    }
  };

  const handleApplyRuPreset = () => {
    const nextDirect = mergeLines(draftDirect, RU_BYPASS_LINES);
    const nextProxy = mergeLines(draftProxy, RU_BLOCKED_PROXY_LINES);
    setDraftDirect(nextDirect);
    setDraftProxy(nextProxy);
    setBucket('direct');
    setDirty(true);
    void persistSimple(
      nextDirect,
      nextProxy,
      draftBlock,
      -1,
      'RU без VPN applied (+ blocked .ru via VPN).',
    );
  };

  const handleApplySocialAiPreset = () => {
    const nextProxy = mergeLines(draftProxy, SOCIAL_AI_PROXY_LINES);
    setDraftProxy(nextProxy);
    setBucket('proxy');
    setDirty(true);
    void persistSimple(draftDirect, nextProxy, draftBlock, draftDefaultOut, 'YT + Discord + AI applied.');
  };

  const handleApplyBanksPreset = () => {
    const nextDirect = mergeLines(draftDirect, BANKS_GOS_DIRECT_LINES);
    setDraftDirect(nextDirect);
    setBucket('direct');
    setDirty(true);
    void persistSimple(nextDirect, draftProxy, draftBlock, draftDefaultOut, 'Banks & Gosuslugi direct applied.');
  };

  const handleApplyGamesPreset = () => {
    const nextDirect = mergeLines(draftDirect, GAMES_LOW_PING_DIRECT_LINES);
    setDraftDirect(nextDirect);
    setBucket('direct');
    setDirty(true);
    void persistSimple(nextDirect, draftProxy, draftBlock, draftDefaultOut, 'Gaming direct preset applied.');
  };

  const handleApplyLanPreset = () => {
    const nextDirect = mergeLines(draftDirect, LAN_DIRECT_LINES);
    setDraftDirect(nextDirect);
    setBucket('direct');
    setDirty(true);
    void persistSimple(nextDirect, draftProxy, draftBlock, draftDefaultOut, 'LAN bypass applied.');
  };

  const handleApplyAdsPreset = () => {
    const nextBlock = mergeLines(draftBlock, ADS_BLOCK_LINES);
    setDraftBlock(nextBlock);
    setBucket('block');
    setDirty(true);
    void persistSimple(draftDirect, draftProxy, nextBlock, draftDefaultOut, 'Ads block applied.');
  };

  const handleCreateProfile = async () => {
    const trimmed = newName.trim();
    if (!trimmed || creatingBusy) return;
    setCreatingBusy(true);
    try {
      const created = await createRouteProfile(trimmed, -1);
      if (created) {
        setNewName('');
        setCreating(false);
        setSubView('editor');
      }
    } finally {
      setCreatingBusy(false);
    }
  };

  const handleUpdateRuleSets = async () => {
    if (updatingRuleSets) return;
    setUpdatingRuleSets(true);
    setSaveError(null);
    try {
      await updateRuleSets();
      setSaveOk('Rule-sets updated.');
    } finally {
      setUpdatingRuleSets(false);
    }
  };

  const handleUpdateGeo = async () => {
    if (updatingGeo) return;
    setUpdatingGeo(true);
    setSaveError(null);
    try {
      await updateGeoAssets();
      setSaveOk('Geo-assets updated.');
    } finally {
      setUpdatingGeo(false);
    }
  };

  const handleShareBundle = () => {
    const nodeUri = activeProfile?.shareLink?.trim() || undefined;
    const subUrl = groups.find((g) => g.url?.trim())?.url?.trim() || undefined;
    const bundleName = activeProfile?.name || activeRoute?.name || 'Aether Bundle';
    const bundleUri = encodeShareBundle({
      v: 1,
      name: bundleName,
      ...(nodeUri ? { nodeUri } : {}),
      ...(subUrl ? { subUrl } : {}),
      ...(activeRoute
        ? {
            routeName: activeRoute.name,
            defaultOutbound: draftDefaultOut,
            simple: {
              proxy: draftProxy,
              direct: draftDirect,
              block: draftBlock,
              warpBypass: activeRoute.simple?.warpBypass ?? '',
            },
          }
        : {}),
    });
    openQrShow(
      activeRoute ? `${bundleName} · ${activeRoute.name}` : bundleName,
      bundleUri,
    );
  };

  return (
    <div className="flex flex-col flex-1 min-h-full">
      {/* Sub-navigation underline strip */}
      <div className="flex items-center gap-6 pb-3 mb-3 border-b border-white/[0.04] shrink-0">
        {(
          [
            { id: 'editor', label: t.routing.simpleRules },
            { id: 'flow', label: locale === 'ru' ? 'Поток' : 'Flow' },
            { id: 'rules', label: t.routing.allRules },
            { id: 'apps', label: t.routing.apps },
            { id: 'connections', label: `${t.routing.connections} (${connections.length})` },
          ] as const
        ).map((item) => {
          const isActive = subView === item.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => setSubView(item.id)}
              className={`relative pb-1 text-[12px] font-[450] tabular-nums transition-colors ${
                isActive
                  ? 'text-[#F4F4F6]'
                  : 'text-[#6E6E78] hover:text-[#C4C4CE]'
              }`}
            >
              {item.label}
              {isActive && (
                <motion.span
                  layoutId="routingSubTab"
                  transition={
                    prefersReducedMotion
                      ? { duration: 0.01 }
                      : TAB_HAIRLINE_TRANSITION
                  }
                  className="absolute bottom-[-13px] left-0 right-0 h-[1px] bg-[#D0D0D8]"
                />
              )}
            </button>
          );
        })}

        <button
          type="button"
          onClick={handleShareBundle}
          className="ml-auto inline-flex items-center gap-1.5 h-[24px] px-2.5 rounded-[6px] border border-white/[0.08] bg-white/[0.02] text-[11px] text-[#9A9AA4] hover:border-white/[0.2] hover:text-[#F4F4F6] transition-colors shrink-0"
          title={locale === 'ru' ? 'Поделиться QR-бандлом маршрутизации' : 'Share routing bundle as QR'}
        >
          <Share2 className="h-3 w-3" strokeWidth={1.6} />
          <span>{locale === 'ru' ? 'Поделиться' : 'Share'}</span>
        </button>
      </div>

      {/* Active Route Profile Selector + New / Delete */}
      {subView !== 'connections' && (
        <div className="flex items-center gap-2.5 pb-3 mb-3 border-b border-white/[0.04] flex-wrap shrink-0">
          {routes.map((profile, idx) => (
            <div key={profile.id} className="group flex items-center gap-1.5">
              {idx > 0 && (
                <span aria-hidden="true" className="text-[11px] text-[#4E4E58] mr-1">
                  ·
                </span>
              )}
              <button
                type="button"
                onClick={() => void setActiveRouteProfile(profile.id)}
                className={`text-[12px] pb-0.5 border-b transition-colors ${
                  profile.isActive
                    ? 'text-[#F4F4F6] border-white/[0.34]'
                    : 'text-[#6E6E78] border-transparent hover:text-[#C4C4CE]'
                }`}
              >
                {profile.name}
              </button>
              {routes.length > 1 && (
                <button
                  type="button"
                  aria-label={`Delete route profile ${profile.name}`}
                  onClick={() => void deleteRouteProfile(profile.id)}
                  className="opacity-0 group-hover:opacity-65 hover:!opacity-100 text-[#6E6E78] hover:text-[#C06C6C] text-[12px] leading-none transition-opacity"
                >
                  ×
                </button>
              )}
            </div>
          ))}

          <span className="ml-auto flex items-center">
            {!creating ? (
              <button
                type="button"
                onClick={() => {
                  setCreating(true);
                  setNewName('');
                }}
                className="text-[11.5px] text-[#6E6E78] hover:text-[#F4F4F6] transition-colors"
              >
                + New Profile
              </button>
            ) : (
              <span className="inline-flex items-center gap-2">
                <input
                  autoFocus
                  type="text"
                  value={newName}
                  onChange={(e) => setNewName(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') {
                      e.preventDefault();
                      void handleCreateProfile();
                    } else if (e.key === 'Escape') {
                      setCreating(false);
                    }
                  }}
                  placeholder="Profile name"
                  className="w-[130px] bg-transparent border-b border-white/[0.18] focus:border-white/[0.4] text-[12px] text-[#F4F4F6] placeholder-[#4E4E58] pb-0.5 focus:outline-none focus-visible:shadow-none"
                />
                <button
                  type="button"
                  disabled={!newName.trim() || creatingBusy}
                  onClick={() => void handleCreateProfile()}
                  className="text-[11.5px] text-[#D4D4DC] hover:text-[#F4F4F6] disabled:text-[#4E4E58] transition-colors"
                >
                  Add
                </button>
                <button
                  type="button"
                  onClick={() => setCreating(false)}
                  className="text-[11.5px] text-[#6E6E78] hover:text-[#C4C4CE] transition-colors"
                >
                  Cancel
                </button>
              </span>
            )}
          </span>
        </div>
      )}

      {subView === 'editor' && (
        <div className="flex flex-col flex-1 min-h-0">
          {/* One-click Presets Row */}
          <div className="flex items-center gap-2 flex-wrap mb-4 shrink-0">
            <span className="text-[10px] font-medium uppercase tracking-[0.09em] text-[#5E5E68] mr-1">
              Presets
            </span>
            <button
              type="button"
              disabled={!activeRoute || saving}
              onClick={handleApplyRuPreset}
              className={`h-[26px] px-2.5 rounded-[7px] border text-[11.5px] transition-colors disabled:opacity-45 ${
                ruPresetActive
                  ? 'border-white/[0.22] bg-white/[0.06] text-[#F4F4F6]'
                  : 'border-white/[0.08] bg-white/[0.02] text-[#A4A4B0] hover:border-white/[0.18] hover:text-[#F4F4F6]'
              }`}
            >
              {ruPresetActive ? 'RU без VPN ✓' : '+ RU без VPN'}
            </button>
            <button
              type="button"
              disabled={!activeRoute || saving}
              onClick={handleApplySocialAiPreset}
              className={`h-[26px] px-2.5 rounded-[7px] border text-[11.5px] transition-colors disabled:opacity-45 ${
                socialAiActive
                  ? 'border-white/[0.22] bg-white/[0.06] text-[#F4F4F6]'
                  : 'border-white/[0.08] bg-white/[0.02] text-[#A4A4B0] hover:border-white/[0.18] hover:text-[#F4F4F6]'
              }`}
            >
              {socialAiActive ? 'YT + AI ✓' : '+ YT + AI'}
            </button>
            <button
              type="button"
              disabled={!activeRoute || saving}
              onClick={handleApplyBanksPreset}
              className={`h-[26px] px-2.5 rounded-[7px] border text-[11.5px] transition-colors disabled:opacity-45 ${
                banksActive
                  ? 'border-white/[0.22] bg-white/[0.06] text-[#F4F4F6]'
                  : 'border-white/[0.08] bg-white/[0.02] text-[#A4A4B0] hover:border-white/[0.18] hover:text-[#F4F4F6]'
              }`}
            >
              {banksActive ? 'Банки ✓' : '+ Банки'}
            </button>
            <button
              type="button"
              disabled={!activeRoute || saving}
              onClick={handleApplyGamesPreset}
              className={`h-[26px] px-2.5 rounded-[7px] border text-[11.5px] transition-colors disabled:opacity-45 ${
                gamesActive
                  ? 'border-white/[0.22] bg-white/[0.06] text-[#F4F4F6]'
                  : 'border-white/[0.08] bg-white/[0.02] text-[#A4A4B0] hover:border-white/[0.18] hover:text-[#F4F4F6]'
              }`}
            >
              {gamesActive ? 'Игры ✓' : '+ Игры'}
            </button>
            <button
              type="button"
              disabled={!activeRoute || saving}
              onClick={handleApplyLanPreset}
              className={`h-[26px] px-2.5 rounded-[7px] border text-[11.5px] transition-colors disabled:opacity-45 ${
                lanPresetActive
                  ? 'border-white/[0.22] bg-white/[0.06] text-[#F4F4F6]'
                  : 'border-white/[0.08] bg-white/[0.02] text-[#A4A4B0] hover:border-white/[0.18] hover:text-[#F4F4F6]'
              }`}
            >
              {lanPresetActive ? 'LAN Direct ✓' : '+ LAN Direct'}
            </button>
            <button
              type="button"
              disabled={!activeRoute || saving}
              onClick={handleApplyAdsPreset}
              className={`h-[26px] px-2.5 rounded-[7px] border text-[11.5px] transition-colors disabled:opacity-45 ${
                adsPresetActive
                  ? 'border-white/[0.22] bg-white/[0.06] text-[#F4F4F6]'
                  : 'border-white/[0.08] bg-white/[0.02] text-[#A4A4B0] hover:border-white/[0.18] hover:text-[#F4F4F6]'
              }`}
            >
              {adsPresetActive ? 'Ads Block ✓' : '+ Ads Block'}
            </button>

            {/* Default outbound switcher */}
            <span className="ml-auto flex items-center gap-2 text-[11px] text-[#6E6E78]">
              <span>Default:</span>
              <button
                type="button"
                onClick={() => {
                  setDraftDefaultOut(-1);
                  setDirty(true);
                }}
                className={`transition-colors ${
                  draftDefaultOut === -1
                    ? 'text-[#F4F4F6]'
                    : 'text-[#6E6E78] hover:text-[#B8B8C4]'
                }`}
              >
                Proxy
              </button>
              <span aria-hidden="true" className="text-[#4E4E58]">/</span>
              <button
                type="button"
                onClick={() => {
                  setDraftDefaultOut(-2);
                  setDirty(true);
                }}
                className={`transition-colors ${
                  draftDefaultOut === -2
                    ? 'text-[#F4F4F6]'
                    : 'text-[#6E6E78] hover:text-[#B8B8C4]'
                }`}
              >
                Direct
              </button>
            </span>
          </div>

          {/* Inline Route Tester: "Where will this site go?" */}
          <div className="mb-3 flex items-center gap-2.5 border-b border-[var(--border-hairline)] pb-2 shrink-0">
            <Search className="h-3.5 w-3.5 text-[var(--text-muted)] shrink-0" strokeWidth={1.5} />
            <input
              type="text"
              value={checkQuery}
              onChange={(e) => setCheckQuery(e.target.value)}
              placeholder={`${t.routing.checkRoute}: myip.ru, youtube.com, 192.168.1.1`}
              aria-label="Check route destination"
              className="flex-1 min-w-0 bg-transparent text-[12px] text-[var(--text-primary)] placeholder:text-[var(--text-dim)] focus:outline-none focus-visible:shadow-none"
            />
            {checkResult && (
              <span
                className="shrink-0 text-[10.5px] uppercase tracking-[0.07em] font-medium"
                style={{
                  color:
                    checkResult.action === 'block'
                      ? '#C06C6C'
                      : checkResult.action === 'proxy'
                        ? 'var(--accent-color)'
                        : '#4EA885',
                }}
                title={`${checkResult.matchedRule} — ${checkResult.reason}`}
              >
                {checkResult.action} · {checkResult.matchedRule}
              </span>
            )}
          </div>
          {checkResult && (
            <p className="text-[10.5px] text-[var(--text-muted)] mb-2 -mt-1.5 leading-[1.35] shrink-0">
              {checkResult.reason}
            </p>
          )}

          {/* Simple Bucket Switcher */}
          <div className="flex items-center gap-5 mb-2 shrink-0">
            {(['direct', 'proxy', 'block'] as const).map((id) => {
              const isActive = bucket === id;
              const lineCount = (
                id === 'direct' ? draftDirect : id === 'proxy' ? draftProxy : draftBlock
              )
                .split(/\r?\n/)
                .filter((l) => l.trim().length > 0).length;
              return (
                <button
                  key={id}
                  type="button"
                  onClick={() => setBucket(id)}
                  className={`pb-1 text-[11.5px] tabular-nums border-b transition-colors ${
                    isActive
                      ? 'text-[#F4F4F6] border-white/[0.34]'
                      : 'text-[#6E6E78] border-transparent hover:text-[#B8B8C4]'
                  }`}
                >
                  {BUCKET_META[id].label}
                  {lineCount > 0 && (
                    <span className="ml-1.5 text-[10.5px] text-[#5E5E68]">
                      {lineCount}
                    </span>
                  )}
                </button>
              );
            })}
          </div>

          <p className="text-[11px] text-[#5E5E68] mb-2 leading-[1.35] shrink-0">
            {BUCKET_META[bucket].hint}
            {bucket === 'direct' && ruPresetActive
              ? ' Note: .ru sites hosted abroad and blocked by ISP (e.g. myip.ru) need domain:<host> in Proxy.'
              : ''}
          </p>

          <textarea
            value={currentText}
            onChange={(e) => setCurrentText(e.target.value)}
            placeholder={BUCKET_META[bucket].placeholder}
            aria-label={`${BUCKET_META[bucket].label} routing rules`}
            spellCheck={false}
            className="flex-1 min-h-[160px] w-full resize-none rounded-[8px] border border-white/[0.08] bg-[rgba(255,255,255,0.02)] px-3.5 py-2.5 font-mono text-[11.5px] leading-[1.6] text-[#DCDCE2] placeholder-[#4A4A54] selectable focus:border-white/[0.22] focus:outline-none focus-visible:shadow-none aether-scroll"
          />

          <div className="mt-3 flex items-center justify-between gap-4 shrink-0">
            <div className="flex items-center gap-5">
              <button
                type="button"
                disabled={updatingRuleSets}
                onClick={() => void handleUpdateRuleSets()}
                className="text-[11.5px] text-[#7E7E8A] hover:text-[#F4F4F6] disabled:text-[#5E5E68] transition-colors"
              >
                {updatingRuleSets ? 'Updating...' : 'Update Rule-Sets'}
              </button>
              <button
                type="button"
                disabled={updatingGeo}
                onClick={() => void handleUpdateGeo()}
                className="text-[11.5px] text-[#7E7E8A] hover:text-[#F4F4F6] disabled:text-[#5E5E68] transition-colors"
              >
                {updatingGeo ? 'Updating...' : 'Update Geo-Assets'}
              </button>
            </div>

            <div className="flex items-center gap-3">
              <AnimatePresence mode="wait">
                {saveError ? (
                  <motion.span
                    key="err"
                    initial={{ opacity: 0 }}
                    animate={{ opacity: 1 }}
                    exit={{ opacity: 0 }}
                    transition={{ duration: 0.16, ease: AETHER_EASE_VELVET }}
                    className="text-[11px] text-[#C06C6C] max-w-[240px] truncate"
                    title={saveError}
                  >
                    {saveError}
                  </motion.span>
                ) : saveOk ? (
                  <motion.span
                    key="ok"
                    initial={{ opacity: 0 }}
                    animate={{ opacity: 1 }}
                    exit={{ opacity: 0 }}
                    transition={{ duration: 0.16, ease: AETHER_EASE_VELVET }}
                    className="text-[11px] text-[#6E6E78]"
                  >
                    {saveOk}
                  </motion.span>
                ) : null}
              </AnimatePresence>

              <button
                type="button"
                disabled={!activeRoute || saving || !dirty}
                onClick={() =>
                  void persistSimple(
                    draftDirect,
                    draftProxy,
                    draftBlock,
                    draftDefaultOut,
                    'Saved & applied.',
                  )
                }
                className={`h-[28px] px-3.5 rounded-[7px] border text-[12px] transition-colors ${
                  dirty
                    ? 'border-white/[0.24] bg-white/[0.08] text-[#F4F4F6] hover:bg-white/[0.12]'
                    : 'border-white/[0.06] bg-transparent text-[#5E5E68]'
                } disabled:cursor-not-allowed`}
              >
                {saving ? 'Saving...' : 'Save Rules'}
              </button>
            </div>
          </div>
        </div>
      )}

      {subView === 'flow' && <LiveTrafficFlow />}

      {subView === 'rules' && (
        <div className="flex flex-col flex-1">
          {orderedRules.length > 0 ? (
            <div className="flex flex-col">
              {orderedRules.map((rule, idx) => {
                const actionColor =
                  rule.action === 'block'
                    ? 'text-[#C06C6C]/85'
                    : rule.action === 'proxy'
                      ? 'text-[#9A9AA4]'
                      : 'text-[#7A7A84]';

                return (
                  <div
                    key={rule.id}
                    draggable
                    onDragStart={() => setDragRuleIdx(idx)}
                    onDragOver={(e) => e.preventDefault()}
                    onDrop={() => {
                      if (dragRuleIdx === null || dragRuleIdx === idx) {
                        setDragRuleIdx(null);
                        return;
                      }
                      const next = orderedRules.map((r) => r.id);
                      const [moved] = next.splice(dragRuleIdx, 1);
                      next.splice(idx, 0, moved);
                      setRuleOrder(next);
                      setDragRuleIdx(null);
                    }}
                    className={`h-[44px] flex items-center gap-3 border-b border-white/[0.04] cursor-grab active:cursor-grabbing ${
                      dragRuleIdx === idx ? 'opacity-50' : ''
                    }`}
                  >
                    <GripVertical className="h-3.5 w-3.5 text-[var(--text-dim)] shrink-0" strokeWidth={1.5} />
                    <span className="w-[60px] shrink-0 text-[10px] font-medium tracking-[0.09em] text-[#666670] uppercase">
                      {rule.matchType}
                    </span>
                    <span
                      className={`flex-1 min-w-0 truncate text-[13px] transition-colors ${
                        rule.enabled ? 'text-[#DCDCE2]' : 'text-[#5E5E68]'
                      }`}
                      title={rule.pattern || rule.name}
                    >
                      {rule.pattern || rule.name}
                    </span>
                    <span
                      className={`w-[48px] shrink-0 text-right text-[10.5px] uppercase tracking-[0.06em] ${
                        rule.enabled ? actionColor : 'text-[#4E4E58]'
                      }`}
                    >
                      {rule.action}
                    </span>
                    <HairlineToggle
                      size="sm"
                      checked={rule.enabled}
                      label={`Toggle rule ${rule.name}`}
                      onChange={() =>
                        void toggleRouteRule(activeRoute!.id, rule.id)
                      }
                    />
                  </div>
                );
              })}
            </div>
          ) : (
            <div className="py-12 text-center">
              <p className="text-[12.5px] text-[#6E6E78]">
                No rules in this profile yet.
              </p>
            </div>
          )}
        </div>
      )}

      {subView === 'apps' && (
        isAndroidEnv() ? (
          <AndroidAppSplitPanel />
        ) : (
        <div className="flex flex-col flex-1">
          {loadingApps ? (
            <div className="py-12 text-center text-[12px] text-[var(--text-muted)]">
              Loading apps...
            </div>
          ) : runningApps.length === 0 ? (
            <div className="py-12 text-center text-[12px] text-[var(--text-muted)]">
              No windowed apps detected.
            </div>
          ) : (
            <div className="flex flex-col">
              {runningApps.map((app) => {
                const current = getAppBucket(app.exe);
                return (
                  <div
                    key={app.path}
                    className="h-[44px] flex items-center justify-between gap-3 border-b border-[var(--border-hairline)]"
                  >
                    <div className="min-w-0">
                      <div className="text-[12.5px] text-[var(--text-primary)] truncate">
                        {app.name}
                      </div>
                      <div className="text-[10.5px] font-mono text-[var(--text-muted)] truncate">
                        {app.exe}
                      </div>
                    </div>
                    <div className="inline-flex rounded-[7px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] p-0.5 shrink-0">
                      {(['proxy', 'direct', 'block'] as const).map((b) => (
                        <button
                          key={b}
                          type="button"
                          onClick={() => setAppRule(app.exe, b)}
                          className={`h-[22px] px-2 rounded-[5px] text-[10px] uppercase tracking-[0.05em] transition-colors ${
                            current === b
                              ? 'bg-[var(--surface-glass-active)] text-[var(--text-primary)]'
                              : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                          }`}
                        >
                          {b}
                        </button>
                      ))}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
        )
      )}

      {subView === 'connections' && (
        <div className="flex flex-col flex-1">
          {connections.length === 0 ? (
            <div className="flex-1 flex flex-col items-center justify-center py-14 text-center">
              <p className="text-[13px] text-[#8A8A94]">
                No active connections.
              </p>
              <p className="text-[11.5px] text-[#5E5E68] mt-1.5">
                {status?.connectionState === 'connected'
                  ? 'New outbound streams will appear here automatically.'
                  : 'Connect to inspect live traffic streams.'}
              </p>
            </div>
          ) : (
            <div className="flex flex-col">
              {connections.map((conn) => (
                <div
                  key={conn.id}
                  className="group h-[48px] flex items-center gap-4 border-b border-white/[0.04]"
                >
                  <div className="flex-1 min-w-0">
                    <div className="text-[13px] text-[#DCDCE2] truncate leading-[1.25]">
                      {conn.destination}
                    </div>
                    <div className="text-[10.5px] text-[#666670] truncate leading-[1.3] mt-0.5">
                      {conn.processName ?? 'system'} · {conn.network.toUpperCase()} · {conn.outbound}
                    </div>
                  </div>
                  <div className="flex items-center gap-3 shrink-0 tabular-nums text-[11.5px] text-[#8E8E98]">
                    <span>↓ {formatBytesCompact(conn.downloadBytes)}</span>
                    <span>↑ {formatBytesCompact(conn.uploadBytes)}</span>
                  </div>
                  <button
                    type="button"
                    aria-label={`Close connection to ${conn.destination}`}
                    onClick={() => void closeConnection(conn.id)}
                    className="w-5 text-center opacity-0 group-hover:opacity-70 hover:!opacity-100 focus-visible:opacity-100 text-[#8E8E98] hover:text-[#C06C6C] transition-opacity text-[14px] leading-none"
                  >
                    ×
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
