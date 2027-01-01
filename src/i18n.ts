import {
  createContext,
  createElement,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from 'react';

export type Locale = 'en' | 'ru';

export const LOCALE_STORAGE_KEY = 'aether.locale.v1';

export interface TranslationDict {
  status: {
    connected: string;
    connecting: string;
    disconnecting: string;
    disconnected: string;
    standby: string;
    paused: string;
    live: string;
    pauseRemaining: string;
  };
  tabs: {
    nodes: string;
    routing: string;
    subscriptions: string;
    logs: string;
    appearance: string;
    settings: string;
  };
  nodes: {
    autoBest: string;
    testLatency: string;
    testing: string;
    selectingOptimal: string;
    importUri: string;
    favorites: string;
    allNodes: string;
    noServersYet: string;
    noMatches: string;
    searchPlaceholder: string;
    connect: string;
    disconnect: string;
    copyLink: string;
    showQr: string;
    scanQr: string;
    deleteNode: string;
    latency: string;
    selected: string;
    importHint: string;
  };
  routing: {
    simpleRules: string;
    allRules: string;
    connections: string;
    presets: string;
    checkRoute: string;
    apps: string;
    saveRules: string;
    saving: string;
    saved: string;
    unsavedChanges: string;
    defaultLabel: string;
    defaultOutbound: string;
    direct: string;
    proxy: string;
    block: string;
    routeQueryPlaceholder: string;
    checkAction: string;
    matchedRule: string;
    actionLabel: string;
    reasonLabel: string;
    normalizedHost: string;
    updateRuleSets: string;
    updateGeoAssets: string;
    newProfile: string;
    noActiveConnections: string;
    closeConnection: string;
    ruBypassPreset: string;
    ruBlockedPreset: string;
    lanDirectPreset: string;
    adsBlockPreset: string;
    directPlaceholder: string;
    proxyPlaceholder: string;
    blockPlaceholder: string;
  };
  subscriptions: {
    sync: string;
    syncAll: string;
    syncing: string;
    addSubscription: string;
    traffic: string;
    expires: string;
    unlimited: string;
    never: string;
    nodesCount: string;
    lastUpdated: string;
    copyUrl: string;
    showQr: string;
    scanQr: string;
    deleteSubscription: string;
    empty: string;
    namePlaceholder: string;
    urlPlaceholder: string;
    add: string;
    cancel: string;
  };
  settings: {
    tunMode: string;
    systemProxy: string;
    killSwitch: string;
    allowLan: string;
    autoFailover: string;
    autoConnect: string;
    resumeReconnect: string;
    autostart: string;
    startInTray: string;
    pauseVpn: string;
    pause15m: string;
    pause1h: string;
    pause2h: string;
    resumeNow: string;
    wifiRules: string;
    diagnostics: string;
    runDiagnostics: string;
    speedtest: string;
    runSpeedtest: string;
    language: string;
    languageEnglish: string;
    languageRussian: string;
    globalHotkeys: string;
    updates: string;
    checkUpdates: string;
    installUpdate: string;
    coreMaintenance: string;
    restartCore: string;
    backups: string;
    exportBackup: string;
    restoreBackup: string;
    download: string;
    upload: string;
    ping: string;
    jitter: string;
    dns: string;
    mtu: string;
    mixedPort: string;
    strictRoute: string;
    logLevel: string;
    warp: string;
    registerWarp: string;
    relaunchAdmin: string;
    elevationRequired: string;
  };
  miniPill: {
    connect: string;
    disconnect: string;
    connecting: string;
    expandCompact: string;
    expandPro: string;
    noServer: string;
    paused: string;
  };
  trafficChart: {
    title: string;
    download: string;
    upload: string;
    current: string;
    peak: string;
    noSamples: string;
    close: string;
  };
  qrModal: {
    title: string;
    tabShow: string;
    tabScan: string;
    subtitleShow: string;
    subtitleScan: string;
    copyLink: string;
    copied: string;
    close: string;
    noLink: string;
    previewAlt: string;
    dropHint: string;
    uploadButton: string;
    pasteHint: string;
    decoding: string;
    decoded: string;
    scanScreenButton: string;
    scanningScreen: string;
    errorNoQr: string;
    errorNoQrScreen: string;
    errorScreenUnsupported: string;
    errorLoad: string;
    errorImport: string;
  };
}

const en: TranslationDict = {
  status: {
    connected: 'Connected',
    connecting: 'Connecting',
    disconnecting: 'Disconnecting',
    disconnected: 'Disconnected',
    standby: 'Standby',
    paused: 'Paused',
    live: 'Live',
    pauseRemaining: 'Resumes in',
  },
  tabs: {
    nodes: 'Nodes',
    routing: 'Routing',
    subscriptions: 'Subscriptions',
    logs: 'Logs',
    appearance: 'Appearance',
    settings: 'Settings',
  },
  nodes: {
    autoBest: 'Auto Best',
    testLatency: 'Test Latency',
    testing: 'Testing...',
    selectingOptimal: 'Selecting...',
    importUri: 'Import URI',
    favorites: 'Favorites',
    allNodes: 'All Nodes',
    noServersYet: 'No servers yet',
    noMatches: 'No matching nodes',
    searchPlaceholder: 'Search servers',
    connect: 'Connect',
    disconnect: 'Disconnect',
    copyLink: 'Copy Link',
    showQr: 'Show QR',
    scanQr: 'Scan QR',
    deleteNode: 'Delete',
    latency: 'Latency',
    selected: 'Selected',
    importHint: 'Paste a vless://, vmess://, trojan://, hy2://, ss://, or tuic:// link',
  },
  routing: {
    simpleRules: 'Simple Rules',
    allRules: 'All Rules',
    connections: 'Connections',
    presets: 'Presets',
    checkRoute: 'Check Route',
    apps: 'Apps',
    saveRules: 'Save Rules',
    saving: 'Saving...',
    saved: 'Saved',
    unsavedChanges: 'Unsaved changes',
    defaultLabel: 'Default',
    defaultOutbound: 'Default Outbound',
    direct: 'Direct',
    proxy: 'Proxy',
    block: 'Block',
    routeQueryPlaceholder: 'Enter domain, URL, or IP (e.g. myip.ru)',
    checkAction: 'Check',
    matchedRule: 'Matched Rule',
    actionLabel: 'Action',
    reasonLabel: 'Reason',
    normalizedHost: 'Target',
    updateRuleSets: 'Update Rule-Sets',
    updateGeoAssets: 'Update Geo Assets',
    newProfile: 'New Profile',
    noActiveConnections: 'No active connections',
    closeConnection: 'Close connection',
    ruBypassPreset: 'Bypass .ru / .рф',
    ruBlockedPreset: 'Proxy RU-blocked',
    lanDirectPreset: 'Direct LAN',
    adsBlockPreset: 'Block Ads',
    directPlaceholder: 'suffix:ru\nsuffix:рф\nruleset:geoip-ru',
    proxyPlaceholder: 'suffix:youtube.com\nruleset:geosite-ru-blocked',
    blockPlaceholder: 'ruleset:geosite-category-ads-all',
  },
  subscriptions: {
    sync: 'Sync',
    syncAll: 'Sync All',
    syncing: 'Syncing...',
    addSubscription: 'Add Subscription',
    traffic: 'Traffic',
    expires: 'Expires',
    unlimited: 'Unlimited',
    never: 'Never',
    nodesCount: 'nodes',
    lastUpdated: 'Updated',
    copyUrl: 'Copy URL',
    showQr: 'Show QR',
    scanQr: 'Scan QR from screen',
    deleteSubscription: 'Delete',
    empty: 'No subscriptions yet',
    namePlaceholder: 'Subscription name',
    urlPlaceholder: 'https://example.com/sub',
    add: 'Add',
    cancel: 'Cancel',
  },
  settings: {
    tunMode: 'TUN Mode',
    systemProxy: 'System Proxy',
    killSwitch: 'Kill Switch',
    allowLan: 'Allow LAN',
    autoFailover: 'Auto-Failover',
    autoConnect: 'Auto-Connect',
    resumeReconnect: 'Resume Reconnect',
    autostart: 'Autostart',
    startInTray: 'Start in Tray',
    pauseVpn: 'Pause VPN',
    pause15m: '15 min',
    pause1h: '1 hour',
    pause2h: '2 hours',
    resumeNow: 'Resume',
    wifiRules: 'Wi-Fi Rules',
    diagnostics: 'Diagnostics',
    runDiagnostics: 'Run Diagnostics',
    speedtest: 'Speedtest',
    runSpeedtest: 'Run Speedtest',
    language: 'Language',
    languageEnglish: 'English',
    languageRussian: 'Русский',
    globalHotkeys: 'Global Hotkeys',
    updates: 'Updates',
    checkUpdates: 'Check for Updates',
    installUpdate: 'Install Update',
    coreMaintenance: 'Core Maintenance',
    restartCore: 'Restart Core',
    backups: 'Backups',
    exportBackup: 'Export Backup',
    restoreBackup: 'Restore Backup',
    download: 'Download',
    upload: 'Upload',
    ping: 'Ping',
    jitter: 'Jitter',
    dns: 'DNS',
    mtu: 'MTU',
    mixedPort: 'Mixed Port',
    strictRoute: 'Strict Route',
    logLevel: 'Log Level',
    warp: 'Cloudflare WARP',
    registerWarp: 'Register WARP',
    relaunchAdmin: 'Relaunch as Admin',
    elevationRequired: 'Administrator privileges required',
  },
  miniPill: {
    connect: 'Connect',
    disconnect: 'Disconnect',
    connecting: 'Connecting',
    expandCompact: 'Open compact window',
    expandPro: 'Open Pro workspace',
    noServer: 'No server',
    paused: 'Paused',
  },
  trafficChart: {
    title: 'Throughput',
    download: 'Download',
    upload: 'Upload',
    current: 'Now',
    peak: 'Peak',
    noSamples: 'Waiting for traffic data',
    close: 'Close',
  },
  qrModal: {
    title: 'QR Code',
    tabShow: 'Show QR',
    tabScan: 'Scan Image',
    subtitleShow: 'Scan with another device to import this profile or subscription.',
    subtitleScan: 'Upload or paste a screenshot containing a QR code.',
    copyLink: 'Copy Link',
    copied: 'Copied',
    close: 'Close',
    noLink: 'No share link available for this item.',
    previewAlt: 'QR code for sharing',
    dropHint: 'Drop a QR image here or browse',
    uploadButton: 'Choose Image',
    pasteHint: 'Or press Ctrl+V to paste from clipboard',
    decoding: 'Decoding image...',
    decoded: 'Decoded & imported',
    scanScreenButton: 'Scan Screen',
    scanningScreen: 'Scanning screen...',
    errorNoQr: 'No QR code detected in this image.',
    errorNoQrScreen: 'No QR code found on screen. Make sure the QR code is fully visible and try again.',
    errorScreenUnsupported: 'Screen scanning is available in the desktop app.',
    errorLoad: 'Could not read the selected image.',
    errorImport: 'QR decoded, but importing the URI failed.',
  },
};

const ru: TranslationDict = {
  status: {
    connected: 'Подключено',
    connecting: 'Подключение',
    disconnecting: 'Отключение',
    disconnected: 'Отключено',
    standby: 'Ожидание',
    paused: 'На паузе',
    live: 'Онлайн',
    pauseRemaining: 'Возобновление через',
  },
  tabs: {
    nodes: 'Серверы',
    routing: 'Маршруты',
    subscriptions: 'Подписки',
    logs: 'Журнал',
    appearance: 'Оформление',
    settings: 'Настройки',
  },
  nodes: {
    autoBest: 'Автолучший',
    testLatency: 'Тест пинга',
    testing: 'Проверка...',
    selectingOptimal: 'Подбор...',
    importUri: 'Импорт URI',
    favorites: 'Избранное',
    allNodes: 'Все серверы',
    noServersYet: 'Серверов пока нет',
    noMatches: 'Ничего не найдено',
    searchPlaceholder: 'Поиск серверов',
    connect: 'Подключить',
    disconnect: 'Отключить',
    copyLink: 'Копировать ссылку',
    showQr: 'Показать QR',
    scanQr: 'Сканировать QR',
    deleteNode: 'Удалить',
    latency: 'Пинг',
    selected: 'Выбран',
    importHint: 'Вставьте ссылку vless://, vmess://, trojan://, hy2://, ss:// или tuic://',
  },
  routing: {
    simpleRules: 'Простые правила',
    allRules: 'Все правила',
    connections: 'Соединения',
    presets: 'Пресеты',
    checkRoute: 'Проверить маршрут',
    apps: 'Приложения',
    saveRules: 'Сохранить правила',
    saving: 'Сохранение...',
    saved: 'Сохранено',
    unsavedChanges: 'Есть несохранённые изменения',
    defaultLabel: 'По умолчанию',
    defaultOutbound: 'Маршрут по умолчанию',
    direct: 'Напрямую',
    proxy: 'Через VPN',
    block: 'Блокировать',
    routeQueryPlaceholder: 'Домен, URL или IP (например myip.ru)',
    checkAction: 'Проверить',
    matchedRule: 'Сработало правило',
    actionLabel: 'Действие',
    reasonLabel: 'Причина',
    normalizedHost: 'Цель',
    updateRuleSets: 'Обновить rule-sets',
    updateGeoAssets: 'Обновить geo-базы',
    newProfile: 'Новый профиль',
    noActiveConnections: 'Активных соединений нет',
    closeConnection: 'Закрыть соединение',
    ruBypassPreset: 'Обход .ru / .рф',
    ruBlockedPreset: 'Заблокированные в РФ',
    lanDirectPreset: 'Локальная сеть напрямую',
    adsBlockPreset: 'Блокировка рекламы',
    directPlaceholder: 'suffix:ru\nsuffix:рф\nruleset:geoip-ru',
    proxyPlaceholder: 'suffix:youtube.com\nruleset:geosite-ru-blocked',
    blockPlaceholder: 'ruleset:geosite-category-ads-all',
  },
  subscriptions: {
    sync: 'Обновить',
    syncAll: 'Обновить все',
    syncing: 'Обновление...',
    addSubscription: 'Добавить подписку',
    traffic: 'Трафик',
    expires: 'Истекает',
    unlimited: 'Безлимит',
    never: 'Бессрочно',
    nodesCount: 'узлов',
    lastUpdated: 'Обновлено',
    copyUrl: 'Копировать URL',
    showQr: 'Показать QR',
    scanQr: 'Сканировать QR с экрана',
    deleteSubscription: 'Удалить',
    empty: 'Подписок пока нет',
    namePlaceholder: 'Название подписки',
    urlPlaceholder: 'https://example.com/sub',
    add: 'Добавить',
    cancel: 'Отмена',
  },
  settings: {
    tunMode: 'Режим TUN',
    systemProxy: 'Системный прокси',
    killSwitch: 'Kill Switch',
    allowLan: 'Доступ из LAN',
    autoFailover: 'Автопереключение',
    autoConnect: 'Автоподключение',
    resumeReconnect: 'Переподключение после сна',
    autostart: 'Автозапуск',
    startInTray: 'Запуск в трее',
    pauseVpn: 'Пауза VPN',
    pause15m: '15 мин',
    pause1h: '1 час',
    pause2h: '2 часа',
    resumeNow: 'Возобновить',
    wifiRules: 'Правила Wi-Fi',
    diagnostics: 'Диагностика',
    runDiagnostics: 'Запустить диагностику',
    speedtest: 'Тест скорости',
    runSpeedtest: 'Запустить тест',
    language: 'Язык',
    languageEnglish: 'English',
    languageRussian: 'Русский',
    globalHotkeys: 'Горячие клавиши',
    updates: 'Обновления',
    checkUpdates: 'Проверить обновления',
    installUpdate: 'Установить обновление',
    coreMaintenance: 'Обслуживание ядра',
    restartCore: 'Перезапустить ядро',
    backups: 'Резервные копии',
    exportBackup: 'Экспорт копии',
    restoreBackup: 'Восстановить копию',
    download: 'Загрузка',
    upload: 'Отдача',
    ping: 'Пинг',
    jitter: 'Джиттер',
    dns: 'DNS',
    mtu: 'MTU',
    mixedPort: 'Mixed-порт',
    strictRoute: 'Строгий маршрут',
    logLevel: 'Уровень логов',
    warp: 'Cloudflare WARP',
    registerWarp: 'Зарегистрировать WARP',
    relaunchAdmin: 'Перезапустить от админа',
    elevationRequired: 'Требуются права администратора',
  },
  miniPill: {
    connect: 'Подключить',
    disconnect: 'Отключить',
    connecting: 'Подключение',
    expandCompact: 'Открыть компактное окно',
    expandPro: 'Открыть Pro-режим',
    noServer: 'Нет сервера',
    paused: 'Пауза',
  },
  trafficChart: {
    title: 'Трафик',
    download: 'Загрузка',
    upload: 'Отдача',
    current: 'Сейчас',
    peak: 'Пик',
    noSamples: 'Ожидание данных о трафике',
    close: 'Закрыть',
  },
  qrModal: {
    title: 'QR-код',
    tabShow: 'Показать QR',
    tabScan: 'Импорт по фото',
    subtitleShow: 'Отсканируйте другим устройством для импорта профиля или подписки.',
    subtitleScan: 'Загрузите или вставьте скриншот с QR-кодом.',
    copyLink: 'Копировать ссылку',
    copied: 'Скопировано',
    close: 'Закрыть',
    noLink: 'Для этого элемента нет ссылки.',
    previewAlt: 'QR-код для передачи',
    dropHint: 'Перетащите изображение сюда или выберите файл',
    uploadButton: 'Выбрать файл',
    pasteHint: 'Или нажмите Ctrl+V для вставки из буфера',
    decoding: 'Распознавание...',
    decoded: 'Распознано и импортировано',
    scanScreenButton: 'Сканировать экран',
    scanningScreen: 'Сканирование экрана...',
    errorNoQr: 'На изображении не найден QR-код.',
    errorNoQrScreen: 'QR-код на экране не найден. Убедитесь, что он полностью виден, и попробуйте снова.',
    errorScreenUnsupported: 'Сканирование экрана доступно в десктопном приложении.',
    errorLoad: 'Не удалось прочитать выбранное изображение.',
    errorImport: 'QR распознан, но импортировать URI не удалось.',
  },
};

export const dictionaries: Record<Locale, TranslationDict> = { en, ru };

function detectInitialLocale(): Locale {
  if (typeof window !== 'undefined') {
    try {
      const saved = window.localStorage.getItem(LOCALE_STORAGE_KEY);
      if (saved === 'en' || saved === 'ru') return saved;
    } catch {
      // Ignore storage errors (private mode / restricted context)
    }
  }
  if (typeof navigator !== 'undefined' && typeof navigator.language === 'string') {
    return navigator.language.toLowerCase().startsWith('ru') ? 'ru' : 'en';
  }
  return 'en';
}

export interface I18nContextValue {
  locale: Locale;
  t: TranslationDict;
  setLocale: (locale: Locale) => void;
  toggleLocale: () => void;
}

const LocaleContext = createContext<I18nContextValue>({
  locale: 'en',
  t: en,
  setLocale: () => undefined,
  toggleLocale: () => undefined,
});

export interface LocaleProviderProps {
  children: ReactNode;
}

export function LocaleProvider({ children }: LocaleProviderProps) {
  const [locale, setLocaleState] = useState<Locale>(detectInitialLocale);

  const setLocale = useCallback((next: Locale) => {
    setLocaleState(next);
    try {
      window.localStorage.setItem(LOCALE_STORAGE_KEY, next);
    } catch {
      // Ignore storage errors
    }
  }, []);

  const toggleLocale = useCallback(() => {
    setLocale(locale === 'en' ? 'ru' : 'en');
  }, [locale, setLocale]);

  useEffect(() => {
    if (typeof document !== 'undefined') {
      document.documentElement.lang = locale;
    }
  }, [locale]);

  const value = useMemo<I18nContextValue>(
    () => ({
      locale,
      t: dictionaries[locale],
      setLocale,
      toggleLocale,
    }),
    [locale, setLocale, toggleLocale],
  );

  return createElement(LocaleContext.Provider, { value }, children);
}

export function useI18n(): I18nContextValue {
  return useContext(LocaleContext);
}
