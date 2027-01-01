import { useEffect, useRef, useState } from 'react';
import vertSource from './ribbon.vert.glsl?raw';
import fragSource from './ribbon.frag.glsl?raw';

export type RibbonConnectionState =
  | 'disconnected'
  | 'connecting'
  | 'connected'
  | 'disconnecting';

export interface RibbonUniformTargets {
  /** High-level VPN connection state; overrides inferred uState/uEnergy when supplied. */
  state?: RibbonConnectionState;
  /** Normalized cursor X in [0, 1] across the left pane. */
  pointerX: number;
  /** Normalized cursor Y in [0, 1] (bottom = 0, top = 1). */
  pointerY: number;
  /** Continuous energy fallback in [0, 1] for callers that omit `state`. */
  energy: number;
  /** Normalized live throughput reactivity in [0, 1]. */
  trafficIntensity: number;
  /** Direct pulse uniform fallback in [0, 1]. */
  pulse: number;
  /** Incrementing integer that triggers a clean 1.15s expanding shockwave (uPulse: 0 -> 1). */
  pulseTrigger?: number;
  /** Optional mutable pointer ref read directly in RAF with zero React re-renders. */
  pointerRef?: React.RefObject<{ x: number; y: number }>;
  /** Active visual mode: 0=glass, 1=chrome, 2=prism, 3=knot, 4=rings, 5=horizon, 6=lens, 7=mobius, 8=aurora. */
  heroMode?: number;
  /** Normalized RGB tint color. */
  tintColor?: [number, number, number];
  /** Color tint strength in [0, 1]. */
  tintStrength?: number;
  /** Brightness / luminance multiplier in [0.45, 1.5]. */
  brightness?: number;
  /** Motion speed multiplier in [0.2, 2.0]. */
  speed?: number;
  /** Normalized RGB background clear color. */
  bgColor?: [number, number, number];
  /** Whether the active theme is light mode. */
  isLight?: boolean;
  /** Clear canvas to transparent alpha 0.0 (for frosted/Mica/Acrylic backdrops). */
  transparent?: boolean;
}

export interface AetherShaderStats {
  backend: 'webgl2' | 'fallback';
  fps: number;
  uState: number;
  uEnergy: number;
  uPulse: number;
  uTrafficIntensity: number;
  uHeroMode: number;
  paused: boolean;
  frameCount: number;
}

declare global {
  interface Window {
    __AETHER_SHADER_STATS__?: AetherShaderStats;
  }
}

const DEFAULT_TARGETS: Required<
  Omit<RibbonUniformTargets, 'state' | 'pointerRef'>
> & {
  state?: RibbonConnectionState;
  pointerRef?: React.RefObject<{ x: number; y: number }>;
} = {
  state: undefined,
  pointerX: 0.5,
  pointerY: 0.5,
  energy: 0.22,
  trafficIntensity: 0.0,
  pulse: 0.0,
  pulseTrigger: 0,
  heroMode: 0,
  tintColor: [0.75, 0.9, 0.95],
  tintStrength: 0.18,
  brightness: 1.0,
  speed: 1.0,
  bgColor: [0.023529, 0.023529, 0.031373],
  isLight: false,
  transparent: false,
};

const U_SEGS = 96;
const V_SEGS = 18;
const PART_COUNT = 3;
const PULSE_DURATION_SEC = 1.15;

function compileShader(
  gl: WebGL2RenderingContext,
  type: number,
  source: string,
): WebGLShader {
  const shader = gl.createShader(type);
  if (!shader) {
    throw new Error('Failed to create WebGL2 shader');
  }
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    const log = gl.getShaderInfoLog(shader) ?? 'Unknown shader compile error';
    gl.deleteShader(shader);
    throw new Error(`Shader compile error: ${log}`);
  }
  return shader;
}

function linkProgram(
  gl: WebGL2RenderingContext,
  vertSrc: string,
  fragSrc: string,
): WebGLProgram {
  const vert = compileShader(gl, gl.VERTEX_SHADER, vertSrc);
  const frag = compileShader(gl, gl.FRAGMENT_SHADER, fragSrc);
  const program = gl.createProgram();
  if (!program) {
    gl.deleteShader(vert);
    gl.deleteShader(frag);
    throw new Error('Failed to create WebGL2 program');
  }
  gl.attachShader(program, vert);
  gl.attachShader(program, frag);
  gl.linkProgram(program);
  gl.deleteShader(vert);
  gl.deleteShader(frag);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    const log = gl.getProgramInfoLog(program) ?? 'Unknown program link error';
    gl.deleteProgram(program);
    throw new Error(`Program link error: ${log}`);
  }
  return program;
}

interface RibbonMesh {
  vao: WebGLVertexArrayObject;
  vbo: WebGLBuffer;
  ibo: WebGLBuffer;
  indexCount: number;
  singleIndexCount: number;
}

function buildClosedLenticularMesh(gl: WebGL2RenderingContext): RibbonMesh {
  const cols = U_SEGS + 1;
  const rows = V_SEGS + 1;
  const vertsPerPart = cols * rows;
  const totalVerts = vertsPerPart * PART_COUNT;
  const indicesPerPart = U_SEGS * V_SEGS * 6;
  const totalIndices = indicesPerPart * PART_COUNT;

  // Interleaved layout: [u, v, part]
  const vertices = new Float32Array(totalVerts * 3);
  const indices = new Uint32Array(totalIndices);

  let vOffset = 0;
  let iOffset = 0;

  for (let part = 0; part < PART_COUNT; part++) {
    const baseVertex = part * vertsPerPart;

    for (let ui = 0; ui < cols; ui++) {
      const u = ui / U_SEGS;
      for (let vi = 0; vi < rows; vi++) {
        const v = vi / V_SEGS; // [0, 1] -> angle [0, 2*PI]
        vertices[vOffset++] = u;
        vertices[vOffset++] = v;
        vertices[vOffset++] = part;
      }
    }

    for (let ui = 0; ui < U_SEGS; ui++) {
      for (let vi = 0; vi < V_SEGS; vi++) {
        const a = baseVertex + ui * rows + vi;
        const b = baseVertex + (ui + 1) * rows + vi;
        const c = baseVertex + (ui + 1) * rows + (vi + 1);
        const d = baseVertex + ui * rows + (vi + 1);

        // Outward CCW winding matching vertex shader frame (T x dA points outward)
        indices[iOffset++] = a;
        indices[iOffset++] = b;
        indices[iOffset++] = d;

        indices[iOffset++] = b;
        indices[iOffset++] = c;
        indices[iOffset++] = d;
      }
    }
  }

  const vao = gl.createVertexArray();
  const vbo = gl.createBuffer();
  const ibo = gl.createBuffer();
  if (!vao || !vbo || !ibo) {
    if (vao) gl.deleteVertexArray(vao);
    if (vbo) gl.deleteBuffer(vbo);
    if (ibo) gl.deleteBuffer(ibo);
    throw new Error('Failed to allocate ribbon WebGL2 buffers');
  }

  gl.bindVertexArray(vao);

  gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
  gl.bufferData(gl.ARRAY_BUFFER, vertices, gl.STATIC_DRAW);

  // location 0: vec2 aUV
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 12, 0);

  // location 1: float aPart
  gl.enableVertexAttribArray(1);
  gl.vertexAttribPointer(1, 1, gl.FLOAT, false, 12, 8);

  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo);
  gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, indices, gl.STATIC_DRAW);

  gl.bindVertexArray(null);

  return { vao, vbo, ibo, indexCount: totalIndices, singleIndexCount: indicesPerPart };
}

function damp(current: number, target: number, lambda: number, dt: number): number {
  return current + (target - current) * (1 - Math.exp(-lambda * Math.min(dt, 0.05)));
}

function resolveStateTargets(t: RibbonUniformTargets): {
  stateValue: number;
  energyValue: number;
  flowSpeed: number;
} {
  const traffic = Math.max(0, Math.min(1, t.trafficIntensity));

  if (t.state === 'connected') {
    return {
      stateValue: 2.0,
      energyValue: 1.0,
      flowSpeed: 0.78 + 0.36 * traffic,
    };
  }
  if (t.state === 'connecting') {
    return {
      stateValue: 1.0,
      energyValue: 0.80,
      flowSpeed: 1.32,
    };
  }
  if (t.state === 'disconnecting') {
    return {
      stateValue: 0.35,
      energyValue: 0.34,
      flowSpeed: 0.50,
    };
  }
  if (t.state === 'disconnected') {
    return {
      stateValue: 0.0,
      energyValue: 0.24,
      flowSpeed: 0.34,
    };
  }

  const clamped = Math.max(0, Math.min(1, t.energy));
  if (clamped >= 0.75) {
    return {
      stateValue: 2.0,
      energyValue: clamped,
      flowSpeed: 0.78 + 0.36 * traffic,
    };
  }
  if (clamped >= 0.35) {
    return {
      stateValue: 1.0,
      energyValue: clamped,
      flowSpeed: 1.25,
    };
  }
  return {
    stateValue: 0.0,
    energyValue: Math.max(0.20, clamped),
    flowSpeed: 0.34,
  };
}

function writeStats(stats: AetherShaderStats, canvas?: HTMLCanvasElement | null): void {
  window.__AETHER_SHADER_STATS__ = stats;
  if (canvas) {
    canvas.dataset.shaderBackend = stats.backend;
    canvas.dataset.shaderFps = String(stats.fps);
    canvas.dataset.shaderState = String(stats.uState);
    canvas.dataset.shaderEnergy = String(stats.uEnergy);
    canvas.dataset.shaderPulse = String(stats.uPulse);
    canvas.dataset.shaderMode = String(stats.uHeroMode);
    canvas.dataset.shaderFrames = String(stats.frameCount);
    canvas.dataset.shaderPaused = String(stats.paused);
  }
}

export interface UseRibbonShaderResult {
  isFallback: boolean;
}

export function useRibbonShader(
  canvasRef: React.RefObject<HTMLCanvasElement | null>,
  targets: Partial<RibbonUniformTargets> = {},
): UseRibbonShaderResult {
  const [isFallback, setIsFallback] = useState(false);

  const targetRef = useRef<typeof DEFAULT_TARGETS>({
    ...DEFAULT_TARGETS,
    ...targets,
  });

  const pulseStateRef = useRef({
    lastTrigger: targets.pulseTrigger ?? 0,
    active: false,
    progress: 0,
  });

  const pointerRefObj = useRef<React.RefObject<{ x: number; y: number }> | undefined>(
    targets.pointerRef,
  );
  pointerRefObj.current = targets.pointerRef;

  useEffect(() => {
    const nextTrigger = targets.pulseTrigger ?? 0;
    if (nextTrigger !== pulseStateRef.current.lastTrigger) {
      pulseStateRef.current.lastTrigger = nextTrigger;
      if (nextTrigger > 0) {
        pulseStateRef.current.active = true;
        pulseStateRef.current.progress = 0;
      }
    }

    targetRef.current = {
      state: targets.state,
      pointerX: targets.pointerX ?? DEFAULT_TARGETS.pointerX,
      pointerY: targets.pointerY ?? DEFAULT_TARGETS.pointerY,
      energy: targets.energy ?? DEFAULT_TARGETS.energy,
      trafficIntensity: targets.trafficIntensity ?? DEFAULT_TARGETS.trafficIntensity,
      pulse: targets.pulse ?? DEFAULT_TARGETS.pulse,
      pulseTrigger: nextTrigger,
      heroMode: targets.heroMode ?? DEFAULT_TARGETS.heroMode,
      tintColor: targets.tintColor ?? DEFAULT_TARGETS.tintColor,
      tintStrength: targets.tintStrength ?? DEFAULT_TARGETS.tintStrength,
      brightness: targets.brightness ?? DEFAULT_TARGETS.brightness,
      speed: targets.speed ?? DEFAULT_TARGETS.speed,
      bgColor: targets.bgColor ?? DEFAULT_TARGETS.bgColor,
      isLight: targets.isLight ?? DEFAULT_TARGETS.isLight,
      transparent: targets.transparent ?? DEFAULT_TARGETS.transparent,
    };
  }, [
    targets.state,
    targets.pointerX,
    targets.pointerY,
    targets.energy,
    targets.trafficIntensity,
    targets.pulse,
    targets.pulseTrigger,
    targets.heroMode,
    targets.tintColor,
    targets.tintStrength,
    targets.brightness,
    targets.speed,
    targets.bgColor,
    targets.isLight,
    targets.transparent,
  ]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const gl = canvas.getContext('webgl2', {
      alpha: true,
      antialias: false,
      depth: true,
      stencil: false,
      // Critical on Intel + NVIDIA hybrid laptops: render on the display iGPU
      // instead of copying transparent frames from dGPU over PCIe every frame!
      powerPreference: 'low-power',
      preserveDrawingBuffer: false,
    });

    if (!gl) {
      setIsFallback(true);
      writeStats({
        backend: 'fallback',
        fps: 0,
        uState: 0,
        uEnergy: 0,
        uPulse: 0,
        uTrafficIntensity: 0,
        uHeroMode: targetRef.current.heroMode,
        paused: true,
        frameCount: 0,
      });
      return;
    }

    interface Uniforms {
      uTime: WebGLUniformLocation | null;
      uResolution: WebGLUniformLocation | null;
      uPointer: WebGLUniformLocation | null;
      uState: WebGLUniformLocation | null;
      uEnergy: WebGLUniformLocation | null;
      uTrafficIntensity: WebGLUniformLocation | null;
      uPulse: WebGLUniformLocation | null;
      uPass: WebGLUniformLocation | null;
      uHeroMode: WebGLUniformLocation | null;
      uTintColor: WebGLUniformLocation | null;
      uTintStrength: WebGLUniformLocation | null;
      uBrightness: WebGLUniformLocation | null;
      uBgColor: WebGLUniformLocation | null;
      uIsLight: WebGLUniformLocation | null;
    }

    let program: WebGLProgram | null = null;
    let mesh: RibbonMesh | null = null;
    let uniforms: Uniforms = {
      uTime: null,
      uResolution: null,
      uPointer: null,
      uState: null,
      uEnergy: null,
      uTrafficIntensity: null,
      uPulse: null,
      uPass: null,
      uHeroMode: null,
      uTintColor: null,
      uTintStrength: null,
      uBrightness: null,
      uBgColor: null,
      uIsLight: null,
    };

    const cleanupGpu = () => {
      if (mesh) {
        gl.deleteVertexArray(mesh.vao);
        gl.deleteBuffer(mesh.vbo);
        gl.deleteBuffer(mesh.ibo);
        mesh = null;
      }
      if (program) {
        gl.deleteProgram(program);
        program = null;
      }
    };

    const initGpu = (): boolean => {
      try {
        cleanupGpu();
        program = linkProgram(gl, vertSource, fragSource);
        mesh = buildClosedLenticularMesh(gl);

        uniforms = {
          uTime: gl.getUniformLocation(program, 'uTime'),
          uResolution: gl.getUniformLocation(program, 'uResolution'),
          uPointer: gl.getUniformLocation(program, 'uPointer'),
          uState: gl.getUniformLocation(program, 'uState'),
          uEnergy: gl.getUniformLocation(program, 'uEnergy'),
          uTrafficIntensity: gl.getUniformLocation(program, 'uTrafficIntensity'),
          uPulse: gl.getUniformLocation(program, 'uPulse'),
          uPass: gl.getUniformLocation(program, 'uPass'),
          uHeroMode: gl.getUniformLocation(program, 'uHeroMode'),
          uTintColor: gl.getUniformLocation(program, 'uTintColor'),
          uTintStrength: gl.getUniformLocation(program, 'uTintStrength'),
          uBrightness: gl.getUniformLocation(program, 'uBrightness'),
          uBgColor: gl.getUniformLocation(program, 'uBgColor'),
          uIsLight: gl.getUniformLocation(program, 'uIsLight'),
        };

        gl.enable(gl.CULL_FACE);
        gl.enable(gl.BLEND);
        return true;
      } catch (err) {
        console.error('[Aether] Ribbon shader failed to initialize:', err);
        cleanupGpu();
        return false;
      }
    };

    if (!initGpu()) {
      setIsFallback(true);
      writeStats({
        backend: 'fallback',
        fps: 0,
        uState: 0,
        uEnergy: 0,
        uPulse: 0,
        uTrafficIntensity: 0,
        uHeroMode: targetRef.current.heroMode,
        paused: true,
        frameCount: 0,
      });
      return;
    }

    setIsFallback(false);

    const resize = () => {
      const dpr = Math.min(window.devicePixelRatio || 1, 1.25);
      const width = Math.max(1, Math.floor(canvas.clientWidth * dpr));
      const height = Math.max(1, Math.floor(canvas.clientHeight * dpr));
      if (canvas.width !== width || canvas.height !== height) {
        canvas.width = width;
        canvas.height = height;
      }
      gl.viewport(0, 0, width, height);
    };

    const resizeObserver = new ResizeObserver(resize);
    resizeObserver.observe(canvas);
    resize();

    const reducedMotionMq = window.matchMedia('(prefers-reduced-motion: reduce)');
    let prefersReducedMotion = reducedMotionMq.matches;
    const handleMotionChange = (e: MediaQueryListEvent) => {
      prefersReducedMotion = e.matches;
    };
    reducedMotionMq.addEventListener('change', handleMotionChange);

    const initial = resolveStateTargets(targetRef.current);
    const current = {
      pointerX: targetRef.current.pointerX * 2 - 1,
      pointerY: targetRef.current.pointerY * 2 - 1,
      state: initial.stateValue,
      energy: initial.energyValue,
      traffic: targetRef.current.trafficIntensity,
      speed: initial.flowSpeed * targetRef.current.speed,
      pulse: 0,
      tintR: targetRef.current.tintColor[0],
      tintG: targetRef.current.tintColor[1],
      tintB: targetRef.current.tintColor[2],
      tintStrength: targetRef.current.tintStrength,
      brightness: targetRef.current.brightness,
      bgR: targetRef.current.bgColor[0],
      bgG: targetRef.current.bgColor[1],
      bgB: targetRef.current.bgColor[2],
      isLight: targetRef.current.isLight ? 1.0 : 0.0,
    };

    let elapsed = 0;
    let lastTimestamp = performance.now();
    let lastRenderTimestamp = 0;
    let rafId: number | null = null;
    let disposed = false;
    let contextLost = false;
    let frameCount = 0;

    let fpsAccumTime = 0;
    let fpsFrames = 0;
    let measuredFps = 0;

    const render = (now: number) => {
      if (disposed || document.hidden || contextLost || !program || !mesh) {
        rafId = null;
        return;
      }

      const t = targetRef.current;
      // Adaptive frame pacing:
      // - active focused connected: 60 FPS cap (prevents wasteful 144-240Hz GPU spin)
      // - disconnected calm drift: 30 FPS
      // - unfocused window in background: 20 FPS
      const targetIntervalMs = !document.hasFocus()
        ? 50
        : t.state === 'connected' || t.state === 'connecting' || pulseStateRef.current.active
          ? 16
          : 33;

      if (lastRenderTimestamp > 0 && now - lastRenderTimestamp < targetIntervalMs) {
        rafId = window.requestAnimationFrame(render);
        return;
      }
      lastRenderTimestamp = now;

      const rawDt = Math.max(0.0005, (now - lastTimestamp) / 1000);
      const dt = Math.min(0.05, rawDt);
      lastTimestamp = now;

      fpsAccumTime += rawDt;
      fpsFrames += 1;
      if (fpsAccumTime >= 0.6) {
        measuredFps = Math.round(fpsFrames / fpsAccumTime);
        fpsAccumTime = 0;
        fpsFrames = 0;
      }

      const desired = resolveStateTargets(t);

      let pulseValue = 0;
      let pulseSpeedBoost = 0;
      if (prefersReducedMotion) {
        pulseStateRef.current.active = false;
        pulseStateRef.current.progress = 0;
        pulseValue = 0;
      } else if (pulseStateRef.current.active) {
        pulseStateRef.current.progress += dt / PULSE_DURATION_SEC;
        if (pulseStateRef.current.progress >= 1) {
          pulseStateRef.current.active = false;
          pulseStateRef.current.progress = 0;
          pulseValue = 0;
        } else {
          pulseValue = pulseStateRef.current.progress;
          pulseSpeedBoost = 0.25 * Math.sin(pulseValue * Math.PI);
        }
      } else if (t.pulse > 0.001) {
        pulseValue = Math.max(0, Math.min(1, t.pulse));
      }

      const livePtr = pointerRefObj.current?.current;
      const ptrX = livePtr ? livePtr.x : t.pointerX;
      const ptrY = livePtr ? livePtr.y : t.pointerY;
      const ptrTargetX = Math.max(-1, Math.min(1, ptrX * 2 - 1));
      const ptrTargetY = Math.max(-1, Math.min(1, ptrY * 2 - 1));
      const energyLambda = desired.energyValue > current.energy ? 1.8 : 1.2;
      const targetSpeed =
        (desired.flowSpeed + pulseSpeedBoost) *
        t.speed *
        (prefersReducedMotion ? 0.08 : 1.0);

      current.pointerX = damp(current.pointerX, ptrTargetX, 3.2, dt);
      current.pointerY = damp(current.pointerY, ptrTargetY, 3.2, dt);
      current.state = damp(current.state, desired.stateValue, 2.2, dt);
      current.energy = damp(current.energy, desired.energyValue, energyLambda, dt);
      current.traffic = damp(
        current.traffic,
        Math.max(0, Math.min(1, t.trafficIntensity)),
        1.4,
        dt,
      );
      current.speed = damp(current.speed, targetSpeed, 2.2, dt);
      current.pulse = pulseStateRef.current.active
        ? pulseValue
        : damp(current.pulse, pulseValue, 6.0, dt);

      current.tintR = damp(current.tintR, t.tintColor[0], 5.0, dt);
      current.tintG = damp(current.tintG, t.tintColor[1], 5.0, dt);
      current.tintB = damp(current.tintB, t.tintColor[2], 5.0, dt);
      current.tintStrength = damp(current.tintStrength, t.tintStrength, 5.0, dt);
      current.brightness = damp(current.brightness, t.brightness, 5.0, dt);
      current.bgR = damp(current.bgR, t.bgColor[0], 7.0, dt);
      current.bgG = damp(current.bgG, t.bgColor[1], 7.0, dt);
      current.bgB = damp(current.bgB, t.bgColor[2], 7.0, dt);
      current.isLight = damp(current.isLight, t.isLight ? 1.0 : 0.0, 9.0, dt);

      elapsed += dt * current.speed;

      const mode = Math.max(0, Math.round(t.heroMode));
      const isChrome = mode === 1;
      const isMobius = mode === 7;
      const isMultiPart = mode === 4 || mode === 8; // only Orbital Rings & Traffic Aurora need 3 parts
      const drawCount = isMultiPart ? mesh.indexCount : mesh.singleIndexCount;
      const isLightPass = current.isLight > 0.5;

      if (t.transparent) {
        gl.clearColor(0.0, 0.0, 0.0, 0.0);
      } else {
        gl.clearColor(current.bgR, current.bgG, current.bgB, 1.0);
      }
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      gl.useProgram(program);

      if (uniforms.uTime) gl.uniform1f(uniforms.uTime, elapsed);
      if (uniforms.uResolution) gl.uniform2f(uniforms.uResolution, canvas.width, canvas.height);
      if (uniforms.uPointer) gl.uniform2f(uniforms.uPointer, current.pointerX, current.pointerY);
      if (uniforms.uState) gl.uniform1f(uniforms.uState, current.state);
      if (uniforms.uEnergy) gl.uniform1f(uniforms.uEnergy, current.energy);
      if (uniforms.uTrafficIntensity) gl.uniform1f(uniforms.uTrafficIntensity, current.traffic);
      if (uniforms.uPulse) gl.uniform1f(uniforms.uPulse, current.pulse);
      if (uniforms.uHeroMode) gl.uniform1f(uniforms.uHeroMode, mode);
      if (uniforms.uTintColor) gl.uniform3f(uniforms.uTintColor, current.tintR, current.tintG, current.tintB);
      if (uniforms.uTintStrength) gl.uniform1f(uniforms.uTintStrength, current.tintStrength);
      if (uniforms.uBrightness) gl.uniform1f(uniforms.uBrightness, current.brightness);
      if (uniforms.uBgColor) gl.uniform3f(uniforms.uBgColor, current.bgR, current.bgG, current.bgB);
      if (uniforms.uIsLight) gl.uniform1f(uniforms.uIsLight, current.isLight);

      gl.bindVertexArray(mesh.vao);

      if (isLightPass) {
        gl.blendFuncSeparate(
          gl.SRC_ALPHA,
          gl.ONE_MINUS_SRC_ALPHA,
          gl.ONE,
          gl.ONE_MINUS_SRC_ALPHA,
        );
      } else {
        gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      }

      if (isChrome && !isLightPass) {
        // Liquid chrome: single depth-tested glossy metallic pass
        gl.enable(gl.DEPTH_TEST);
        gl.depthMask(true);
        gl.enable(gl.CULL_FACE);
        gl.cullFace(gl.BACK);
        if (uniforms.uPass) gl.uniform1f(uniforms.uPass, 1.0);
        gl.drawElements(gl.TRIANGLES, drawCount, gl.UNSIGNED_INT, 0);
      } else if (isMobius) {
        // Non-orientable Mobius strip: disable face culling & shade double-sided gracefully
        gl.disable(gl.DEPTH_TEST);
        gl.depthMask(false);
        gl.disable(gl.CULL_FACE);
        if (uniforms.uPass) gl.uniform1f(uniforms.uPass, 1.0);
        gl.drawElements(gl.TRIANGLES, drawCount, gl.UNSIGNED_INT, 0);
      } else {
        // Transparent blown crystal glass: 2-pass back inner wall -> front outer wall
        gl.disable(gl.DEPTH_TEST);
        gl.depthMask(false);
        gl.enable(gl.CULL_FACE);

        // Pass 1: Back inner wall (subtle refracted silhouette)
        gl.cullFace(gl.FRONT);
        if (uniforms.uPass) gl.uniform1f(uniforms.uPass, 0.0);
        gl.drawElements(gl.TRIANGLES, drawCount, gl.UNSIGNED_INT, 0);

        // Pass 2: Front outer wall (sharp Fresnel + studio softbox strips)
        gl.cullFace(gl.BACK);
        if (uniforms.uPass) gl.uniform1f(uniforms.uPass, 1.0);
        gl.drawElements(gl.TRIANGLES, drawCount, gl.UNSIGNED_INT, 0);
      }

      gl.bindVertexArray(null);

      frameCount += 1;
      if (frameCount === 1 || frameCount % 30 === 0) {
        writeStats(
          {
            backend: 'webgl2',
            fps: measuredFps,
            uState: Number(current.state.toFixed(3)),
            uEnergy: Number(current.energy.toFixed(3)),
            uPulse: Number(current.pulse.toFixed(3)),
            uTrafficIntensity: Number(current.traffic.toFixed(3)),
            uHeroMode: mode,
            paused: false,
            frameCount,
          },
          null,
        );
      }

      rafId = window.requestAnimationFrame(render);
    };

    const startLoop = () => {
      if (rafId !== null || disposed || document.hidden || contextLost) return;
      lastTimestamp = performance.now();
      rafId = window.requestAnimationFrame(render);
    };

    const stopLoop = () => {
      if (rafId !== null) {
        window.cancelAnimationFrame(rafId);
        rafId = null;
      }
      writeStats({
        backend: 'webgl2',
        fps: 0,
        uState: Number(current.state.toFixed(3)),
        uEnergy: Number(current.energy.toFixed(3)),
        uPulse: Number(current.pulse.toFixed(3)),
        uTrafficIntensity: Number(current.traffic.toFixed(3)),
        uHeroMode: Math.max(0, Math.round(targetRef.current.heroMode)),
        paused: true,
        frameCount,
      });
    };

    const handleVisibilityChange = () => {
      if (document.hidden) {
        stopLoop();
      } else {
        startLoop();
      }
    };

    const handleContextLost = (e: Event) => {
      e.preventDefault();
      contextLost = true;
      stopLoop();
    };

    const handleContextRestored = () => {
      contextLost = false;
      if (initGpu()) {
        resize();
        startLoop();
      } else {
        setIsFallback(true);
      }
    };

    document.addEventListener('visibilitychange', handleVisibilityChange);
    canvas.addEventListener('webglcontextlost', handleContextLost, false);
    canvas.addEventListener('webglcontextrestored', handleContextRestored, false);
    startLoop();

    return () => {
      disposed = true;
      stopLoop();
      document.removeEventListener('visibilitychange', handleVisibilityChange);
      canvas.removeEventListener('webglcontextlost', handleContextLost);
      canvas.removeEventListener('webglcontextrestored', handleContextRestored);
      reducedMotionMq.removeEventListener('change', handleMotionChange);
      resizeObserver.disconnect();
      cleanupGpu();
    };
  }, [canvasRef]);

  return { isFallback };
}
