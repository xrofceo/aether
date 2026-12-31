import { RotateCcw } from 'lucide-react';
import {
  ACCENT_COLOR_SWATCHES,
  FONT_PRESETS,
  HERO_VISUALS,
  RIBBON_COLOR_SWATCHES,
  THEME_PRESETS,
  useTheme,
  type OrbStyleId,
  type RowDensityId,
} from '../../state/ThemeContext';
import { useAether } from '../../state/AetherContext';

const ORB_STYLES: { id: OrbStyleId; label: string }[] = [
  { id: 'frosted', label: 'Frosted' },
  { id: 'minimal', label: 'Minimal' },
  { id: 'matte', label: 'Matte' },
];

const DENSITY_OPTIONS: { id: RowDensityId; label: string }[] = [
  { id: 'airy', label: 'Airy' },
  { id: 'compact', label: 'Compact' },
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
    effectiveBgHex,
    effectiveAccentHex,
    updateTheme,
    resetTheme,
  } = useTheme();
  const { notify } = useAether();

  const ribbonVisuals = HERO_VISUALS.filter((v) => v.group === 'ribbon');
  const altVisuals = HERO_VISUALS.filter((v) => v.group === 'alt');

  const handleReset = () => {
    resetTheme();
    notify('Appearance reset to defaults');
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
                onClick={() => updateTheme({ customBgColor: null })}
                className="text-[10.5px] text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors"
              >
                Clear
              </button>
            )}
          </div>
        </div>

        <div className="grid grid-cols-5 gap-1.5">
          {THEME_PRESETS.map((preset) => {
            const active =
              !settings.customBgColor && settings.themeId === preset.id;
            return (
              <button
                key={preset.id}
                type="button"
                onClick={() => updateTheme({ themeId: preset.id })}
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
                    backgroundColor: preset.bgCanvas,
                    boxShadow: preset.isLight
                      ? 'inset 0 0 0 1px rgba(0,0,0,0.22)'
                      : 'inset 0 0 0 1px rgba(255,255,255,0.26)',
                  }}
                />
                <span className="truncate">
                  {preset.id === 'frost' ? 'Frost' : preset.label}
                </span>
              </button>
            );
          })}
        </div>
      </section>

      {/* 2. Hero Visual Mode (Ribbons + Alternatives) */}
      <section className="pb-4 border-b border-[var(--border-hairline)]">
        <SectionLabel>Hero Visual</SectionLabel>

        <div className="text-[10px] text-[var(--text-dim)] tracking-[0.04em] mb-1.5">
          Ribbons
        </div>
        <div className="grid grid-cols-3 gap-2 mb-3">
          {ribbonVisuals.map((visual) => {
            const active = settings.heroVisual === visual.id;
            return (
              <button
                key={visual.id}
                type="button"
                onClick={() => updateTheme({ heroVisual: visual.id })}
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
                  {visual.label}
                </span>
                <span className="text-[10px] text-[var(--text-muted)] leading-snug mt-0.5 line-clamp-1">
                  {visual.description}
                </span>
              </button>
            );
          })}
        </div>

        <div className="text-[10px] text-[var(--text-dim)] tracking-[0.04em] mb-1.5">
          Alternatives
        </div>
        <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
          {altVisuals.map((visual) => {
            const active = settings.heroVisual === visual.id;
            return (
              <button
                key={visual.id}
                type="button"
                onClick={() => updateTheme({ heroVisual: visual.id })}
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
                  {visual.label}
                </span>
                <span className="text-[10px] text-[var(--text-muted)] leading-snug mt-0.5 line-clamp-1">
                  {visual.description}
                </span>
              </button>
            );
          })}
        </div>
      </section>

      {/* 3. Visual Color & Shader Tuning */}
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
                onClick={() =>
                  updateTheme({
                    ribbonColor: swatch.hex,
                    ribbonTintStrength:
                      swatch.hex === '#F5F7FA'
                        ? 0.08
                        : Math.max(settings.ribbonTintStrength, 0.38),
                  })
                }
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

      {/* 4. UI Accent Color */}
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
                onClick={() => updateTheme({ accentColor: swatch.hex })}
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

      {/* 5. Typography */}
      <section className="pb-4 border-b border-[var(--border-hairline)]">
        <SectionLabel>Typography</SectionLabel>
        <div className="flex flex-wrap gap-2">
          {FONT_PRESETS.map((font) => {
            const active = settings.fontId === font.id;
            return (
              <button
                key={font.id}
                type="button"
                onClick={() => updateTheme({ fontId: font.id })}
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

      {/* 6. Orb Style & Row Density */}
      <section className="flex flex-wrap items-center justify-between gap-4 pb-3 border-b border-[var(--border-hairline)]">
        <div>
          <SectionLabel>Connect Orb</SectionLabel>
          <div className="inline-flex rounded-[8px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] p-0.5">
            {ORB_STYLES.map((option) => {
              const active = settings.orbStyle === option.id;
              return (
                <button
                  key={option.id}
                  type="button"
                  onClick={() => updateTheme({ orbStyle: option.id })}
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
                  onClick={() => updateTheme({ rowDensity: option.id })}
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
