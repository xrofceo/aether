/**
 * Whisper-luxury crystalline audio feedback using pure Web Audio API.
 * Zero external audio assets; all functions fail silently if audio is unavailable.
 */

let sharedCtx: AudioContext | null = null;

function getAudioContext(): AudioContext | null {
  try {
    if (typeof window === 'undefined') return null;
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext?: typeof AudioContext })
        .webkitAudioContext;
    if (!AudioCtx) return null;
    if (!sharedCtx || sharedCtx.state === 'closed') {
      sharedCtx = new AudioCtx();
    }
    if (sharedCtx.state === 'suspended') {
      void sharedCtx.resume().catch(() => {});
    }
    return sharedCtx;
  } catch {
    return null;
  }
}

function playTone(
  ctx: AudioContext,
  options: {
    type?: OscillatorType;
    startFreq: number;
    endFreq?: number;
    startTime: number;
    attack: number;
    duration: number;
    gainPeak: number;
    filterStart: number;
    filterEnd: number;
  },
): void {
  const osc = ctx.createOscillator();
  const filter = ctx.createBiquadFilter();
  const gain = ctx.createGain();

  osc.type = options.type ?? 'sine';
  osc.frequency.setValueAtTime(options.startFreq, options.startTime);
  if (options.endFreq && options.endFreq !== options.startFreq) {
    osc.frequency.exponentialRampToValueAtTime(
      Math.max(40, options.endFreq),
      options.startTime + options.duration,
    );
  }

  filter.type = 'lowpass';
  filter.Q.setValueAtTime(1.1, options.startTime);
  filter.frequency.setValueAtTime(options.filterStart, options.startTime);
  filter.frequency.exponentialRampToValueAtTime(
    Math.max(120, options.filterEnd),
    options.startTime + options.duration,
  );

  gain.gain.setValueAtTime(0.0001, options.startTime);
  gain.gain.linearRampToValueAtTime(
    options.gainPeak,
    options.startTime + options.attack,
  );
  gain.gain.exponentialRampToValueAtTime(
    0.0001,
    options.startTime + options.duration,
  );

  osc.connect(filter);
  filter.connect(gain);
  gain.connect(ctx.destination);

  osc.start(options.startTime);
  osc.stop(options.startTime + options.duration + 0.04);
}

/** Delicate ascending crystalline harmonic chime for VPN connect. */
export function playConnectSound(): void {
  try {
    const ctx = getAudioContext();
    if (!ctx) return;
    const now = ctx.currentTime + 0.01;

    // Whisper-soft glassy triad (E5 -> B5 -> E6 with shimmer harmonic)
    playTone(ctx, {
      type: 'sine',
      startFreq: 659.25,
      startTime: now,
      attack: 0.016,
      duration: 0.42,
      gainPeak: 0.036,
      filterStart: 2400,
      filterEnd: 920,
    });
    playTone(ctx, {
      type: 'triangle',
      startFreq: 987.77,
      startTime: now + 0.065,
      attack: 0.018,
      duration: 0.48,
      gainPeak: 0.022,
      filterStart: 2900,
      filterEnd: 1050,
    });
    playTone(ctx, {
      type: 'sine',
      startFreq: 1318.51,
      startTime: now + 0.13,
      attack: 0.02,
      duration: 0.62,
      gainPeak: 0.028,
      filterStart: 3600,
      filterEnd: 1200,
    });
  } catch {
    // Ignore audio errors silently
  }
}

/** Soft descending glassy fifth for VPN disconnect. */
export function playDisconnectSound(): void {
  try {
    const ctx = getAudioContext();
    if (!ctx) return;
    const now = ctx.currentTime + 0.01;

    playTone(ctx, {
      type: 'sine',
      startFreq: 987.77,
      endFreq: 968.0,
      startTime: now,
      attack: 0.014,
      duration: 0.30,
      gainPeak: 0.028,
      filterStart: 1950,
      filterEnd: 620,
    });
    playTone(ctx, {
      type: 'sine',
      startFreq: 659.25,
      endFreq: 632.0,
      startTime: now + 0.075,
      attack: 0.016,
      duration: 0.40,
      gainPeak: 0.026,
      filterStart: 1550,
      filterEnd: 460,
    });
  } catch {
    // Ignore audio errors silently
  }
}

/** Ultra-subtle tactile crystal tick for UI interactions. */
export function playClickSound(): void {
  try {
    const ctx = getAudioContext();
    if (!ctx) return;
    const now = ctx.currentTime;

    playTone(ctx, {
      type: 'sine',
      startFreq: 1480,
      endFreq: 940,
      startTime: now,
      attack: 0.004,
      duration: 0.048,
      gainPeak: 0.022,
      filterStart: 3200,
      filterEnd: 1100,
    });
  } catch {
    // Ignore audio errors silently
  }
}
