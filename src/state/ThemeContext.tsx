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
import { invoke } from '@tauri-apps/api/core';
import { resizeWindowForScale } from '../lib/windowBridge';

export type ThemePresetId =
  | 'obsidian'
  | 'midnight'
  | 'graphite'
  | 'espresso'
  | 'frost'
  | 'frosted';

export type BackdropModeId = 'none' | 'mica' | 'acrylic';

export type HeroVisualId =
  | 'glass-ribbon'
  | 'chrome-ribbon'
  | 'prism-ribbon'
  | 'trefoil-knot'
  | 'orbital-rings'
  | 'aurora-horizon'
  | 'liquid-lens'
  | 'mobius-glass'
  | 'traffic-aurora'
  | 'none';

export type FontPresetId =
  | 'inter'
  | 'segoe'
  | 'mono'
  | 'humanist'
  | 'editorial';

export type OrbStyleId = 'frosted' | 'minimal' | 'matte';
export type RowDensityId = 'airy' | 'compact';

export interface ThemePreset {
  id: ThemePresetId;
  label: string;
  bgCanvas: string;
  bgElevated: string;
  bgStudio: string;
  isLight: boolean;
}

export interface HeroVisualOption {
  id: HeroVisualId;
  label: string;
  labelRu: string;
  group: 'ribbon' | 'alt';
  description: string;
  descriptionRu: string;
  shaderMode: number; // -1 when disabled
}

export interface FontPreset {
  id: FontPresetId;
  label: string;
  stack: string;
}

export interface ColorSwatch {
  label: string;
  hex: string;
}

export interface ThemeSettings {
  themeId: ThemePresetId;
  customBgColor: string | null;
  accentColor: string;
  ribbonColor: string;
  ribbonTintStrength: number; // 0..1
  heroVisual: HeroVisualId;
  ribbonBrightness: number; // 0.45..1.5
  ribbonSpeed: number; // 0.2..2.0
  fontId: FontPresetId;
  orbStyle: OrbStyleId;
  rowDensity: RowDensityId;
  backdrop: BackdropModeId;
  soundEnabled: boolean;
  uiScale: number; // 0.85..1.5
}

export interface SavedThemePreset {
  name: string;
  settings: ThemeSettings;
}

export const THEME_PRESETS: ThemePreset[] = [
  {
    id: 'obsidian',
    label: 'Obsidian',
    bgCanvas: '#060608',
    bgElevated: '#0B0B0F',
    bgStudio: '#0B0B0E',
    isLight: false,
  },
  {
    id: 'midnight',
    label: 'Midnight',
    bgCanvas: '#050811',
    bgElevated: '#0A1020',
    bgStudio: '#080C17',
    isLight: false,
  },
  {
    id: 'graphite',
    label: 'Graphite',
    bgCanvas: '#0E0F12',
    bgElevated: '#16181D',
    bgStudio: '#121318',
    isLight: false,
  },
  {
    id: 'espresso',
    label: 'Espresso',
    bgCanvas: '#0C0908',
    bgElevated: '#15110F',
    bgStudio: '#110D0B',
    isLight: false,
  },
  {
    id: 'frosted',
    label: 'Frosted Glass',
    bgCanvas: '#08090D',
    bgElevated: '#10121A',
    bgStudio: '#0D0F16',
    isLight: false,
  },
  {
    id: 'frost',
    label: 'Nordic Frost',
    bgCanvas: '#F3F4F7',
    bgElevated: '#FFFFFF',
    bgStudio: '#E6E8EE',
    isLight: true,
  },
];

export const HERO_VISUALS: HeroVisualOption[] = [
  {
    id: 'glass-ribbon',
    label: 'Liquid Glass',
    labelRu: 'Жидкое стекло',
    group: 'ribbon',
    description: 'Clear blown borosilicate ribbon',
    descriptionRu: 'Прозрачный боросиликат',
    shaderMode: 0,
  },
  {
    id: 'chrome-ribbon',
    label: 'Chrome Silk',
    labelRu: 'Хромовый шёлк',
    group: 'ribbon',
    description: 'Liquid mercury mirror band',
    descriptionRu: 'Зеркальная ртутная лента',
    shaderMode: 1,
  },
  {
    id: 'prism-ribbon',
    label: 'Prism Crystal',
    labelRu: 'Призма-кристалл',
    group: 'ribbon',
    description: 'Spectral dispersion glass ribbon',
    descriptionRu: 'Спектральная дисперсия',
    shaderMode: 2,
  },
  {
    id: 'trefoil-knot',
    label: 'Obsidian Knot',
    labelRu: 'Обсидиановый узел',
    group: 'alt',
    description: 'Floating 3D glass trefoil',
    descriptionRu: 'Объёмное 3D-стекло',
    shaderMode: 3,
  },
  {
    id: 'orbital-rings',
    label: 'Orbital Rings',
    labelRu: 'Орбитальные кольца',
    group: 'alt',
    description: 'Concentric optical gyro rings',
    descriptionRu: 'Концентрический гироскоп',
    shaderMode: 4,
  },
  {
    id: 'aurora-horizon',
    label: 'Glass Horizon',
    labelRu: 'Стеклянный горизонт',
    group: 'alt',
    description: 'Minimal curved glass wave',
    descriptionRu: 'Плавная световая волна',
    shaderMode: 5,
  },
  {
    id: 'liquid-lens',
    label: 'Liquid Lens',
    labelRu: 'Жидкая линза',
    group: 'alt',
    description: 'Biconvex optical dispersion lens',
    descriptionRu: 'Двояковыпуклая оптика',
    shaderMode: 6,
  },
  {
    id: 'mobius-glass',
    label: 'Mobius Glass',
    labelRu: 'Лента Мёбиуса',
    group: 'alt',
    description: 'Seamless half-twist glass loop',
    descriptionRu: 'Непрерывный полуоборот',
    shaderMode: 7,
  },
  {
    id: 'traffic-aurora',
    label: 'Traffic Aurora',
    labelRu: 'Аврора трафика',
    group: 'alt',
    description: 'Concentric reactive glass arcs',
    descriptionRu: 'Реактивные световые дуги',
    shaderMode: 8,
  },
  {
    id: 'none',
    label: 'Minimal Off',
    labelRu: 'Без визуала',
    group: 'alt',
    description: 'Pure canvas, 0% GPU usage',
    descriptionRu: 'Чистый фон, 0% GPU',
    shaderMode: -1,
  },
];

export const FONT_PRESETS: FontPreset[] = [
  {
    id: 'inter',
    label: 'Inter',
    stack:
      '"Inter", "Geist", "Segoe UI Variable", "Segoe UI", system-ui, -apple-system, sans-serif',
  },
  {
    id: 'segoe',
    label: 'Segoe',
    stack: '"Segoe UI Variable", "Segoe UI", system-ui, -apple-system, sans-serif',
  },
  {
    id: 'mono',
    label: 'Mono',
    stack:
      '"JetBrains Mono", "Cascadia Code", ui-monospace, SFMono-Regular, Consolas, monospace',
  },
  {
    id: 'humanist',
    label: 'Humanist',
    stack: '"Calibri", "Candara", "Segoe UI", system-ui, sans-serif',
  },
  {
    id: 'editorial',
    label: 'Editorial',
    stack: '"Georgia", "Cambria", "Times New Roman", serif',
  },
];

export const RIBBON_COLOR_SWATCHES: ColorSwatch[] = [
  { label: 'Pure Pearl', hex: '#F5F7FA' },
  { label: 'Ice Cyan', hex: '#7DD3FC' },
  { label: 'Emerald', hex: '#4EA885' },
  { label: 'Cobalt', hex: '#60A5FA' },
  { label: 'Amethyst', hex: '#A78BFA' },
  { label: 'Amber', hex: '#F5B971' },
  { label: 'Rose', hex: '#F472B6' },
];

export const ACCENT_COLOR_SWATCHES: ColorSwatch[] = [
  { label: 'Pearl', hex: '#F4F4F6' },
  { label: 'Ice', hex: '#7DD3FC' },
  { label: 'Emerald', hex: '#4EA885' },
  { label: 'Cobalt', hex: '#60A5FA' },
  { label: 'Amethyst', hex: '#A78BFA' },
  { label: 'Amber', hex: '#E5A95C' },
  { label: 'Rose', hex: '#F06A9B' },
];

export const DEFAULT_THEME_SETTINGS: ThemeSettings = {
  themeId: 'obsidian',
  customBgColor: null,
  accentColor: '#F4F4F6',
  ribbonColor: '#BFE6F2',
  ribbonTintStrength: 0.18,
  heroVisual: 'glass-ribbon',
  ribbonBrightness: 1.0,
  ribbonSpeed: 1.0,
  fontId: 'inter',
  orbStyle: 'frosted',
  rowDensity: 'airy',
  backdrop: 'none',
  soundEnabled: false,
  uiScale: 1.0,
};

const STORAGE_KEY = 'aether.customization.v1';
const SAVED_PRESETS_KEY = 'aether.savedThemes.v1';
const THEME_CODE_PREFIX = 'AETHER1:';

export function normalizeHex(input: string | null | undefined, fallback: string): string {
  if (!input) return fallback;
  const trimmed = input.trim();
  if (/^#[0-9a-fA-F]{6}$/.test(trimmed)) return trimmed.toUpperCase();
  if (/^#[0-9a-fA-F]{3}$/.test(trimmed)) {
    const r = trimmed[1];
    const g = trimmed[2];
    const b = trimmed[3];
    return `#${r}${r}${g}${g}${b}${b}`.toUpperCase();
  }
  return fallback;
}

export function hexToRgb01(hex: string): [number, number, number] {
  const clean = normalizeHex(hex, '#060608').slice(1);
  const r = parseInt(clean.slice(0, 2), 16) / 255;
  const g = parseInt(clean.slice(2, 4), 16) / 255;
  const b = parseInt(clean.slice(4, 6), 16) / 255;
  return [r, g, b];
}

function hexToRgba(hex: string, alpha: number): string {
  const clean = normalizeHex(hex, '#08090D').slice(1);
  const r = parseInt(clean.slice(0, 2), 16);
  const g = parseInt(clean.slice(2, 4), 16);
  const b = parseInt(clean.slice(4, 6), 16);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

function getRelativeLuminance(hex: string): number {
  const [r, g, b] = hexToRgb01(hex).map((c) =>
    c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4),
  );
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function shiftHex(hex: string, delta: number): string {
  const [r, g, b] = hexToRgb01(hex).map((c) =>
    Math.round(Math.max(0, Math.min(255, c * 255 + delta))),
  );
  return `#${r.toString(16).padStart(2, '0')}${g.toString(16).padStart(2, '0')}${b.toString(16).padStart(2, '0')}`.toUpperCase();
}

function clamp(value: number, min: number, max: number): number {
  if (!Number.isFinite(value)) return min;
  return Math.max(min, Math.min(max, value));
}

function sanitizeThemeSettings(parsed: Partial<ThemeSettings> | null | undefined): ThemeSettings {
  if (!parsed || typeof parsed !== 'object') return DEFAULT_THEME_SETTINGS;

  const validTheme = THEME_PRESETS.some((p) => p.id === parsed.themeId)
    ? (parsed.themeId as ThemePresetId)
    : DEFAULT_THEME_SETTINGS.themeId;
  const validVisual = HERO_VISUALS.some((v) => v.id === parsed.heroVisual)
    ? (parsed.heroVisual as HeroVisualId)
    : DEFAULT_THEME_SETTINGS.heroVisual;
  const validFont = FONT_PRESETS.some((f) => f.id === parsed.fontId)
    ? (parsed.fontId as FontPresetId)
    : DEFAULT_THEME_SETTINGS.fontId;
  const validOrb: OrbStyleId =
    parsed.orbStyle === 'frosted' ||
    parsed.orbStyle === 'minimal' ||
    parsed.orbStyle === 'matte'
      ? parsed.orbStyle
      : DEFAULT_THEME_SETTINGS.orbStyle;
  const validDensity: RowDensityId =
    parsed.rowDensity === 'airy' || parsed.rowDensity === 'compact'
      ? parsed.rowDensity
      : DEFAULT_THEME_SETTINGS.rowDensity;
  const validBackdrop: BackdropModeId =
    parsed.backdrop === 'none' ||
    parsed.backdrop === 'mica' ||
    parsed.backdrop === 'acrylic'
      ? parsed.backdrop
      : DEFAULT_THEME_SETTINGS.backdrop;

  return {
    themeId: validTheme,
    customBgColor:
      typeof parsed.customBgColor === 'string' &&
      /^#[0-9a-fA-F]{3,6}$/.test(parsed.customBgColor)
        ? normalizeHex(parsed.customBgColor, '#060608')
        : null,
    accentColor: normalizeHex(
      typeof parsed.accentColor === 'string' ? parsed.accentColor : null,
      DEFAULT_THEME_SETTINGS.accentColor,
    ),
    ribbonColor: normalizeHex(
      typeof parsed.ribbonColor === 'string' ? parsed.ribbonColor : null,
      DEFAULT_THEME_SETTINGS.ribbonColor,
    ),
    ribbonTintStrength: clamp(
      typeof parsed.ribbonTintStrength === 'number'
        ? parsed.ribbonTintStrength
        : DEFAULT_THEME_SETTINGS.ribbonTintStrength,
      0,
      1,
    ),
    heroVisual: validVisual,
    ribbonBrightness: clamp(
      typeof parsed.ribbonBrightness === 'number'
        ? parsed.ribbonBrightness
        : DEFAULT_THEME_SETTINGS.ribbonBrightness,
      0.45,
      1.5,
    ),
    ribbonSpeed: clamp(
      typeof parsed.ribbonSpeed === 'number'
        ? parsed.ribbonSpeed
        : DEFAULT_THEME_SETTINGS.ribbonSpeed,
      0.2,
      2.0,
    ),
    fontId: validFont,
    orbStyle: validOrb,
    rowDensity: validDensity,
    backdrop: validBackdrop,
    soundEnabled:
      typeof parsed.soundEnabled === 'boolean'
        ? parsed.soundEnabled
        : DEFAULT_THEME_SETTINGS.soundEnabled,
    uiScale:
      typeof parsed.uiScale === 'number' && Number.isFinite(parsed.uiScale)
        ? clamp(Math.round(parsed.uiScale * 100) / 100, 0.85, 1.5)
        : DEFAULT_THEME_SETTINGS.uiScale,
  };
}

function loadInitialSettings(): ThemeSettings {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_THEME_SETTINGS;
    return sanitizeThemeSettings(JSON.parse(raw) as Partial<ThemeSettings>);
  } catch {
    return DEFAULT_THEME_SETTINGS;
  }
}

function loadInitialSavedPresets(): SavedThemePreset[] {
  try {
    const raw = window.localStorage.getItem(SAVED_PRESETS_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    const clean: SavedThemePreset[] = [];
    for (const item of parsed) {
      if (
        item &&
        typeof item === 'object' &&
        typeof item.name === 'string' &&
        item.name.trim().length > 0 &&
        item.settings &&
        typeof item.settings === 'object'
      ) {
        clean.push({
          name: item.name.trim().slice(0, 32),
          settings: sanitizeThemeSettings(item.settings as Partial<ThemeSettings>),
        });
      }
    }
    return clean;
  } catch {
    return [];
  }
}

function encodeBase64Utf8(str: string): string {
  const bytes = new TextEncoder().encode(str);
  let binary = '';
  for (let i = 0; i < bytes.length; i++) {
    binary += String.fromCharCode(bytes[i]);
  }
  return window.btoa(binary);
}

function decodeBase64Utf8(b64: string): string {
  const binary = window.atob(b64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    bytes[i] = binary.charCodeAt(i);
  }
  return new TextDecoder().decode(bytes);
}

export interface ThemeContextValue {
  settings: ThemeSettings;
  savedPresets: SavedThemePreset[];
  effectiveBgHex: string;
  isLightTheme: boolean;
  effectiveAccentHex: string;
  heroShaderMode: number;
  updateTheme: (patch: Partial<ThemeSettings>) => void;
  resetTheme: () => void;
  saveCustomPreset: (name: string) => boolean;
  applySavedPreset: (name: string) => boolean;
  deleteSavedPreset: (name: string) => void;
  exportThemeCode: () => string;
  importThemeCode: (code: string) => boolean;
}

const ThemeContext = createContext<ThemeContextValue | null>(null);

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [settings, setSettings] = useState<ThemeSettings>(loadInitialSettings);
  const [savedPresets, setSavedPresets] = useState<SavedThemePreset[]>(
    loadInitialSavedPresets,
  );

  const preset = useMemo(
    () =>
      THEME_PRESETS.find((p) => p.id === settings.themeId) ?? THEME_PRESETS[0],
    [settings.themeId],
  );

  const effectiveBgHex = useMemo(
    () =>
      settings.customBgColor
        ? normalizeHex(settings.customBgColor, preset.bgCanvas)
        : preset.bgCanvas,
    [preset.bgCanvas, settings.customBgColor],
  );

  const isLightTheme = useMemo(
    () => getRelativeLuminance(effectiveBgHex) > 0.45,
    [effectiveBgHex],
  );

  const effectiveAccentHex = useMemo(() => {
    const accent = normalizeHex(
      settings.accentColor,
      isLightTheme ? '#181A22' : '#F4F4F6',
    );
    const accentLum = getRelativeLuminance(accent);
    if (isLightTheme && accentLum > 0.72) return '#1C1E26';
    if (!isLightTheme && accentLum < 0.06) return '#F4F4F6';
    return accent;
  }, [isLightTheme, settings.accentColor]);

  const heroShaderMode = useMemo(() => {
    const match = HERO_VISUALS.find((v) => v.id === settings.heroVisual);
    return match ? match.shaderMode : 0;
  }, [settings.heroVisual]);

  useEffect(() => {
    try {
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(settings));
    } catch {
      // Ignore storage quota errors
    }
  }, [settings]);

  useEffect(() => {
    try {
      window.localStorage.setItem(
        SAVED_PRESETS_KEY,
        JSON.stringify(savedPresets),
      );
    } catch {
      // Ignore storage quota errors
    }
  }, [savedPresets]);

  // Apply UI scale cleanly on the root document element and auto-resize desktop window
  const scaleMountedRef = useRef(false);
  useEffect(() => {
    const root = document.documentElement;
    if (Math.abs(settings.uiScale - 1) < 0.001) {
      root.style.zoom = '';
    } else {
      root.style.zoom = String(settings.uiScale);
    }

    if (!scaleMountedRef.current) {
      scaleMountedRef.current = true;
      if (Math.abs(settings.uiScale - 1) < 0.001) return;
    }
    void resizeWindowForScale(settings.uiScale);
  }, [settings.uiScale]);

  // Keyboard shortcuts: Ctrl + / Ctrl = (zoom in), Ctrl - (zoom out), Ctrl 0 (reset)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
      if (e.key === '+' || e.key === '=' || e.code === 'Equal' || e.code === 'NumpadAdd') {
        e.preventDefault();
        setSettings((prev) => ({
          ...prev,
          uiScale: clamp(Math.round((prev.uiScale + 0.1) * 100) / 100, 0.85, 1.5),
        }));
      } else if (e.key === '-' || e.key === '_' || e.code === 'Minus' || e.code === 'NumpadSubtract') {
        e.preventDefault();
        setSettings((prev) => ({
          ...prev,
          uiScale: clamp(Math.round((prev.uiScale - 0.1) * 100) / 100, 0.85, 1.5),
        }));
      } else if (e.key === '0' || e.code === 'Digit0' || e.code === 'Numpad0') {
        e.preventDefault();
        setSettings((prev) =>
          prev.uiScale === 1.0 ? prev : { ...prev, uiScale: 1.0 },
        );
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  // Sync Windows 11 native backdrop via Tauri when running inside desktop shell
  useEffect(() => {
    const root = document.documentElement;
    root.dataset.backdrop = settings.backdrop;

    if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
      void invoke('set_window_backdrop', { mode: settings.backdrop }).catch(() => {
        // Ignore when command is unavailable or unsupported on current OS
      });
    }
  }, [settings.backdrop]);

  useEffect(() => {
    const root = document.documentElement;
    const font =
      FONT_PRESETS.find((f) => f.id === settings.fontId) ?? FONT_PRESETS[0];

    const elevatedHex = settings.customBgColor
      ? shiftHex(effectiveBgHex, isLightTheme ? 10 : 8)
      : preset.bgElevated;
    const studioHex = settings.customBgColor
      ? shiftHex(effectiveBgHex, isLightTheme ? -12 : 6)
      : preset.bgStudio;

    const isTranslucent = settings.backdrop !== 'none';
    const canvasCss = isTranslucent
      ? isLightTheme
        ? hexToRgba(effectiveBgHex, 0.58)
        : settings.themeId === 'frosted' && !settings.customBgColor
          ? 'rgba(8, 9, 13, 0.56)'
          : hexToRgba(effectiveBgHex, 0.56)
      : effectiveBgHex;
    const elevatedCss = isTranslucent
      ? hexToRgba(elevatedHex, isLightTheme ? 0.44 : 0.48)
      : elevatedHex;
    const studioCss = isTranslucent
      ? hexToRgba(studioHex, isLightTheme ? 0.48 : 0.52)
      : studioHex;

    root.dataset.theme = isLightTheme ? 'light' : 'dark';
    root.style.setProperty('--bg-canvas', canvasCss);
    root.style.setProperty('--bg-elevated', elevatedCss);
    root.style.setProperty('--bg-studio', studioCss);
    root.style.setProperty('--accent-color', effectiveAccentHex);
    root.style.setProperty('--font-sans', font.stack);

    if (isLightTheme) {
      root.style.setProperty('--surface-glass', 'rgba(15, 18, 28, 0.035)');
      root.style.setProperty('--surface-glass-hover', 'rgba(15, 18, 28, 0.065)');
      root.style.setProperty('--surface-glass-active', 'rgba(15, 18, 28, 0.095)');
      root.style.setProperty('--border-hairline', 'rgba(15, 18, 28, 0.09)');
      root.style.setProperty('--border-rim', 'rgba(15, 18, 28, 0.16)');
      root.style.setProperty('--border-rim-bright', 'rgba(15, 18, 28, 0.30)');
      root.style.setProperty('--border-active', 'rgba(15, 18, 28, 0.22)');
      root.style.setProperty('--text-primary', '#121318');
      root.style.setProperty('--text-secondary', '#434652');
      root.style.setProperty('--text-muted', '#636775');
      root.style.setProperty('--text-dim', '#868A98');
      root.style.setProperty('--status-low', '#257D5D');
      root.style.setProperty('--status-mid', '#9E7328');
      root.style.setProperty('--status-high', '#B24343');
      root.style.setProperty('--status-idle', '#969AA6');
    } else {
      root.style.setProperty('--surface-glass', 'rgba(255, 255, 255, 0.03)');
      root.style.setProperty('--surface-glass-hover', 'rgba(255, 255, 255, 0.055)');
      root.style.setProperty('--surface-glass-active', 'rgba(255, 255, 255, 0.075)');
      root.style.setProperty('--border-hairline', 'rgba(255, 255, 255, 0.06)');
      root.style.setProperty('--border-rim', 'rgba(255, 255, 255, 0.12)');
      root.style.setProperty('--border-rim-bright', 'rgba(255, 255, 255, 0.28)');
      root.style.setProperty('--border-active', 'rgba(255, 255, 255, 0.14)');
      root.style.setProperty('--text-primary', '#F4F4F6');
      root.style.setProperty('--text-secondary', '#9A9AA4');
      root.style.setProperty('--text-muted', '#6E6E78');
      root.style.setProperty('--text-dim', '#4E4E58');
      root.style.setProperty('--status-low', '#4EA885');
      root.style.setProperty('--status-mid', '#C49B5F');
      root.style.setProperty('--status-high', '#C06C6C');
      root.style.setProperty('--status-idle', '#5E5E68');
    }
  }, [
    effectiveAccentHex,
    effectiveBgHex,
    isLightTheme,
    preset,
    settings.backdrop,
    settings.customBgColor,
    settings.fontId,
    settings.themeId,
  ]);

  const updateTheme = useCallback((patch: Partial<ThemeSettings>) => {
    setSettings((prev) => {
      const next: ThemeSettings = { ...prev, ...patch };
      if (patch.themeId !== undefined && patch.customBgColor === undefined) {
        next.customBgColor = null;
      }
      if (
        patch.themeId === 'frosted' &&
        patch.backdrop === undefined &&
        prev.backdrop === 'none'
      ) {
        next.backdrop = 'acrylic';
      }
      if (patch.ribbonTintStrength !== undefined) {
        next.ribbonTintStrength = clamp(patch.ribbonTintStrength, 0, 1);
      }
      if (patch.ribbonBrightness !== undefined) {
        next.ribbonBrightness = clamp(patch.ribbonBrightness, 0.45, 1.5);
      }
      if (patch.ribbonSpeed !== undefined) {
        next.ribbonSpeed = clamp(patch.ribbonSpeed, 0.2, 2.0);
      }
      if (patch.uiScale !== undefined) {
        next.uiScale = Number.isFinite(patch.uiScale)
          ? clamp(Math.round(patch.uiScale * 100) / 100, 0.85, 1.5)
          : DEFAULT_THEME_SETTINGS.uiScale;
      }
      return next;
    });
  }, []);

  const resetTheme = useCallback(() => {
    setSettings(DEFAULT_THEME_SETTINGS);
  }, []);

  const saveCustomPreset = useCallback(
    (name: string): boolean => {
      const trimmed = name.trim().slice(0, 32);
      if (!trimmed) return false;
      setSavedPresets((prev) => {
        const snapshot: ThemeSettings = { ...settings };
        const idx = prev.findIndex(
          (p) => p.name.toLowerCase() === trimmed.toLowerCase(),
        );
        if (idx >= 0) {
          const copy = prev.slice();
          copy[idx] = { name: trimmed, settings: snapshot };
          return copy;
        }
        return [...prev, { name: trimmed, settings: snapshot }];
      });
      return true;
    },
    [settings],
  );

  const applySavedPreset = useCallback(
    (name: string): boolean => {
      const match = savedPresets.find((p) => p.name === name);
      if (!match) return false;
      setSettings(sanitizeThemeSettings(match.settings));
      return true;
    },
    [savedPresets],
  );

  const deleteSavedPreset = useCallback((name: string) => {
    setSavedPresets((prev) => prev.filter((p) => p.name !== name));
  }, []);

  const exportThemeCode = useCallback((): string => {
    try {
      return `${THEME_CODE_PREFIX}${encodeBase64Utf8(JSON.stringify(settings))}`;
    } catch {
      return '';
    }
  }, [settings]);

  const importThemeCode = useCallback((code: string): boolean => {
    try {
      const trimmed = code.trim();
      if (!trimmed.startsWith(THEME_CODE_PREFIX)) return false;
      const b64 = trimmed.slice(THEME_CODE_PREFIX.length).trim();
      if (!b64) return false;
      const json = decodeBase64Utf8(b64);
      const parsed = JSON.parse(json) as Partial<ThemeSettings>;
      if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
        return false;
      }
      setSettings(sanitizeThemeSettings(parsed));
      return true;
    } catch {
      return false;
    }
  }, []);

  const value = useMemo<ThemeContextValue>(
    () => ({
      settings,
      savedPresets,
      effectiveBgHex,
      isLightTheme,
      effectiveAccentHex,
      heroShaderMode,
      updateTheme,
      resetTheme,
      saveCustomPreset,
      applySavedPreset,
      deleteSavedPreset,
      exportThemeCode,
      importThemeCode,
    }),
    [
      applySavedPreset,
      deleteSavedPreset,
      effectiveAccentHex,
      effectiveBgHex,
      exportThemeCode,
      heroShaderMode,
      importThemeCode,
      isLightTheme,
      resetTheme,
      saveCustomPreset,
      savedPresets,
      settings,
      updateTheme,
    ],
  );

  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
}

export function useTheme(): ThemeContextValue {
  const ctx = useContext(ThemeContext);
  if (!ctx) throw new Error('useTheme must be used inside ThemeProvider');
  return ctx;
}
