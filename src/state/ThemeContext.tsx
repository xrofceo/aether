import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from 'react';

export type ThemePresetId =
  | 'obsidian'
  | 'midnight'
  | 'graphite'
  | 'espresso'
  | 'frost';

export type HeroVisualId =
  | 'glass-ribbon'
  | 'chrome-ribbon'
  | 'prism-ribbon'
  | 'trefoil-knot'
  | 'orbital-rings'
  | 'aurora-horizon'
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
  group: 'ribbon' | 'alt';
  description: string;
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
    group: 'ribbon',
    description: 'Clear blown borosilicate ribbon',
    shaderMode: 0,
  },
  {
    id: 'chrome-ribbon',
    label: 'Chrome Silk',
    group: 'ribbon',
    description: 'Liquid mercury mirror band',
    shaderMode: 1,
  },
  {
    id: 'prism-ribbon',
    label: 'Prism Crystal',
    group: 'ribbon',
    description: 'Spectral dispersion glass ribbon',
    shaderMode: 2,
  },
  {
    id: 'trefoil-knot',
    label: 'Obsidian Knot',
    group: 'alt',
    description: 'Floating 3D glass trefoil',
    shaderMode: 3,
  },
  {
    id: 'orbital-rings',
    label: 'Orbital Rings',
    group: 'alt',
    description: 'Concentric optical gyro rings',
    shaderMode: 4,
  },
  {
    id: 'aurora-horizon',
    label: 'Glass Horizon',
    group: 'alt',
    description: 'Minimal curved glass wave',
    shaderMode: 5,
  },
  {
    id: 'none',
    label: 'Minimal Off',
    group: 'alt',
    description: 'Pure canvas, 0% GPU usage',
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
};

const STORAGE_KEY = 'aether.customization.v1';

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

function loadInitialSettings(): ThemeSettings {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_THEME_SETTINGS;
    const parsed = JSON.parse(raw) as Partial<ThemeSettings>;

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

    return {
      themeId: validTheme,
      customBgColor:
        parsed.customBgColor && /^#[0-9a-fA-F]{3,6}$/.test(parsed.customBgColor)
          ? normalizeHex(parsed.customBgColor, '#060608')
          : null,
      accentColor: normalizeHex(
        parsed.accentColor,
        DEFAULT_THEME_SETTINGS.accentColor,
      ),
      ribbonColor: normalizeHex(
        parsed.ribbonColor,
        DEFAULT_THEME_SETTINGS.ribbonColor,
      ),
      ribbonTintStrength: clamp(
        parsed.ribbonTintStrength ?? DEFAULT_THEME_SETTINGS.ribbonTintStrength,
        0,
        1,
      ),
      heroVisual: validVisual,
      ribbonBrightness: clamp(
        parsed.ribbonBrightness ?? DEFAULT_THEME_SETTINGS.ribbonBrightness,
        0.45,
        1.5,
      ),
      ribbonSpeed: clamp(
        parsed.ribbonSpeed ?? DEFAULT_THEME_SETTINGS.ribbonSpeed,
        0.2,
        2.0,
      ),
      fontId: validFont,
      orbStyle: validOrb,
      rowDensity: validDensity,
    };
  } catch {
    return DEFAULT_THEME_SETTINGS;
  }
}

export interface ThemeContextValue {
  settings: ThemeSettings;
  effectiveBgHex: string;
  isLightTheme: boolean;
  effectiveAccentHex: string;
  heroShaderMode: number;
  updateTheme: (patch: Partial<ThemeSettings>) => void;
  resetTheme: () => void;
}

const ThemeContext = createContext<ThemeContextValue | null>(null);

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [settings, setSettings] = useState<ThemeSettings>(loadInitialSettings);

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
    // Keep accent readable if user selects near-white accent on light theme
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
    const root = document.documentElement;
    const font =
      FONT_PRESETS.find((f) => f.id === settings.fontId) ?? FONT_PRESETS[0];

    const elevated = settings.customBgColor
      ? shiftHex(effectiveBgHex, isLightTheme ? 10 : 8)
      : preset.bgElevated;
    const studio = settings.customBgColor
      ? shiftHex(effectiveBgHex, isLightTheme ? -12 : 6)
      : preset.bgStudio;

    root.dataset.theme = isLightTheme ? 'light' : 'dark';
    root.style.setProperty('--bg-canvas', effectiveBgHex);
    root.style.setProperty('--bg-elevated', elevated);
    root.style.setProperty('--bg-studio', studio);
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
  }, [effectiveAccentHex, effectiveBgHex, isLightTheme, preset, settings.fontId, settings.customBgColor]);

  const updateTheme = useCallback((patch: Partial<ThemeSettings>) => {
    setSettings((prev) => {
      const next: ThemeSettings = { ...prev, ...patch };
      if (patch.themeId !== undefined && patch.customBgColor === undefined) {
        next.customBgColor = null;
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
      return next;
    });
  }, []);

  const resetTheme = useCallback(() => {
    setSettings(DEFAULT_THEME_SETTINGS);
  }, []);

  const value = useMemo<ThemeContextValue>(
    () => ({
      settings,
      effectiveBgHex,
      isLightTheme,
      effectiveAccentHex,
      heroShaderMode,
      updateTheme,
      resetTheme,
    }),
    [
      effectiveAccentHex,
      effectiveBgHex,
      heroShaderMode,
      isLightTheme,
      resetTheme,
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
