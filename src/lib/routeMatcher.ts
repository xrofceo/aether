import type { RouteAction, RouteProfile, RouteRule } from '../api/throneAdapter';

export interface RouteMatchResult {
  input: string;
  normalizedHost: string;
  action: RouteAction;
  matchedRule: string;
  reason: string;
}

interface CandidateMatch {
  action: RouteAction;
  matchedRule: string;
  reason: string;
  specificity: number;
  bucketPriority: number;
}

const IPV4_RE = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/;
const IPV4_CIDR_RE = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})\/(\d{1,2})$/;

const RU_COMMON_DOMAINS = [
  'gosuslugi.ru',
  'vk.com',
  'yandex.com',
  'ok.ru',
  'dzen.ru',
  'rutube.ru',
  'ozon.ru',
  'wildberries.ru',
  'sberbank.ru',
  'tbank.ru',
  'mail.ru',
  'avito.ru',
  'kinopoisk.ru',
];

const RU_BLOCKED_HINTS = [
  'youtube.com',
  'youtu.be',
  'googlevideo.com',
  'ytimg.com',
  'instagram.com',
  'cdninstagram.com',
  'facebook.com',
  'fb.com',
  'twitter.com',
  'x.com',
  'twimg.com',
  'discord.com',
  'discordapp.com',
  'discord.gg',
  'chatgpt.com',
  'openai.com',
  'oaistatic.com',
  'claude.ai',
  'anthropic.com',
  'netflix.com',
  'spotify.com',
  'patreon.com',
  'rutracker.org',
  'meduza.io',
  'bbc.com',
  'dw.com',
  'notion.so',
  'figma.com',
  'linkedin.com',
  'medium.com',
  'soundcloud.com',
  'pornhub.com',
];

const ADS_DOMAIN_HINTS = [
  'doubleclick.net',
  'googlesyndication.com',
  'googleadservices.com',
  'google-analytics.com',
  'adservice.google.com',
  'mc.yandex.ru',
  'an.yandex.ru',
  'adfox.ru',
  'pagead2.googlesyndication.com',
  'ads-twitter.com',
  'graph.instagram.com',
];

const ADS_PREFIX_HINTS = ['ads.', 'ad.', 'adservice.', 'tracker.', 'analytics.', 'telemetry.'];

const PRIVATE_CIDRS = [
  '127.0.0.0/8',
  '10.0.0.0/8',
  '172.16.0.0/12',
  '192.168.0.0/16',
  '169.254.0.0/16',
];

function ipv4ToInt(ip: string): number | null {
  const m = IPV4_RE.exec(ip);
  if (!m) return null;
  let value = 0;
  for (let i = 1; i <= 4; i += 1) {
    const octet = Number(m[i]);
    if (!Number.isInteger(octet) || octet < 0 || octet > 255) return null;
    value = ((value << 8) | octet) >>> 0;
  }
  return value;
}

function isValidIpv4(ip: string): boolean {
  return ipv4ToInt(ip) !== null;
}

function isIpv6Like(value: string): boolean {
  return value.includes(':') && /^[0-9a-fA-F:]+(%[\w.-]+)?$/.test(value);
}

function matchIpv4Cidr(ip: string, cidr: string): boolean {
  const ipInt = ipv4ToInt(ip);
  if (ipInt === null) return false;
  const cidrMatch = IPV4_CIDR_RE.exec(cidr);
  if (!cidrMatch) {
    const targetInt = ipv4ToInt(cidr);
    return targetInt !== null && ipInt === targetInt;
  }
  const baseIp = `${cidrMatch[1]}.${cidrMatch[2]}.${cidrMatch[3]}.${cidrMatch[4]}`;
  const prefix = Number(cidrMatch[5]);
  const baseInt = ipv4ToInt(baseIp);
  if (baseInt === null || prefix < 0 || prefix > 32) return false;
  if (prefix === 0) return true;
  const mask = (0xffffffff << (32 - prefix)) >>> 0;
  return (ipInt & mask) === (baseInt & mask);
}

function matchIpv6Cidr(ip: string, cidr: string): boolean {
  const normalizedIp = ip.toLowerCase();
  const [rawBase, rawPrefix] = cidr.toLowerCase().split('/');
  if (!rawBase) return false;
  if (!rawPrefix) return normalizedIp === rawBase;
  if (rawBase === '::1' && rawPrefix === '128') return normalizedIp === '::1';
  if (rawBase === 'fe80::') return normalizedIp.startsWith('fe8') || normalizedIp.startsWith('fe9') || normalizedIp.startsWith('fea') || normalizedIp.startsWith('feb');
  if (rawBase === 'fc00::') return normalizedIp.startsWith('fc') || normalizedIp.startsWith('fd');
  return normalizedIp.startsWith(rawBase.replace(/::$/, ''));
}

function matchSuffix(host: string, rawSuffix: string): boolean {
  const suffix = rawSuffix.trim().toLowerCase().replace(/^\.+/, '').replace(/\.+$/, '');
  if (!suffix) return false;
  return host === suffix || host.endsWith(`.${suffix}`);
}

function isRuTld(host: string): boolean {
  return (
    matchSuffix(host, 'ru') ||
    matchSuffix(host, 'рф') ||
    matchSuffix(host, 'xn--p1ai') ||
    matchSuffix(host, 'su')
  );
}

function normalizeQuery(rawInput: string): string {
  const trimmed = rawInput.trim();
  if (!trimmed) return '';

  // Try full URL parsing when a scheme is present
  if (/^[a-zA-Z][a-zA-Z0-9+.-]*:\/\//.test(trimmed)) {
    try {
      const parsed = new URL(trimmed);
      return parsed.hostname.toLowerCase().replace(/^\[|\]$/g, '').replace(/\.+$/, '');
    } catch {
      // Fall through to manual stripping
    }
  }

  // Strip scheme-less path/query/hash and credentials
  const withoutPath = trimmed.split(/[/?#]/, 1)[0] ?? trimmed;
  const withoutCreds = withoutPath.includes('@')
    ? withoutPath.slice(withoutPath.lastIndexOf('@') + 1)
    : withoutPath;

  // Bracketed IPv6: [::1]:8080
  if (withoutCreds.startsWith('[')) {
    const closeIdx = withoutCreds.indexOf(']');
    if (closeIdx > 1) {
      return withoutCreds.slice(1, closeIdx).toLowerCase();
    }
  }

  // Bare IPv6 (multiple colons)
  if ((withoutCreds.match(/:/g) ?? []).length >= 2) {
    return withoutCreds.toLowerCase();
  }

  // host:port
  const colonIdx = withoutCreds.lastIndexOf(':');
  const hostOnly = colonIdx > 0 ? withoutCreds.slice(0, colonIdx) : withoutCreds;
  return hostOnly.toLowerCase().replace(/\.+$/, '');
}

function evaluateRuleSet(host: string, setName: string): { matched: boolean; detail: string } {
  const lower = setName.toLowerCase();

  if (
    lower === 'geosite-ru' ||
    lower === 'geosite-category-ru' ||
    lower === 'geoip-ru' ||
    lower === 'geosite-ru-available-only-inside'
  ) {
    if (isRuTld(host)) {
      return {
        matched: true,
        detail: `${host} matches Russian TLD (.ru / .рф / .su) covered by ${setName}`,
      };
    }
    if (RU_COMMON_DOMAINS.some((d) => matchSuffix(host, d))) {
      return {
        matched: true,
        detail: `${host} is a common Russian service domain covered by ${setName}`,
      };
    }
    if (lower === 'geoip-ru' && isValidIpv4(host)) {
      return { matched: false, detail: '' };
    }
    return { matched: false, detail: '' };
  }

  if (lower === 'geosite-ru-blocked' || lower === 'ru-blocked') {
    if (RU_BLOCKED_HINTS.some((d) => matchSuffix(host, d))) {
      return {
        matched: true,
        detail: `${host} is a commonly restricted domain listed in ${setName}`,
      };
    }
    return { matched: false, detail: '' };
  }

  if (lower === 'geosite-category-ads-all' || lower === 'geosite-ads' || lower === 'ads') {
    if (
      ADS_DOMAIN_HINTS.some((d) => matchSuffix(host, d)) ||
      ADS_PREFIX_HINTS.some((p) => host.startsWith(p))
    ) {
      return {
        matched: true,
        detail: `${host} matches known advertising or telemetry patterns in ${setName}`,
      };
    }
    return { matched: false, detail: '' };
  }

  if (lower === 'geoip-private' || lower === 'geosite-private' || lower === 'private') {
    if (
      host === 'localhost' ||
      matchSuffix(host, 'local') ||
      matchSuffix(host, 'lan') ||
      (isValidIpv4(host) && PRIVATE_CIDRS.some((cidr) => matchIpv4Cidr(host, cidr))) ||
      (isIpv6Like(host) && (host === '::1' || matchIpv6Cidr(host, 'fe80::/10') || matchIpv6Cidr(host, 'fc00::/7')))
    ) {
      return {
        matched: true,
        detail: `${host} is a private or local network address matched by ${setName}`,
      };
    }
  }

  return { matched: false, detail: '' };
}

function appendRuDirectNote(host: string, action: RouteAction, matchedRule: string, reason: string): string {
  if (action !== 'direct') return reason;
  if (!isRuTld(host)) return reason;

  const isGenericRuRule =
    matchedRule.toLowerCase().includes('suffix:ru') ||
    matchedRule.toLowerCase().includes('suffix:.ru') ||
    matchedRule.toLowerCase().includes('suffix:рф') ||
    matchedRule.toLowerCase().includes('geosite-ru') ||
    matchedRule.toLowerCase().includes('geoip-ru');

  if (!isGenericRuRule && host !== 'myip.ru') return reason;

  return `${reason} Note: foreign-hosted .ru sites (like myip.ru) may time out directly — add domain:${host} to Proxy if needed.`;
}

function matchSimpleLine(
  host: string,
  rawLine: string,
  action: RouteAction,
  bucketPriority: number,
): CandidateMatch | null {
  const line = rawLine.trim();
  if (!line || line.startsWith('#') || line.startsWith('//')) return null;

  const lowerLine = line.toLowerCase();
  const isIp = isValidIpv4(host) || isIpv6Like(host);

  if (lowerLine.startsWith('domain:')) {
    const target = line.slice('domain:'.length).trim().toLowerCase().replace(/\.+$/, '');
    if (target && host === target) {
      return {
        action,
        matchedRule: line,
        reason: `Exact domain rule "${line}" routes ${host} to ${action.toUpperCase()}.`,
        specificity: 4,
        bucketPriority,
      };
    }
    return null;
  }

  if (lowerLine.startsWith('suffix:')) {
    const target = line.slice('suffix:'.length).trim();
    if (target && matchSuffix(host, target)) {
      return {
        action,
        matchedRule: line,
        reason: `Suffix rule "${line}" matches ${host} and routes it to ${action.toUpperCase()}.`,
        specificity: 2,
        bucketPriority,
      };
    }
    return null;
  }

  if (lowerLine.startsWith('keyword:')) {
    const target = line.slice('keyword:'.length).trim().toLowerCase();
    if (target && host.includes(target)) {
      return {
        action,
        matchedRule: line,
        reason: `Keyword rule "${line}" matched "${target}" in ${host} → ${action.toUpperCase()}.`,
        specificity: 1,
        bucketPriority,
      };
    }
    return null;
  }

  if (lowerLine.startsWith('regex:')) {
    const pattern = line.slice('regex:'.length).trim();
    if (!pattern) return null;
    try {
      const re = new RegExp(pattern, 'i');
      if (re.test(host)) {
        return {
          action,
          matchedRule: line,
          reason: `Regex rule "${line}" matched ${host} → ${action.toUpperCase()}.`,
          specificity: 3,
          bucketPriority,
        };
      }
    } catch {
      return null;
    }
    return null;
  }

  if (lowerLine.startsWith('ip:') || lowerLine.startsWith('cidr:')) {
    const target = line.slice(line.indexOf(':') + 1).trim();
    if (!target || !isIp) return null;
    if (isValidIpv4(host) && matchIpv4Cidr(host, target)) {
      return {
        action,
        matchedRule: line,
        reason: `IP/CIDR rule "${line}" contains ${host} → ${action.toUpperCase()}.`,
        specificity: 4,
        bucketPriority,
      };
    }
    if (isIpv6Like(host) && matchIpv6Cidr(host, target)) {
      return {
        action,
        matchedRule: line,
        reason: `IPv6 rule "${line}" matches ${host} → ${action.toUpperCase()}.`,
        specificity: 4,
        bucketPriority,
      };
    }
    return null;
  }

  if (lowerLine.startsWith('ruleset:')) {
    const setName = line.slice('ruleset:'.length).trim();
    if (!setName) return null;
    const hit = evaluateRuleSet(host, setName);
    if (hit.matched) {
      return {
        action,
        matchedRule: line,
        reason: `${hit.detail} → ${action.toUpperCase()}.`,
        specificity: 1,
        bucketPriority,
      };
    }
    return null;
  }

  // Bare entry (no prefix): CIDR, exact IP, or domain suffix
  if (IPV4_CIDR_RE.test(lowerLine) && isValidIpv4(host) && matchIpv4Cidr(host, lowerLine)) {
    return {
      action,
      matchedRule: line,
      reason: `CIDR entry "${line}" contains ${host} → ${action.toUpperCase()}.`,
      specificity: 4,
      bucketPriority,
    };
  }
  if (isValidIpv4(lowerLine) && host === lowerLine) {
    return {
      action,
      matchedRule: line,
      reason: `IP entry "${line}" matches ${host} → ${action.toUpperCase()}.`,
      specificity: 4,
      bucketPriority,
    };
  }
  if (matchSuffix(host, lowerLine)) {
    return {
      action,
      matchedRule: line,
      reason: `Domain entry "${line}" matches ${host} → ${action.toUpperCase()}.`,
      specificity: host === lowerLine.replace(/^\.+/, '') ? 4 : 2,
      bucketPriority,
    };
  }

  return null;
}

function matchStructuredRule(host: string, rule: RouteRule): CandidateMatch | null {
  if (!rule.enabled) return null;
  const pattern = rule.pattern.trim();
  if (!pattern) return null;
  const lowerPattern = pattern.toLowerCase();
  const isIp = isValidIpv4(host) || isIpv6Like(host);

  switch (rule.matchType) {
    case 'domain':
      if (matchSuffix(host, lowerPattern)) {
        return {
          action: rule.action,
          matchedRule: rule.name || `domain:${pattern}`,
          reason: `Route rule "${rule.name || pattern}" matched domain ${host} → ${rule.action.toUpperCase()}.`,
          specificity: host === lowerPattern.replace(/^\.+/, '') ? 4 : 2,
          bucketPriority: 0,
        };
      }
      return null;
    case 'ip':
      if (!isIp) return null;
      if (
        (isValidIpv4(host) && matchIpv4Cidr(host, lowerPattern)) ||
        (isIpv6Like(host) && matchIpv6Cidr(host, lowerPattern))
      ) {
        return {
          action: rule.action,
          matchedRule: rule.name || `ip:${pattern}`,
          reason: `Route rule "${rule.name || pattern}" matched IP ${host} → ${rule.action.toUpperCase()}.`,
          specificity: 4,
          bucketPriority: 0,
        };
      }
      return null;
    case 'geosite':
    case 'geoip': {
      const normalizedSet = lowerPattern.startsWith('geosite-') || lowerPattern.startsWith('geoip-')
        ? lowerPattern
        : `${rule.matchType}-${lowerPattern}`;
      const hit = evaluateRuleSet(host, normalizedSet);
      if (hit.matched) {
        return {
          action: rule.action,
          matchedRule: rule.name || `${rule.matchType}:${pattern}`,
          reason: `${hit.detail} → ${rule.action.toUpperCase()}.`,
          specificity: 1,
          bucketPriority: 0,
        };
      }
      return null;
    }
    case 'process':
      if (host === lowerPattern) {
        return {
          action: rule.action,
          matchedRule: rule.name || `process:${pattern}`,
          reason: `Process rule "${rule.name || pattern}" matched ${host} → ${rule.action.toUpperCase()}.`,
          specificity: 4,
          bucketPriority: 0,
        };
      }
      return null;
    default:
      return null;
  }
}

export function matchRouteQuery(
  query: string,
  route: RouteProfile | null,
): RouteMatchResult {
  const input = query.trim();
  const normalizedHost = normalizeQuery(input);
  const fallbackAction: RouteAction = route?.defaultOutbound === -2 ? 'direct' : 'proxy';

  if (!normalizedHost) {
    return {
      input,
      normalizedHost: '',
      action: fallbackAction,
      matchedRule: 'Default',
      reason: 'Enter a domain, URL, or IP address to inspect how Aether routes it.',
    };
  }

  if (!route) {
    return {
      input,
      normalizedHost,
      action: 'proxy',
      matchedRule: 'Default',
      reason: 'No active routing profile found; traffic defaults to PROXY.',
    };
  }

  const candidates: CandidateMatch[] = [];

  if (route.simple) {
    const buckets: Array<{ text: string; action: RouteAction; priority: number }> = [
      { text: route.simple.block, action: 'block', priority: 3 },
      { text: route.simple.proxy, action: 'proxy', priority: 2 },
      { text: route.simple.direct, action: 'direct', priority: 1 },
    ];

    for (const bucket of buckets) {
      if (!bucket.text) continue;
      for (const line of bucket.text.split(/\r?\n/)) {
        const match = matchSimpleLine(normalizedHost, line, bucket.action, bucket.priority);
        if (match) candidates.push(match);
      }
    }
  }

  if (candidates.length > 0) {
    // Prefer block first, then highest rule specificity, then proxy over direct on ties
    candidates.sort((a, b) => {
      const aBlock = a.action === 'block' ? 1 : 0;
      const bBlock = b.action === 'block' ? 1 : 0;
      if (aBlock !== bBlock) return bBlock - aBlock;
      if (a.specificity !== b.specificity) return b.specificity - a.specificity;
      return b.bucketPriority - a.bucketPriority;
    });

    const winner = candidates[0];
    return {
      input,
      normalizedHost,
      action: winner.action,
      matchedRule: winner.matchedRule,
      reason: appendRuDirectNote(normalizedHost, winner.action, winner.matchedRule, winner.reason),
    };
  }

  for (const rule of route.rules) {
    const hit = matchStructuredRule(normalizedHost, rule);
    if (hit) {
      return {
        input,
        normalizedHost,
        action: hit.action,
        matchedRule: hit.matchedRule,
        reason: appendRuDirectNote(normalizedHost, hit.action, hit.matchedRule, hit.reason),
      };
    }
  }

  const defaultLabel = fallbackAction === 'direct' ? 'Default (Direct)' : 'Default (Proxy)';
  return {
    input,
    normalizedHost,
    action: fallbackAction,
    matchedRule: defaultLabel,
    reason:
      fallbackAction === 'direct'
        ? `No explicit rule matched ${normalizedHost}; profile default routes it DIRECT.`
        : `No explicit rule matched ${normalizedHost}; profile default routes it through PROXY.`,
  };
}
