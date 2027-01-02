import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { AnimatePresence, motion, useReducedMotion } from 'framer-motion';
import { AlertTriangle, GripVertical, Plus, RotateCw, Search, Share2, X } from 'lucide-react';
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

type RoutingSubView = 'editor' | 'flow' | 'rules' | 'apps';
type SimpleBucket = 'direct' | 'proxy' | 'block';
type RuleBadgeKind = 'app' | 'domain' | 'zone' | 'list' | 'ip' | 'keyword' | 'regex' | 'rule';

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


function normalizeRuleLines(raw: string): string {
  return raw
    .split(/\r?\n/)
    .map((line) => {
      const trimmed = line.trim();
      if (!trimmed) return '';
      const procMatch = /^(?:processname|process_name|process|exe)\s*:\s*(.+)$/i.exec(trimmed);
      if (procMatch) return `processName:${procMatch[1].trim()}`;
      const pathMatch = /^(?:processpath|process_path)\s*:\s*(.+)$/i.exec(trimmed);
      if (pathMatch) return `processPath:${pathMatch[1].trim()}`;
      return trimmed;
    })
    .filter(Boolean)
    .join('\n')
    .concat(raw.trim() ? '\n' : '');
}

function parseQuickRule(rawInput: string): string | null {
  const trimmed = rawInput.trim();
  if (!trimmed) return null;

  const procMatch = /^(?:processname|process_name|process|exe)\s*:\s*(.+)$/i.exec(trimmed);
  if (procMatch) return `processName:${procMatch[1].trim()}`;
  const pathMatch = /^(?:processpath|process_path)\s*:\s*(.+)$/i.exec(trimmed);
  if (pathMatch) return `processPath:${pathMatch[1].trim()}`;

  const prefixMatch = /^(suffix|domain|keyword|regex|ruleset|ip|cidr|geoip|geosite)\s*:\s*(.+)$/i.exec(trimmed);
  if (prefixMatch) {
    const prefix = prefixMatch[1].toLowerCase();
    const value = prefixMatch[2].trim();
    if (!value) return null;
    return `${prefix}:${value}`;
  }

  if (/\.exe$/i.test(trimmed)) {
    return /[\\/]/.test(trimmed) ? `processPath:${trimmed}` : `processName:${trimmed}`;
  }

  if (
    /^\d{1,3}(?:\.\d{1,3}){3}(?:\/\d{1,2})?$/.test(trimmed) ||
    (/^[0-9a-fA-F:]+(?:\/\d{1,3})?$/.test(trimmed) && trimmed.includes(':'))
  ) {
    return trimmed;
  }

  let host = trimmed
    .replace(/^[a-zA-Z][a-zA-Z0-9+.-]*:\/\//, '')
    .split(/[/?#]/)[0]
    .replace(/:\d+$/, '')
    .trim()
    .toLowerCase();

  if (!host) return null;
  host = host.replace(/^www\./, '').replace(/^\.+/, '');
  if (!host) return null;

  return `suffix:${host}`;
}

function splitRuleLines(raw: string): string[] {
  return raw
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter(Boolean);
}

function isProcessRuleLine(line: string): boolean {
  return /^(?:processname|process_name|processpath|process_path|process|exe)\s*:/i.test(
    line.trim(),
  );
}

function stripProcessRuleLines(raw: string): string {
  const kept = splitRuleLines(raw).filter((l) => !isProcessRuleLine(l));
  return kept.length > 0 ? `${kept.join('\n')}\n` : '';
}

function stripAppRuleLines(raw: string, exe: string): string {
  const exeLower = exe.trim().toLowerCase();
  const kept = splitRuleLines(raw).filter((line) => {
    const match = /^(?:processname|process_name|process|exe)\s*:\s*(.+)$/i.exec(line);
    if (!match) return true;
    return match[1].trim().toLowerCase() !== exeLower;
  });
  return kept.length > 0 ? `${kept.join('\n')}\n` : '';
}

function removeLineAt(raw: string, index: number): string {
  const lines = splitRuleLines(raw);
  lines.splice(index, 1);
  return lines.length > 0 ? `${lines.join('\n')}\n` : '';
}

function stripNormalizedLine(raw: string, target: string): string {
  const needle = target.trim().toLowerCase();
  const kept = splitRuleLines(raw).filter((l) => {
    const norm = normalizeRuleLines(l).trim().toLowerCase();
    return l.toLowerCase() !== needle && norm !== needle;
  });
  return kept.length > 0 ? `${kept.join('\n')}\n` : '';
}

function describeRule(
  rawLine: string,
  isRu: boolean,
): { badge: string; label: string; kind: RuleBadgeKind } {
  const line = rawLine.trim();
  const lower = line.toLowerCase();

  const procMatch = /^(?:processname|process_name|process|exe)\s*:\s*(.+)$/i.exec(line);
  if (procMatch) {
    return { badge: isRu ? 'Приложение' : 'App', label: procMatch[1].trim(), kind: 'app' };
  }
  const pathMatch = /^(?:processpath|process_path)\s*:\s*(.+)$/i.exec(line);
  if (pathMatch) {
    return { badge: isRu ? 'Приложение' : 'App', label: pathMatch[1].trim(), kind: 'app' };
  }
  if (lower.startsWith('domain:')) {
    return { badge: isRu ? 'Домен' : 'Domain', label: line.slice(7).trim(), kind: 'domain' };
  }
  if (lower.startsWith('suffix:')) {
    const val = line.slice(7).trim();
    const isTld = !val.includes('.');
    return {
      badge: isRu ? (isTld ? 'Зона' : 'Домен') : isTld ? 'Zone' : 'Domain',
      label: isTld ? `.${val.replace(/^\./, '')}` : val,
      kind: isTld ? 'zone' : 'domain',
    };
  }
  if (lower.startsWith('ruleset:') || lower.startsWith('geosite:')) {
    const val = line.slice(line.indexOf(':') + 1).trim();
    return { badge: isRu ? 'Список' : 'List', label: val, kind: 'list' };
  }
  if (lower.startsWith('ip:') || lower.startsWith('cidr:') || lower.startsWith('geoip:')) {
    const val = line.slice(line.indexOf(':') + 1).trim();
    return { badge: isRu ? 'IP / сеть' : 'IP / CIDR', label: val, kind: 'ip' };
  }
  if (lower.startsWith('keyword:')) {
    return { badge: isRu ? 'Слово' : 'Keyword', label: line.slice(8).trim(), kind: 'keyword' };
  }
  if (lower.startsWith('regex:')) {
    return { badge: isRu ? 'Шаблон' : 'Regex', label: line.slice(6).trim(), kind: 'regex' };
  }
  if (
    /^\d{1,3}(?:\.\d{1,3}){3}(?:\/\d{1,2})?$/.test(line) ||
    (/^[0-9a-fA-F:]+(?:\/\d{1,3})?$/.test(line) && line.includes(':'))
  ) {
    return { badge: isRu ? 'IP / сеть' : 'IP / CIDR', label: line, kind: 'ip' };
  }
  if (/\.exe$/i.test(line)) {
    return { badge: isRu ? 'Приложение' : 'App', label: line, kind: 'app' };
  }
  return { badge: isRu ? 'Правило' : 'Rule', label: line, kind: 'rule' };
}

const BADGE_STYLE: Record<RuleBadgeKind, string> = {
  app: 'border-[#A78BFA]/25 bg-[#A78BFA]/10 text-[#C4B5FD]',
  domain: 'border-[#60A5FA]/25 bg-[#60A5FA]/10 text-[#93C5FD]',
  zone: 'border-[#4EA885]/25 bg-[#4EA885]/10 text-[#6EE7B7]',
  list: 'border-[#C49B5F]/25 bg-[#C49B5F]/10 text-[#E5C07B]',
  ip: 'border-[#7DD3FC]/25 bg-[#7DD3FC]/10 text-[#BAE6FD]',
  keyword: 'border-[var(--border-hairline)] bg-[var(--surface-glass)] text-[var(--text-secondary)]',
  regex: 'border-[var(--border-hairline)] bg-[var(--surface-glass)] text-[var(--text-secondary)]',
  rule: 'border-[var(--border-hairline)] bg-[var(--surface-glass)] text-[var(--text-secondary)]',
};

const BUCKET_META: Record<
  SimpleBucket,
  {
    label: string;
    labelRu: string;
    shortLabel: string;
    shortLabelRu: string;
    placeholder: string;
    hint: string;
    hintRu: string;
  }
> = {
  direct: {
    label: 'Direct',
    labelRu: 'Напрямую',
    shortLabel: 'Direct',
    shortLabelRu: 'Напрямую',
    placeholder: 'suffix:ru\nsuffix:рф\nprocessName:example.exe\nruleset:geoip-ru',
    hint: 'One entry per line: suffix:, domain:, keyword:, regex:, ruleset:, processName:, process:, or CIDR.',
    hintRu: 'По одному правилу на строку: suffix:, domain:, keyword:, ruleset:, processName: или CIDR.',
  },
  proxy: {
    label: 'VPN',
    labelRu: 'Через VPN',
    shortLabel: 'VPN',
    shortLabelRu: 'VPN',
    placeholder: 'suffix:youtube.com\nprocessName:discord.exe\nruleset:geosite-ru-blocked',
    hint: 'Forces matching domains, IPs, processName:app.exe, or rule-sets through the active VPN server.',
    hintRu: 'Направляет сайты, IP, processName:app.exe и списки через активный VPN-сервер.',
  },
  block: {
    label: 'Block',
    labelRu: 'Блок',
    shortLabel: 'Block',
    shortLabelRu: 'Блок',
    placeholder: 'ruleset:geosite-category-ads-all\nprocessName:example.exe',
    hint: 'Rejects matching ads, trackers, domains, or processName:app.exe cleanly.',
    hintRu: 'Блокирует рекламу, трекеры, домены или processName:app.exe.',
  },
};

export function RoutingTab() {
  const {
    routes,
    connections,
    activeProfile,
    groups,
    setActiveRouteProfile,
    createRouteProfile,
    updateRouteSimple,
    deleteRouteProfile,
    toggleRouteRule,
    updateRuleSets,
    updateGeoAssets,
    notify,
  } = useAether();
  const { openQrShow } = useFeatures();
  const { t, locale } = useI18n();
  const prefersReducedMotion = Boolean(useReducedMotion());

  const [subView, setSubView] = useState<RoutingSubView>('editor');
  const [bucket, setBucket] = useState<SimpleBucket>('direct');
  const [textMode, setTextMode] = useState(false);
  const [quickInput, setQuickInput] = useState('');
  const [quickTarget, setQuickTarget] = useState<SimpleBucket>('direct');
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
  const [appSearch, setAppSearch] = useState('');
  const [appFilter, setAppFilter] = useState<'all' | 'running'>('all');
  const appsReqIdRef = useRef(0);
  const [dragRuleIdx, setDragRuleIdx] = useState<number | null>(null);
  const [ruleOrder, setRuleOrder] = useState<string[]>([]);

  const [creating, setCreating] = useState(false);
  const [newName, setNewName] = useState('');
  const [creatingBusy, setCreatingBusy] = useState(false);

  const [updatingRuleSets, setUpdatingRuleSets] = useState(false);
  const [updatingGeo, setUpdatingGeo] = useState(false);
  const [resetConfirm, setResetConfirm] = useState(false);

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
    setResetConfirm(false);
  }, [activeRoute?.id, activeRoute?.simple?.direct, activeRoute?.simple?.proxy, activeRoute?.simple?.block, activeRoute?.defaultOutbound]);

  useEffect(() => {
    setResetConfirm(false);
  }, [subView]);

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

  const isRu = locale === 'ru';
  const currentLines = useMemo(() => splitRuleLines(currentText), [currentText]);

  const hasDirectApps = useMemo(
    () => splitRuleLines(draftDirect).some(isProcessRuleLine),
    [draftDirect],
  );
  const hasProxyApps = useMemo(
    () => splitRuleLines(draftProxy).some(isProcessRuleLine),
    [draftProxy],
  );
  const hasAppSplitConflict = hasDirectApps && hasProxyApps;

  const handleQuickAdd = (e?: React.FormEvent) => {
    if (e) e.preventDefault();
    const parsed = parseQuickRule(quickInput);
    if (!parsed) return;

    const cleanDirect = stripNormalizedLine(draftDirect, parsed);
    const cleanProxy = stripNormalizedLine(draftProxy, parsed);
    const cleanBlock = stripNormalizedLine(draftBlock, parsed);

    const nextDirect = quickTarget === 'direct' ? mergeLines(cleanDirect, [parsed]) : cleanDirect;
    const nextProxy = quickTarget === 'proxy' ? mergeLines(cleanProxy, [parsed]) : cleanProxy;
    const nextBlock = quickTarget === 'block' ? mergeLines(cleanBlock, [parsed]) : cleanBlock;

    setDraftDirect(nextDirect);
    setDraftProxy(nextProxy);
    setDraftBlock(nextBlock);
    setBucket(quickTarget);
    setQuickInput('');
    setDirty(true);
    setSaveError(null);
    const actionLabel = isRu ? BUCKET_META[quickTarget].shortLabelRu : BUCKET_META[quickTarget].shortLabel;
    setSaveOk(
      isRu
        ? `Добавлено в «${actionLabel}». Нажмите «Сохранить».`
        : `Added to ${actionLabel}. Click Save Rules.`,
    );
  };

  const handleRemoveRuleAt = (index: number) => {
    setCurrentText(removeLineAt(currentText, index));
    setSaveOk(
      isRu
        ? 'Правило удалено. Нажмите «Сохранить».'
        : 'Rule removed. Click Save Rules.',
    );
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

  const loadApps = useCallback(async () => {
    const reqId = ++appsReqIdRef.current;
    setLoadingApps(true);
    try {
      const apps = await listRunningApps();
      if (appsReqIdRef.current === reqId) {
        setRunningApps(apps);
      }
    } catch {
      // Keep existing list on transient errors
    } finally {
      if (appsReqIdRef.current === reqId) {
        setLoadingApps(false);
      }
    }
  }, []);

  useEffect(() => {
    if (subView !== 'apps' || isAndroidEnv()) return;
    void loadApps();
    return () => {
      appsReqIdRef.current += 1;
    };
  }, [subView, loadApps]);

  const runningAppsCount = useMemo(
    () => runningApps.filter((a) => Boolean(a.running)).length,
    [runningApps],
  );

  const filteredApps = useMemo(() => {
    const q = appSearch.trim().toLowerCase();
    return runningApps.filter((app) => {
      if (appFilter === 'running' && !app.running) return false;
      if (!q) return true;
      return (
        app.name.toLowerCase().includes(q) ||
        app.exe.toLowerCase().includes(q) ||
        app.path.toLowerCase().includes(q)
      );
    });
  }, [runningApps, appFilter, appSearch]);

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
    const line = `processName:${exe}`;
    const nextDirect =
      target === 'direct'
        ? mergeLines(stripAppRuleLines(draftDirect, exe), [line])
        : stripAppRuleLines(draftDirect, exe);
    const nextProxy =
      target === 'proxy'
        ? mergeLines(stripAppRuleLines(draftProxy, exe), [line])
        : stripAppRuleLines(draftProxy, exe);
    const nextBlock =
      target === 'block'
        ? mergeLines(stripAppRuleLines(draftBlock, exe), [line])
        : stripAppRuleLines(draftBlock, exe);
    setDraftDirect(nextDirect);
    setDraftProxy(nextProxy);
    setDraftBlock(nextBlock);
    setDirty(true);
    void persistSimple(
      nextDirect,
      nextProxy,
      nextBlock,
      draftDefaultOut,
      `${exe} → ${isRu ? BUCKET_META[target].shortLabelRu : BUCKET_META[target].shortLabel}`,
    );
  };

  const clearAppRule = (exe: string) => {
    const nextDirect = stripAppRuleLines(draftDirect, exe);
    const nextProxy = stripAppRuleLines(draftProxy, exe);
    const nextBlock = stripAppRuleLines(draftBlock, exe);
    setDraftDirect(nextDirect);
    setDraftProxy(nextProxy);
    setDraftBlock(nextBlock);
    setDirty(true);
    void persistSimple(
      nextDirect,
      nextProxy,
      nextBlock,
      draftDefaultOut,
      `${exe} → ${isRu ? 'авто' : 'auto'}`,
    );
  };

  const getAppBucket = (exe: string): SimpleBucket | null => {
    const exeLower = exe.trim().toLowerCase();
    const matches = (txt: string) =>
      splitRuleLines(txt).some((line) => {
        const match = /^(?:processname|process_name|process|exe)\s*:\s*(.+)$/i.exec(line);
        return Boolean(match && match[1].trim().toLowerCase() === exeLower);
      });
    if (matches(draftDirect)) return 'direct';
    if (matches(draftProxy)) return 'proxy';
    if (matches(draftBlock)) return 'block';
    return null;
  };

  const handleSelectRoutingMode = (mode: -1 | -2) => {
    if (draftDefaultOut === mode) return;
    setDraftDefaultOut(mode);
    setDirty(true);
    void persistSimple(
      draftDirect,
      draftProxy,
      draftBlock,
      mode,
      mode === -1
        ? isRu
          ? 'Режим: Обход (мимо VPN).'
          : 'Mode: Bypass (direct exceptions).'
        : isRu
          ? 'Режим: Только выбранные (через VPN).'
          : 'Mode: Selected only (VPN exceptions).',
    );
  };

  const handleResolveAppConflict = (mode: -1 | -2) => {
    const nextDirect = mode === -2 ? stripProcessRuleLines(draftDirect) : draftDirect;
    const nextProxy = mode === -1 ? stripProcessRuleLines(draftProxy) : draftProxy;
    setDraftDirect(nextDirect);
    setDraftProxy(nextProxy);
    setDraftDefaultOut(mode);
    setDirty(true);
    void persistSimple(
      nextDirect,
      nextProxy,
      draftBlock,
      mode,
      mode === -1
        ? isRu
          ? 'Оставлен только обход (Direct).'
          : 'Kept Bypass (Direct) only.'
        : isRu
          ? 'Оставлены только выбранные (VPN).'
          : 'Kept Selected (VPN) only.',
    );
  };

  const persistSimple = async (
    nextDirect: string,
    nextProxy: string,
    nextBlock: string,
    nextDefaultOut: number,
    okLabel: string,
  ): Promise<boolean> => {
    if (!activeRoute || saving) return false;
    setSaving(true);
    setSaveError(null);
    setSaveOk(null);
    try {
      await updateRouteSimple(
        activeRoute.id,
        {
          direct: normalizeRuleLines(nextDirect),
          proxy: normalizeRuleLines(nextProxy),
          block: normalizeRuleLines(nextBlock),
          warpBypass: normalizeRuleLines(activeRoute.simple?.warpBypass ?? ''),
        },
        nextDefaultOut,
      );
      setDirty(false);
      setSaveOk(okLabel);
      return true;
    } catch (err) {
      setSaveError(err instanceof Error ? err.message : 'Invalid routing rules.');
      return false;
    } finally {
      setSaving(false);
    }
  };

  const handleResetRoutes = async () => {
    if (!activeRoute || saving) return;
    setResetConfirm(false);
    const ok = await persistSimple('', '', '', -1, 'Настройки маршрутизации сброшены');
    if (!ok) return;
    setDraftDirect('');
    setDraftProxy('');
    setDraftBlock('');
    setDraftDefaultOut(-1);
    setQuickInput('');
    setDirty(false);
    notify('Настройки маршрутизации сброшены');
  };

  const renderResetControl = () =>
    resetConfirm ? (
      <span className="inline-flex items-center gap-2 shrink-0">
        <span className="text-[11px] text-[var(--text-secondary)]">
          Точно сбросить?
        </span>
        <button
          type="button"
          disabled={!activeRoute || saving}
          onClick={() => void handleResetRoutes()}
          className="h-[22px] px-2 rounded-[5px] border border-red-400/40 bg-red-500/15 text-[11px] font-medium text-red-200 hover:bg-red-500/25 disabled:opacity-50 transition-colors"
        >
          Да
        </button>
        <button
          type="button"
          disabled={saving}
          onClick={() => setResetConfirm(false)}
          className="h-[22px] px-2 rounded-[5px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] text-[11px] text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:border-[var(--border-rim)] transition-colors"
        >
          Отмена
        </button>
      </span>
    ) : (
      <button
        type="button"
        disabled={!activeRoute || saving}
        onClick={() => setResetConfirm(true)}
        className="text-[11.5px] text-[#9A6E6E] hover:text-[#F87171] disabled:text-[#5E5E68] disabled:cursor-not-allowed transition-colors shrink-0"
      >
        Сбросить маршруты
      </button>
    );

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

  const renderAppRoutingModeSelector = () => {
    const modes: Array<{ value: -1 | -2; title: string; desc: string }> = [
      {
        value: -1,
        title: isRu ? 'Обход (мимо VPN)' : 'Bypass (outside VPN)',
        desc: isRu
          ? 'Все приложения идут через VPN, кроме указанных в «Напрямую». Блок работает всегда.'
          : 'All apps go through VPN except those listed in Direct. Block always applies.',
      },
      {
        value: -2,
        title: isRu ? 'Только выбранные (через VPN)' : 'Selected only (via VPN)',
        desc: isRu
          ? 'Только приложения из «Через VPN» идут через VPN, остальные мимо. Блок работает всегда.'
          : 'Only apps listed in VPN go through VPN; the rest go direct. Block always applies.',
      },
    ];

    return (
      <div className="mb-3 grid grid-cols-1 sm:grid-cols-2 gap-2 shrink-0">
        {modes.map((m) => {
          const active = draftDefaultOut === m.value;
          return (
            <button
              key={m.value}
              type="button"
              aria-pressed={active}
              disabled={!activeRoute || saving}
              onClick={() => handleSelectRoutingMode(m.value)}
              className={`text-left rounded-[9px] border px-3 py-2 transition-colors disabled:opacity-50 ${
                active
                  ? 'border-[var(--border-rim-bright)] bg-[var(--surface-glass-active)]'
                  : 'border-[var(--border-hairline)] bg-[var(--surface-glass)] hover:border-[var(--border-rim)]'
              }`}
            >
              <div className="flex items-center gap-2">
                <span
                  aria-hidden="true"
                  className={`h-2 w-2 rounded-full border shrink-0 transition-colors ${
                    active
                      ? 'border-[#4EA885] bg-[#4EA885]'
                      : 'border-[var(--border-rim)] bg-transparent'
                  }`}
                />
                <span
                  className={`text-[12px] font-medium ${
                    active ? 'text-[var(--text-primary)]' : 'text-[var(--text-secondary)]'
                  }`}
                >
                  {m.title}
                </span>
              </div>
              <p className="mt-1 pl-4 text-[10.5px] leading-[1.35] text-[var(--text-muted)]">
                {m.desc}
              </p>
            </button>
          );
        })}
      </div>
    );
  };

  const renderAppConflictBanner = () => {
    if (!hasAppSplitConflict) return null;
    return (
      <div
        role="alert"
        className="mb-3 rounded-[9px] border border-amber-400/35 bg-amber-500/10 px-3 py-2.5 shrink-0"
      >
        <div className="flex items-start gap-2">
          <AlertTriangle
            className="h-3.5 w-3.5 text-amber-300 shrink-0 mt-0.5"
            strokeWidth={1.7}
          />
          <div className="flex-1 min-w-0">
            <p className="text-[11.5px] leading-[1.4] text-amber-100">
              {isRu
                ? 'Одновременно заданы приложения и в «Напрямую», и в «Через VPN» — правила могут конфликтовать и часть программ может работать нестабильно. Выберите один режим:'
                : 'Apps are listed in both Direct and VPN — rules may conflict and some programs may behave unpredictably. Choose one mode:'}
            </p>
            <div className="mt-2 flex flex-wrap items-center gap-2">
              <button
                type="button"
                disabled={!activeRoute || saving}
                onClick={() => handleResolveAppConflict(-1)}
                className="h-[24px] px-2.5 rounded-[6px] border border-amber-300/40 bg-amber-400/15 text-[11px] font-medium text-amber-50 hover:bg-amber-400/25 disabled:opacity-50 transition-colors"
              >
                {isRu ? 'Только обход (Direct)' : 'Bypass only (Direct)'}
              </button>
              <button
                type="button"
                disabled={!activeRoute || saving}
                onClick={() => handleResolveAppConflict(-2)}
                className="h-[24px] px-2.5 rounded-[6px] border border-amber-300/40 bg-amber-400/15 text-[11px] font-medium text-amber-50 hover:bg-amber-400/25 disabled:opacity-50 transition-colors"
              >
                {isRu ? 'Только выбранные (VPN)' : 'Selected only (VPN)'}
              </button>
            </div>
          </div>
        </div>
      </div>
    );
  };

  return (
    <div className="flex flex-col flex-1 min-h-full">
      {/* Sub-navigation underline strip */}
      <div className="flex items-center gap-6 pb-3 mb-3 border-b border-white/[0.04] shrink-0">
        {(
          [
            { id: 'editor', label: t.routing.simpleRules },
            {
              id: 'flow',
              label:
                connections.length > 0
                  ? `${locale === 'ru' ? 'Поток' : 'Flow'} (${connections.length})`
                  : locale === 'ru'
                    ? 'Поток'
                    : 'Flow',
            },
            { id: 'rules', label: t.routing.allRules },
            { id: 'apps', label: t.routing.apps },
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

      {subView === 'editor' && (
        <div className="flex flex-col flex-1 min-h-0">
          {renderAppRoutingModeSelector()}
          {renderAppConflictBanner()}

          {/* Quick-Add Visual Rule Builder */}
          <form
            onSubmit={handleQuickAdd}
            className="mb-3.5 flex flex-wrap items-center gap-2 rounded-[9px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] p-2 shrink-0"
          >
            <input
              type="text"
              value={quickInput}
              onChange={(e) => setQuickInput(e.target.value)}
              placeholder={
                isRu
                  ? 'Сайт, .ru, IP или приложение.exe'
                  : 'Site, .ru, IP or app.exe'
              }
              aria-label={isRu ? 'Новое правило' : 'New routing rule'}
              className="flex-1 min-w-[160px] h-[28px] px-2.5 rounded-[6px] border border-[var(--border-hairline)] bg-transparent text-[12px] text-[var(--text-primary)] placeholder:text-[var(--text-dim)] focus:border-[var(--border-rim-bright)] focus:outline-none focus-visible:shadow-none"
            />

            <div className="inline-flex rounded-[7px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] p-0.5 shrink-0">
              {(['direct', 'proxy', 'block'] as const).map((action) => {
                const active = quickTarget === action;
                return (
                  <button
                    key={action}
                    type="button"
                    onClick={() => setQuickTarget(action)}
                    className={`h-[24px] px-2.5 rounded-[5px] text-[11px] transition-colors ${
                      active
                        ? 'bg-[var(--surface-glass-active)] text-[var(--text-primary)] font-medium'
                        : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                    }`}
                  >
                    {isRu ? BUCKET_META[action].shortLabelRu : BUCKET_META[action].shortLabel}
                  </button>
                );
              })}
            </div>

            <button
              type="submit"
              disabled={!quickInput.trim() || !activeRoute}
              className="inline-flex items-center gap-1 h-[28px] px-3 rounded-[6px] border border-[var(--border-rim)] bg-[var(--surface-glass-active)] text-[11.5px] font-medium text-[var(--text-primary)] hover:border-[var(--border-rim-bright)] disabled:opacity-40 disabled:cursor-not-allowed transition-colors shrink-0"
            >
              <Plus className="h-3 w-3" strokeWidth={1.8} />
              <span>{isRu ? 'Добавить' : 'Add'}</span>
            </button>
          </form>

          {/* One-click Presets Row */}
          <div className="flex items-center gap-2 flex-wrap mb-3.5 shrink-0">
            <span className="text-[10px] font-medium uppercase tracking-[0.09em] text-[#5E5E68] mr-1">
              {isRu ? 'Пресеты' : 'Presets'}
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

          {/* Simple Bucket Switcher + List/Text Mode Toggle */}
          <div className="flex items-center gap-5 mb-2 shrink-0">
            {(['direct', 'proxy', 'block'] as const).map((id) => {
              const isActive = bucket === id;
              const lineCount = splitRuleLines(
                id === 'direct' ? draftDirect : id === 'proxy' ? draftProxy : draftBlock,
              ).length;
              const label = isRu ? BUCKET_META[id].labelRu : BUCKET_META[id].label;
              return (
                <button
                  key={id}
                  type="button"
                  onClick={() => setBucket(id)}
                  className={`pb-1 text-[11.5px] tabular-nums border-b transition-colors ${
                    isActive
                      ? 'text-[var(--text-primary)] border-[var(--border-rim-bright)] font-medium'
                      : 'text-[var(--text-muted)] border-transparent hover:text-[var(--text-primary)]'
                  }`}
                >
                  {label} ({lineCount})
                </button>
              );
            })}

            <button
              type="button"
              onClick={() => setTextMode((prev) => !prev)}
              className="ml-auto pb-1 text-[11px] text-[var(--text-dim)] hover:text-[var(--text-primary)] transition-colors shrink-0"
            >
              {textMode
                ? isRu
                  ? 'Списком'
                  : 'List View'
                : isRu
                  ? 'Режим текста'
                  : 'Text Mode'}
            </button>
          </div>

          {textMode ? (
            <>
              <p className="text-[11px] text-[var(--text-muted)] mb-2 leading-[1.35] shrink-0">
                {isRu ? BUCKET_META[bucket].hintRu : BUCKET_META[bucket].hint}
                {bucket === 'direct' && ruPresetActive
                  ? isRu
                    ? ' Совет: зарубежные .ru-сайты, заблокированные провайдером (например myip.ru), добавьте в «Через VPN».'
                    : ' Note: .ru sites hosted abroad and blocked by ISP (e.g. myip.ru) need domain:<host> in VPN.'
                  : ''}
              </p>
              <textarea
                value={currentText}
                onChange={(e) => setCurrentText(e.target.value)}
                placeholder={BUCKET_META[bucket].placeholder}
                aria-label={`${isRu ? BUCKET_META[bucket].labelRu : BUCKET_META[bucket].label} routing rules`}
                spellCheck={false}
                className="flex-1 min-h-[160px] w-full resize-none rounded-[8px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] px-3.5 py-2.5 font-mono text-[11.5px] leading-[1.6] text-[var(--text-primary)] placeholder:text-[var(--text-dim)] selectable focus:border-[var(--border-rim-bright)] focus:outline-none focus-visible:shadow-none aether-scroll"
              />
            </>
          ) : (
            <div className="flex-1 min-h-[160px] w-full overflow-y-auto rounded-[8px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] aether-scroll">
              {currentLines.length === 0 ? (
                <div className="flex h-full min-h-[140px] items-center justify-center px-4 text-center text-[12px] text-[var(--text-muted)]">
                  {isRu
                    ? 'В этом списке пока нет правил. Добавьте сайт, .ru, IP или приложение.exe выше.'
                    : 'No rules here yet. Add a site, .ru, IP, or app.exe above.'}
                </div>
              ) : (
                <div className="divide-y divide-[var(--border-hairline)]">
                  {currentLines.map((line, idx) => {
                    const info = describeRule(line, isRu);
                    return (
                      <div
                        key={`${line}-${idx}`}
                        title={line}
                        className="group flex items-center gap-2.5 px-3 py-2 hover:bg-[var(--surface-glass-hover)] transition-colors"
                      >
                        <span
                          className={`inline-flex items-center justify-center min-w-[74px] h-[20px] px-1.5 rounded-[5px] border text-[10px] font-medium tracking-[0.02em] shrink-0 ${BADGE_STYLE[info.kind]}`}
                        >
                          {info.badge}
                        </span>
                        <span className="flex-1 min-w-0 truncate text-[12.5px] text-[var(--text-primary)]">
                          {info.label}
                        </span>
                        <button
                          type="button"
                          onClick={() => handleRemoveRuleAt(idx)}
                          aria-label={isRu ? `Удалить ${info.label}` : `Remove ${info.label}`}
                          className="inline-flex h-[22px] w-[22px] items-center justify-center rounded-[5px] text-[var(--text-dim)] hover:bg-[#C06C6C]/15 hover:text-[#C06C6C] transition-colors shrink-0"
                        >
                          <X className="h-3.5 w-3.5" strokeWidth={1.6} />
                        </button>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          )}

          <div className="mt-3 flex flex-wrap items-center justify-between gap-3 shrink-0">
            <div className="flex flex-wrap items-center gap-4">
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
              {renderResetControl()}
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
        <div className="flex flex-col flex-1 min-h-0">
          {renderAppRoutingModeSelector()}
          {renderAppConflictBanner()}

          {/* Search, filter chips, and refresh */}
          <div className="mb-3 flex flex-wrap items-center gap-2 shrink-0">
            <div className="relative flex-1 min-w-[180px]">
              <Search
                className="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 h-3.5 w-3.5 text-[var(--text-muted)]"
                strokeWidth={1.5}
              />
              <input
                type="text"
                value={appSearch}
                onChange={(e) => setAppSearch(e.target.value)}
                placeholder={isRu ? 'Поиск приложения...' : 'Search app...'}
                aria-label={isRu ? 'Поиск приложения' : 'Search app'}
                className="w-full h-[30px] pl-8 pr-2.5 rounded-[7px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] text-[12px] text-[var(--text-primary)] placeholder:text-[var(--text-dim)] focus:border-[var(--border-rim-bright)] focus:outline-none focus-visible:shadow-none"
              />
            </div>

            <div className="inline-flex rounded-[7px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] p-0.5 shrink-0">
              <button
                type="button"
                onClick={() => setAppFilter('all')}
                className={`h-[24px] px-2.5 rounded-[5px] text-[11px] tabular-nums transition-colors ${
                  appFilter === 'all'
                    ? 'bg-[var(--surface-glass-active)] text-[var(--text-primary)] font-medium'
                    : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                }`}
              >
                {isRu ? `Все (${runningApps.length})` : `All (${runningApps.length})`}
              </button>
              <button
                type="button"
                onClick={() => setAppFilter('running')}
                className={`h-[24px] px-2.5 rounded-[5px] text-[11px] tabular-nums transition-colors ${
                  appFilter === 'running'
                    ? 'bg-[var(--surface-glass-active)] text-[var(--text-primary)] font-medium'
                    : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                }`}
              >
                {isRu ? `Запущено (${runningAppsCount})` : `Running (${runningAppsCount})`}
              </button>
            </div>

            <button
              type="button"
              disabled={loadingApps}
              onClick={() => void loadApps()}
              aria-label={isRu ? 'Обновить список приложений' : 'Refresh apps list'}
              title={isRu ? 'Обновить список приложений' : 'Refresh apps list'}
              className="inline-flex h-[30px] w-[30px] items-center justify-center rounded-[7px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] text-[var(--text-secondary)] hover:border-[var(--border-rim)] hover:text-[var(--text-primary)] disabled:opacity-50 transition-colors shrink-0"
            >
              <RotateCw
                className={`h-3.5 w-3.5 ${loadingApps ? 'animate-spin' : ''}`}
                strokeWidth={1.6}
              />
            </button>
          </div>

          {loadingApps && runningApps.length === 0 ? (
            <div className="py-12 text-center text-[12px] text-[var(--text-muted)]">
              {isRu ? 'Сканирование приложений...' : 'Scanning installed apps...'}
            </div>
          ) : filteredApps.length === 0 ? (
            <div className="py-12 text-center text-[12px] text-[var(--text-muted)]">
              {runningApps.length === 0
                ? isRu
                  ? 'Приложения не найдены.'
                  : 'No apps detected.'
                : isRu
                  ? 'Ничего не найдено по фильтру.'
                  : 'No apps match the current filter.'}
            </div>
          ) : (
            <div className="flex flex-col overflow-y-auto aether-scroll">
              {filteredApps.map((app) => {
                const current = getAppBucket(app.exe);
                const isBypassMode = draftDefaultOut !== -2;
                const autoLabel = isBypassMode
                  ? isRu
                    ? 'VPN (авто)'
                    : 'VPN (auto)'
                  : isRu
                    ? 'Мимо (авто)'
                    : 'Direct (auto)';
                const middleTarget: SimpleBucket = isBypassMode ? 'direct' : 'proxy';
                const middleLabel = isBypassMode
                  ? isRu
                    ? 'Мимо VPN'
                    : 'Bypass'
                  : isRu
                    ? 'Через VPN'
                    : 'Via VPN';
                const hasOppositeOverride =
                  (isBypassMode && current === 'proxy') ||
                  (!isBypassMode && current === 'direct');

                return (
                  <div
                    key={`${app.exe.toLowerCase()}-${app.path}`}
                    className="min-h-[48px] py-1.5 flex items-center justify-between gap-3 border-b border-[var(--border-hairline)]"
                  >
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-1.5 min-w-0">
                        {app.running && (
                          <span
                            className="h-1.5 w-1.5 rounded-full bg-emerald-400 shrink-0"
                            title={isRu ? 'Запущено' : 'Running'}
                          />
                        )}
                        <span className="text-[12.5px] text-[var(--text-primary)] truncate">
                          {app.name}
                        </span>
                        {app.running && (
                          <span className="text-[10px] text-emerald-400/80 shrink-0">
                            {isRu ? 'запущено' : 'running'}
                          </span>
                        )}
                        {hasOppositeOverride && (
                          <span
                            className="inline-flex items-center h-[16px] px-1.5 rounded-[4px] border border-amber-400/35 bg-amber-500/10 text-[9.5px] text-amber-200 shrink-0"
                            title={
                              isRu
                                ? 'Правило из противоположного режима — может конфликтовать'
                                : 'Rule from opposite mode — may conflict'
                            }
                          >
                            {current === 'proxy'
                              ? isRu
                                ? 'Через VPN'
                                : 'VPN'
                              : isRu
                                ? 'Напрямую'
                                : 'Direct'}
                          </span>
                        )}
                      </div>
                      <div
                        className="text-[10.5px] font-mono text-[var(--text-muted)] truncate"
                        title={app.path}
                      >
                        {app.exe}
                      </div>
                    </div>

                    <div className="inline-flex rounded-[7px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] p-0.5 shrink-0">
                      <button
                        type="button"
                        onClick={() => clearAppRule(app.exe)}
                        className={`h-[24px] px-2 rounded-[5px] text-[10.5px] transition-colors whitespace-nowrap ${
                          current === null
                            ? 'bg-[var(--surface-glass-active)] text-[var(--text-primary)] font-medium'
                            : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                        }`}
                      >
                        {autoLabel}
                      </button>
                      <button
                        type="button"
                        onClick={() => setAppRule(app.exe, middleTarget)}
                        className={`h-[24px] px-2 rounded-[5px] text-[10.5px] transition-colors whitespace-nowrap ${
                          current === middleTarget
                            ? 'bg-[var(--surface-glass-active)] text-[var(--text-primary)] font-medium'
                            : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                        }`}
                      >
                        {middleLabel}
                      </button>
                      <button
                        type="button"
                        onClick={() => setAppRule(app.exe, 'block')}
                        className={`h-[24px] px-2 rounded-[5px] text-[10.5px] transition-colors whitespace-nowrap ${
                          current === 'block'
                            ? 'bg-[#C06C6C]/20 text-[#FCA5A5] font-medium'
                            : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                        }`}
                      >
                        {isRu ? 'Блок' : 'Block'}
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          )}

          <div className="mt-2.5 flex flex-wrap items-center justify-between gap-3 shrink-0">
            {renderResetControl()}
            {saveError ? (
              <span className="text-[11px] text-[#C06C6C] truncate" title={saveError}>
                {saveError}
              </span>
            ) : saveOk ? (
              <span className="text-[11px] text-[#6E6E78]">{saveOk}</span>
            ) : null}
          </div>
        </div>
        )
      )}
    </div>
  );
}
