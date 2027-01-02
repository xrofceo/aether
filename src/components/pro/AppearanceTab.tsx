import { useState } from 'react';
import {
  Bookmark,
  Check,
  Copy,
  RotateCcw,
  Trash2,
  Upload,
  Volume2,
  VolumeX,
} from 'lucide-react';
import {
  ACCENT_COLOR_SWATCHES,
  FONT_PRESETS,
  HERO_VISUALS,
  RIBBON_COLOR_SWATCHES,
  THEME_PRESETS,
  useTheme,
  type BackdropModeId,
  type OrbStyleId,
  type RowDensityId,
} from '../../state/ThemeContext';
import { useAether } from '../../state/AetherContext';
import { useI18n } from '../../i18n';
import { playClickSound } from '../../lib/sound';

const UI_SCALE_PRESETS = [0.85, 1.0, 1.15, 1.3, 1.5] as const;

const ORB_STYLES: { id: OrbStyleId; label: string }[] = [
  { id: 'frosted', label: 'Frosted' },
  { id: 'minimal', label: 'Minimal' },
  { id: 'matte', label: 'Matte' },
];

const DENSITY_OPTIONS: { id: RowDensityId; label: string }[] = [
  { id: 'airy', label: 'Airy' },
  { id: 'compact', label: 'Compact' },
];

const BACKDROP_OPTIONS: { id: BackdropModeId; label: string }[] = [
  { id: 'none', label: 'Solid' },
  { id: 'mica', label: 'Mica' },
  { id: 'acrylic', label: 'Acrylic' },
];

function SectionLabel({ children }: { children: string }) {
  return (
    <div className="text-[10.5px] font-medium uppercase tracking-[0.09em] text-[var(--text-muted)] mb-2.5">
      {children}
    </div>
  );
}

interface RangeRowProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  displayValue: string;
  onChange: (value: number) => void;
}

function RangeRow({
  label,
  value,
  min,
  max,
  step,
  displayValue,
  onChange,
}: RangeRowProps) {
  return (
    <div className="flex items-center gap-4 py-1.5">
      <span className="w-[104px] shrink-0 text-[12px] text-[var(--text-secondary)]">
        {label}
      </span>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(e) => onChange(parseFloat(e.target.value))}
        aria-label={label}
        className="aether-range flex-1"
      />
      <span className="w-[42px] shrink-0 text-right text-[11.5px] tabular-nums text-[var(--text-muted)]">
        {displayValue}
      </span>
    </div>
  );
}

export function AppearanceTab() {
  const {
    settings,
    savedPresets,
    effectiveBgHex,
    effectiveAccentHex,
    updateTheme,
    resetTheme,
    saveCustomPreset,
    applySavedPreset,
    deleteSavedPreset,
    exportThemeCode,
    importThemeCode,
  } = useTheme();
  const { notify } = useAether();
  const { locale } = useI18n();
  const isRu = locale === 'ru';

  const [presetName, setPresetName] = useState('');
  const [importInput, setImportInput] = useState('');
  const [copiedCode, setCopiedCode] = useState(false);

  const ribbonVisuals = HERO_VISUALS.filter((v) => v.group === 'ribbon');
  const altVisuals = HERO_VISUALS.filter((v) => v.group === 'alt');

  const tick = () => {
    if (settings.soundEnabled) playClickSound();
  };

  const handleReset = () => {
    tick();
    resetTheme();
    notify('Appearance reset to defaults');
  };

  const handleSavePreset = (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = presetName.trim();
    if (!trimmed) return;
    if (saveCustomPreset(trimmed)) {
      tick();
      setPresetName('');
      notify(`Saved preset "${trimmed}"`);
    }
  };

  const handleCopyCode = async () => {
    const code = exportThemeCode();
    if (!code) return;
    try {
      await navigator.clipboard.writeText(code);
      tick();
      setCopiedCode(true);
      notify('Theme code copied');
      window.setTimeout(() => setCopiedCode(false), 1800);
    } catch {
      notify('Clipboard unavailable');
    }
  };

  const handleImportCode = (e: React.FormEvent) => {
    e.preventDefault();
    if (!importInput.trim()) return;
    if (importThemeCode(importInput)) {
      tick();
      setImportInput('');
      notify('Theme code imported');
    } else {
      notify('Invalid theme code');
    }
  };

  return (
    <div className="flex flex-col flex-1 min-h-full pb-4 gap-5">
      {/* 1. Theme Presets & Custom Canvas Color */}
      <section className="pb-4 border-b border-[var(--border-hairline)]">
        <div className="flex items-center justify-between mb-2.5">
          <div className="text-[10.5px] font-medium uppercase tracking-[0.09em] text-[var(--text-muted)]">
            Theme
          </div>
          <div className="flex items-center gap-2.5">
            <label
              className="flex items-center gap-1.5 text-[11px] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer transition-colors"
              title="Pick custom background color"
            >
              <span>Custom Bg</span>
              <input
                type="color"
                value={effectiveBgHex}
                onChange={(e) =>
                  updateTheme({ customBgColor: e.target.value.toUpperCase() })
                }
                className="aether-color-input"
              />
            </label>
            {settings.customBgColor && (
              <button
                type="button"
                onClick={() => {
                  tick();
                  updateTheme({ customBgColor: null });
                }}
                className="text-[10.5px] text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors"
              >
                Clear
              </button>
            )}
          </div>
        </div>

        <div className="grid grid-cols-3 sm:grid-cols-6 gap-1.5">
          {THEME_PRESETS.map((preset) => {
            const active =
              !settings.customBgColor && settings.themeId === preset.id;
            return (
              <button
                key={preset.id}
                type="button"
                onClick={() => {
                  tick();
                  updateTheme({ themeId: preset.id });
                }}
                className={`flex items-center justify-center gap-1.5 h-[32px] px-2 rounded-[8px] border text-[11.5px] whitespace-nowrap transition-colors ${
                  active
                    ? 'border-[var(--border-rim-bright)] bg-[var(--surface-glass-active)] text-[var(--text-primary)]'
                    : 'border-[var(--border-hairline)] bg-[var(--surface-glass)] text-[var(--text-secondary)] hover:border-[var(--border-rim)] hover:text-[var(--text-primary)]'
                }`}
              >
                <span
                  aria-hidden="true"
                  className="h-[9px] w-[9px] rounded-full shrink-0"
                  style={{
                    backgroundColor:
                      preset.id === 'frosted'
                        ? 'rgba(180, 206, 232, 0.35)'
                        : preset.bgCanvas,
                    boxShadow: preset.isLight
                      ? 'inset 0 0 0 1px rgba(0,0,0,0.22)'
                      : 'inset 0 0 0 1px rgba(255,255,255,0.28)',
                  }}
                />
                <span className="truncate">
                  {preset.id === 'frost'
                    ? 'Frost'
                    : preset.id === 'frosted'
                      ? 'Frosted'
                      : preset.label}
                </span>
              </button>
            );
          })}
        </div>
      </section>

      {/* 2. Window Backdrop & Glass Sound Feedback */}
      <section className="flex flex-wrap items-end justify-between gap-4 pb-4 border-b border-[var(--border-hairline)]">
        <div>
          <SectionLabel>Backdrop</SectionLabel>
          <div className="inline-flex rounded-[8px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] p-0.5">
            {BACKDROP_OPTIONS.map((option) => {
              const active = settings.backdrop === option.id;
              return (
                <button
                  key={option.id}
                  type="button"
                  onClick={() => {
                    tick();
                    updateTheme({ backdrop: option.id });
                  }}
                  className={`h-[26px] px-3 rounded-[6px] text-[11.5px] transition-colors ${
                    active
                      ? 'bg-[var(--surface-glass-active)] text-[var(--text-primary)]'
                      : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                  }`}
                >
                  {option.label}
                </button>
              );
            })}
          </div>
        </div>

        <div>
          <SectionLabel>Sound Feedback</SectionLabel>
          <button
            type="button"
            role="switch"
            aria-checked={settings.soundEnabled}
            onClick={() => {
              const next = !settings.soundEnabled;
              updateTheme({ soundEnabled: next });
              if (next) playClickSound();
            }}
            className={`inline-flex items-center gap-2 h-[30px] px-3 rounded-[8px] border text-[11.5px] transition-colors ${
              settings.soundEnabled
                ? 'border-[var(--border-rim-bright)] bg-[var(--surface-glass-active)] text-[var(--text-primary)]'
                : 'border-[var(--border-hairline)] bg-[var(--surface-glass)] text-[var(--text-secondary)] hover:border-[var(--border-rim)] hover:text-[var(--text-primary)]'
            }`}
          >
            {settings.soundEnabled ? (
              <Volume2 className="h-3.5 w-3.5" strokeWidth={1.5} />
            ) : (
              <VolumeX className="h-3.5 w-3.5" strokeWidth={1.5} />
            )}
            <span>Glass Clicks</span>
          </button>
        </div>
      </section>

      {/* 3. UI Scale */}
      <section className="pb-4 border-b border-[var(--border-hairline)]">
        <div className="flex items-center justify-between mb-2.5">
          <div className="text-[10.5px] font-medium uppercase tracking-[0.09em] text-[var(--text-muted)]">
            {isRu ? 'Масштаб интерфейса' : 'UI Scale'}
          </div>
          <span className="text-[10.5px] text-[var(--text-dim)] tabular-nums">
            Ctrl + / − / 0
          </span>
        </div>

        <div className="flex flex-wrap gap-1.5 mb-2.5">
          {UI_SCALE_PRESETS.map((scale) => {
            const active = Math.abs(settings.uiScale - scale) < 0.005;
            return (
              <button
                key={scale}
                type="button"
                onClick={() => {
                  tick();
                  updateTheme({ uiScale: scale });
                }}
                className={`h-[28px] px-3 rounded-[7px] border text-[11.5px] tabular-nums transition-colors ${
                  active
                    ? 'border-[var(--border-rim-bright)] bg-[var(--surface-glass-active)] text-[var(--text-primary)]'
                    : 'border-[var(--border-hairline)] bg-[var(--surface-glass)] text-[var(--text-secondary)] hover:border-[var(--border-rim)] hover:text-[var(--text-primary)]'
                }`}
              >
                {Math.round(scale * 100)}%
              </button>
            );
          })}
        </div>

        <RangeRow
          label={isRu ? 'Масштаб' : 'Scale'}
          value={settings.uiScale}
          min={0.85}
          max={1.5}
          step={0.05}
          displayValue={`${Math.round(settings.uiScale * 100)}%`}
          onChange={(value) => updateTheme({ uiScale: value })}
        />
      </section>

      {/* 4. Hero Visual Mode (Ribbons + Alternatives) */}
      <section className="pb-4 border-b border-[var(--border-hairline)]">
        <SectionLabel>{isRu ? 'Визуал' : 'Hero Visual'}</SectionLabel>

        <div className="text-[10px] text-[var(--text-dim)] tracking-[0.04em] mb-1.5">
          {isRu ? 'Ленты' : 'Ribbons'}
        </div>
        <div className="grid grid-cols-3 gap-2 mb-3">
          {ribbonVisuals.map((visual) => {
            const active = settings.heroVisual === visual.id;
            return (
              <button
                key={visual.id}
                type="button"
                onClick={() => {
                  tick();
                  updateTheme({ heroVisual: visual.id });
                }}
                className={`flex flex-col items-start text-left px-3 py-2 rounded-[8px] border transition-colors ${
                  active
                    ? 'border-[var(--border-rim-bright)] bg-[var(--surface-glass-active)]'
                    : 'border-[var(--border-hairline)] bg-[var(--surface-glass)] hover:border-[var(--border-rim)]'
                }`}
              >
                <span
                  className={`text-[12px] leading-tight ${
                    active
                      ? 'text-[var(--text-primary)] font-medium'
                      : 'text-[var(--text-secondary)]'
                  }`}
                >
                  {isRu ? visual.labelRu : visual.label}
                </span>
                <span className="text-[10px] text-[var(--text-muted)] leading-snug mt-0.5 line-clamp-1">
                  {isRu ? visual.descriptionRu : visual.description}
                </span>
              </button>
            );
          })}
        </div>

        <div className="text-[10px] text-[var(--text-dim)] tracking-[0.04em] mb-1.5">
          {isRu ? 'Другие формы' : 'Alternatives'}
        </div>
        <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
          {altVisuals.map((visual) => {
            const active = settings.heroVisual === visual.id;
            return (
              <button
                key={visual.id}
                type="button"
                onClick={() => {
                  tick();
                  updateTheme({ heroVisual: visual.id });
                }}
                className={`flex flex-col items-start text-left px-3 py-2 rounded-[8px] border transition-colors ${
                  active
                    ? 'border-[var(--border-rim-bright)] bg-[var(--surface-glass-active)]'
                    : 'border-[var(--border-hairline)] bg-[var(--surface-glass)] hover:border-[var(--border-rim)]'
                }`}
              >
                <span
                  className={`text-[12px] leading-tight ${
                    active
                      ? 'text-[var(--text-primary)] font-medium'
                      : 'text-[var(--text-secondary)]'
                  }`}
                >
                  {isRu ? visual.labelRu : visual.label}
                </span>
                <span className="text-[10px] text-[var(--text-muted)] leading-snug mt-0.5 line-clamp-1">
                  {isRu ? visual.descriptionRu : visual.description}
                </span>
              </button>
            );
          })}
        </div>
      </section>

      {/* 4. Visual Color & Shader Tuning */}
      <section className="pb-4 border-b border-[var(--border-hairline)]">
        <div className="flex items-center justify-between mb-2.5">
          <div className="text-[10.5px] font-medium uppercase tracking-[0.09em] text-[var(--text-muted)]">
            Glass Color & Motion
          </div>
          <label className="flex items-center gap-1.5 text-[11px] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer transition-colors">
            <span className="tabular-nums text-[10.5px] text-[var(--text-muted)]">
              {settings.ribbonColor}
            </span>
            <input
              type="color"
              value={settings.ribbonColor}
              onChange={(e) =>
                updateTheme({
                  ribbonColor: e.target.value.toUpperCase(),
                  ribbonTintStrength: Math.max(settings.ribbonTintStrength, 0.35),
                })
              }
              aria-label="Custom ribbon color"
              className="aether-color-input"
            />
          </label>
        </div>

        <div className="flex items-center gap-2.5 mb-3">
          {RIBBON_COLOR_SWATCHES.map((swatch) => {
            const active =
              settings.ribbonColor.toUpperCase() === swatch.hex.toUpperCase();
            return (
              <button
                key={swatch.hex}
                type="button"
                title={swatch.label}
                aria-label={`Ribbon color ${swatch.label}`}
                onClick={() => {
                  tick();
                  updateTheme({
                    ribbonColor: swatch.hex,
                    ribbonTintStrength:
                      swatch.hex === '#F5F7FA'
                        ? 0.08
                        : Math.max(settings.ribbonTintStrength, 0.38),
                  });
                }}
                className={`h-[20px] w-[20px] rounded-full transition-transform hover:scale-110 ${
                  active
                    ? 'ring-1 ring-offset-2 ring-offset-[var(--bg-canvas)] ring-[var(--text-primary)]'
                    : 'ring-1 ring-inset ring-[var(--border-rim-bright)]'
                }`}
                style={{ backgroundColor: swatch.hex }}
              />
            );
          })}
        </div>

        <div className="flex flex-col gap-0.5">
          <RangeRow
            label="Tint Strength"
            value={settings.ribbonTintStrength}
            min={0}
            max={1}
            step={0.02}
            displayValue={`${Math.round(settings.ribbonTintStrength * 100)}%`}
            onChange={(value) => updateTheme({ ribbonTintStrength: value })}
          />
          <RangeRow
            label="Luminance"
            value={settings.ribbonBrightness}
            min={0.45}
            max={1.5}
            step={0.05}
            displayValue={`${Math.round(settings.ribbonBrightness * 100)}%`}
            onChange={(value) => updateTheme({ ribbonBrightness: value })}
          />
          <RangeRow
            label="Motion Speed"
            value={settings.ribbonSpeed}
            min={0.2}
            max={2.0}
            step={0.05}
            displayValue={`${Math.round(settings.ribbonSpeed * 100)}%`}
            onChange={(value) => updateTheme({ ribbonSpeed: value })}
          />
        </div>
      </section>

      {/* 5. UI Accent Color */}
      <section className="pb-4 border-b border-[var(--border-hairline)]">
        <div className="flex items-center justify-between mb-2.5">
          <div className="text-[10.5px] font-medium uppercase tracking-[0.09em] text-[var(--text-muted)]">
            UI Accent
          </div>
          <label className="flex items-center gap-1.5 text-[11px] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer transition-colors">
            <span className="tabular-nums text-[10.5px] text-[var(--text-muted)]">
              {effectiveAccentHex}
            </span>
            <input
              type="color"
              value={effectiveAccentHex}
              onChange={(e) =>
                updateTheme({ accentColor: e.target.value.toUpperCase() })
              }
              aria-label="Custom UI accent color"
              className="aether-color-input"
            />
          </label>
        </div>

        <div className="flex items-center gap-2.5">
          {ACCENT_COLOR_SWATCHES.map((swatch) => {
            const active =
              settings.accentColor.toUpperCase() === swatch.hex.toUpperCase();
            return (
              <button
                key={swatch.hex}
                type="button"
                title={swatch.label}
                aria-label={`Accent color ${swatch.label}`}
                onClick={() => {
                  tick();
                  updateTheme({ accentColor: swatch.hex });
                }}
                className={`h-[20px] w-[20px] rounded-full transition-transform hover:scale-110 ${
                  active
                    ? 'ring-1 ring-offset-2 ring-offset-[var(--bg-canvas)] ring-[var(--text-primary)]'
                    : 'ring-1 ring-inset ring-[var(--border-rim-bright)]'
                }`}
                style={{ backgroundColor: swatch.hex }}
              />
            );
          })}
        </div>
      </section>

      {/* 6. Typography */}
      <section className="pb-4 border-b border-[var(--border-hairline)]">
        <SectionLabel>Typography</SectionLabel>
        <div className="flex flex-wrap gap-2">
          {FONT_PRESETS.map((font) => {
            const active = settings.fontId === font.id;
            return (
              <button
                key={font.id}
                type="button"
                onClick={() => {
                  tick();
                  updateTheme({ fontId: font.id });
                }}
                style={{ fontFamily: font.stack }}
                className={`h-[32px] px-3.5 rounded-[8px] border text-[12.5px] transition-colors ${
                  active
                    ? 'border-[var(--border-rim-bright)] bg-[var(--surface-glass-active)] text-[var(--text-primary)]'
                    : 'border-[var(--border-hairline)] bg-[var(--surface-glass)] text-[var(--text-secondary)] hover:border-[var(--border-rim)] hover:text-[var(--text-primary)]'
                }`}
              >
                {font.label}
              </button>
            );
          })}
        </div>
      </section>

      {/* 7. Orb Style & Row Density */}
      <section className="flex flex-wrap items-center justify-between gap-4 pb-4 border-b border-[var(--border-hairline)]">
        <div>
          <SectionLabel>Connect Orb</SectionLabel>
          <div className="inline-flex rounded-[8px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] p-0.5">
            {ORB_STYLES.map((option) => {
              const active = settings.orbStyle === option.id;
              return (
                <button
                  key={option.id}
                  type="button"
                  onClick={() => {
                    tick();
                    updateTheme({ orbStyle: option.id });
                  }}
                  className={`h-[26px] px-3 rounded-[6px] text-[11.5px] transition-colors ${
                    active
                      ? 'bg-[var(--surface-glass-active)] text-[var(--text-primary)]'
                      : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                  }`}
                >
                  {option.label}
                </button>
              );
            })}
          </div>
        </div>

        <div>
          <SectionLabel>List Density</SectionLabel>
          <div className="inline-flex rounded-[8px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] p-0.5">
            {DENSITY_OPTIONS.map((option) => {
              const active = settings.rowDensity === option.id;
              return (
                <button
                  key={option.id}
                  type="button"
                  onClick={() => {
                    tick();
                    updateTheme({ rowDensity: option.id });
                  }}
                  className={`h-[26px] px-3 rounded-[6px] text-[11.5px] transition-colors ${
                    active
                      ? 'bg-[var(--surface-glass-active)] text-[var(--text-primary)]'
                      : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                  }`}
                >
                  {option.label}
                </button>
              );
            })}
          </div>
        </div>
      </section>

      {/* 8. Custom Presets & Share */}
      <section className="pb-4 border-b border-[var(--border-hairline)] flex flex-col gap-3">
        <div className="flex items-center justify-between">
          <div className="text-[10.5px] font-medium uppercase tracking-[0.09em] text-[var(--text-muted)]">
            Custom Presets & Share
          </div>
          <button
            type="button"
            onClick={handleCopyCode}
            className="inline-flex items-center gap-1.5 text-[11px] text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-colors"
          >
            {copiedCode ? (
              <Check className="h-3 w-3 text-[var(--status-low)]" strokeWidth={1.7} />
            ) : (
              <Copy className="h-3 w-3" strokeWidth={1.5} />
            )}
            <span>{copiedCode ? 'Copied' : 'Copy Code'}</span>
          </button>
        </div>

        {/* Save current look */}
        <form onSubmit={handleSavePreset} className="flex items-center gap-2">
          <input
            type="text"
            value={presetName}
            onChange={(e) => setPresetName(e.target.value)}
            maxLength={32}
            placeholder="Preset name..."
            className="flex-1 h-[30px] px-2.5 rounded-[7px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] text-[11.5px] text-[var(--text-primary)] placeholder:text-[var(--text-dim)] focus:border-[var(--border-rim-bright)] transition-colors"
          />
          <button
            type="submit"
            disabled={!presetName.trim()}
            className="inline-flex items-center gap-1.5 h-[30px] px-3 rounded-[7px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] text-[11.5px] text-[var(--text-secondary)] hover:border-[var(--border-rim)] hover:text-[var(--text-primary)] disabled:opacity-40 transition-colors"
          >
            <Bookmark className="h-3 w-3" strokeWidth={1.5} />
            <span>Save</span>
          </button>
        </form>

        {/* Saved presets chips */}
        {savedPresets.length > 0 && (
          <div className="flex flex-wrap gap-1.5">
            {savedPresets.map((preset) => (
              <div
                key={preset.name}
                className="inline-flex items-center h-[28px] rounded-[7px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] overflow-hidden"
              >
                <button
                  type="button"
                  onClick={() => {
                    if (applySavedPreset(preset.name)) {
                      tick();
                      notify(`Applied "${preset.name}"`);
                    }
                  }}
                  className="h-full px-2.5 text-[11.5px] text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--surface-glass-hover)] transition-colors"
                >
                  {preset.name}
                </button>
                <button
                  type="button"
                  aria-label={`Delete preset ${preset.name}`}
                  onClick={() => {
                    tick();
                    deleteSavedPreset(preset.name);
                  }}
                  className="h-full px-1.5 border-l border-[var(--border-hairline)] text-[var(--text-dim)] hover:text-[var(--status-high)] hover:bg-[var(--surface-glass-hover)] transition-colors"
                >
                  <Trash2 className="h-3 w-3" strokeWidth={1.5} />
                </button>
              </div>
            ))}
          </div>
        )}

        {/* Import theme code */}
        <form onSubmit={handleImportCode} className="flex items-center gap-2">
          <input
            type="text"
            value={importInput}
            onChange={(e) => setImportInput(e.target.value)}
            placeholder="Paste AETHER1:... code"
            className="flex-1 h-[30px] px-2.5 rounded-[7px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] text-[11px] font-mono text-[var(--text-primary)] placeholder:text-[var(--text-dim)] focus:border-[var(--border-rim-bright)] transition-colors"
          />
          <button
            type="submit"
            disabled={!importInput.trim()}
            className="inline-flex items-center gap-1.5 h-[30px] px-3 rounded-[7px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] text-[11.5px] text-[var(--text-secondary)] hover:border-[var(--border-rim)] hover:text-[var(--text-primary)] disabled:opacity-40 transition-colors"
          >
            <Upload className="h-3 w-3" strokeWidth={1.5} />
            <span>Import</span>
          </button>
        </form>
      </section>

      {/* Reset Action */}
      <div className="flex items-center justify-end">
        <button
          type="button"
          onClick={handleReset}
          className="inline-flex items-center gap-1.5 text-[11.5px] text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors"
        >
          <RotateCcw className="h-3 w-3" strokeWidth={1.5} />
          <span>Reset Defaults</span>
        </button>
      </div>
    </div>
  );
}
