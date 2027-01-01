#version 300 es
precision highp float;

in vec2 vUV;
in float vAngle;
in float vPart;
in vec3 vWorldPos;
in vec3 vTangent;
in vec3 vNormal;
in vec3 vViewDir;
in float vPulseWave;
in float vCurvature;
in float vDepth;
in vec2 vClipUV;

uniform float uTime;
uniform vec2 uResolution;
uniform vec2 uPointer;           // [-1, 1]
uniform float uState;            // 0.0 disconnected, 1.0 connecting, 2.0 connected
uniform float uEnergy;           // [0.0, 1.0]
uniform float uTrafficIntensity; // [0.0, 1.0]
uniform float uPulse;            // [0.0, 1.0]
uniform float uPass;             // 0.0 back inner wall, 1.0 front outer wall
uniform float uHeroMode;         // 0=glass, 1=chrome, 2=prism, 3=knot, 4=rings, 5=horizon, 6=lens, 7=mobius, 8=aurora
uniform vec3 uTintColor;         // normalized RGB
uniform float uTintStrength;     // [0.0, 1.0]
uniform float uBrightness;       // [0.45, 1.5]
uniform vec3 uBgColor;           // normalized RGB
uniform float uIsLight;          // 0.0 dark theme, 1.0 light theme

out vec4 fragColor;

const float PI = 3.14159265359;

// ── Anti-banding dither (±0.5/255) ──
float hash12(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}

// ── High-contrast dark-studio softbox reflection environment ──
vec3 sampleStudioEnv(vec3 R, float shift) {
  // Primary curved overhead studio softbox strip
  float b1 = dot(R, normalize(vec3(-0.34, 0.86, 0.36))) + shift * 0.05;
  float strip1 = smoothstep(0.60, 0.88, b1) * (1.0 - smoothstep(0.955, 0.995, b1));
  float core1 = pow(max(b1, 0.0), 16.0) * 1.28;

  // Razor side reflection slit
  float b2 = dot(R, normalize(vec3(0.84, 0.18, 0.42))) - shift * 0.04;
  float strip2 = smoothstep(0.70, 0.92, b2);

  // Subtle lower opposing rim bounce
  float b3 = dot(R, normalize(vec3(-0.62, -0.56, 0.44)));
  float strip3 = smoothstep(0.76, 0.94, b3) * 0.68;

  // Narrow diagonal caustic accent line inside the reflection sphere
  float diag = abs(R.x * 0.72 + R.y * 0.56 - 0.14 + shift * 0.06);
  float slit = exp(-diag * diag * 95.0) * smoothstep(-0.3, 0.65, R.z) * 0.78;

  // Delicate secondary vertical highlight ribbon for silky curved sheen
  float diag2 = abs(R.x * -0.45 + R.y * 0.82 + 0.18 - shift * 0.05);
  float slit2 = exp(-diag2 * diag2 * 130.0) * smoothstep(-0.2, 0.7, R.z) * 0.52;

  float lum = strip1 * 0.82 + core1 + strip2 * 0.95 + strip3 + slit + slit2;
  return vec3(lum);
}

void main() {
  vec3 V = normalize(vViewDir);
  vec3 N = normalize(vNormal);
  vec3 T = normalize(vTangent);

  bool isBack = uPass < 0.5;
  bool isChrome = abs(uHeroMode - 1.0) < 0.5;
  bool isPrism = abs(uHeroMode - 2.0) < 0.5;
  bool isKnotOrRing = (abs(uHeroMode - 3.0) < 0.5) || (abs(uHeroMode - 4.0) < 0.5);
  bool isLens = abs(uHeroMode - 6.0) < 0.5;
  bool isMobius = abs(uHeroMode - 7.0) < 0.5;
  bool isAurora = abs(uHeroMode - 8.0) < 0.5;

  if (isMobius) {
    // Non-orientable double-sided glass shading: face-forward normal avoids seam flips
    if (dot(N, V) < 0.0) {
      N = -N;
    }
  } else if (isBack) {
    N = -N;
  }

  float ndv = max(dot(N, V), 0.0);
  float invNdv = max(1.0 - ndv, 0.0);

  // ── Sharp blown-glass Fresnel (screen-space derivative AA at silhouettes) ──
  float ndvFw = fwidth(ndv);
  float edgeAA = smoothstep(0.0, max(ndvFw * 1.9, 0.055), ndv);
  float fresnel = pow(invNdv, isLens ? 3.2 : 3.8);
  float sharpFresnel = pow(invNdv, isLens ? 6.8 : 7.6);

  // ── Closed lenticular double-bevel rim edges (polar rim for Liquid Lens) ──
  float rimCoord = isLens ? sin(vUV.x * PI) : abs(cos(vAngle));
  float rimFw = fwidth(rimCoord);
  float rimOuter = pow(max(rimCoord, 0.0), isLens ? 11.0 : 9.5);
  float rimMidD = (rimCoord - (isLens ? 0.88 : 0.83)) * 22.0;
  float rimInner = exp(-rimMidD * rimMidD) * (isLens ? 0.62 : 0.56);
  float rimFineW = max(34.0, 1.2 / max(rimFw, 0.008));
  float rimFineD = (rimCoord - (isLens ? 0.96 : 0.94)) * min(rimFineW, 38.0);
  float rimRazor = exp(-rimFineD * rimFineD) * 0.90;

  // ── Crisp studio softbox reflections with optical chromatic split ──
  vec3 R = reflect(-V, N);
  float dispAmt = isPrism ? 1.8 : (isLens ? 1.65 : (isAurora ? 1.15 : 0.45));
  vec3 envR = sampleStudioEnv(R, 0.22 * dispAmt);
  vec3 envG = sampleStudioEnv(R, 0.0);
  vec3 envB = sampleStudioEnv(R, -0.26 * dispAmt);
  vec3 studioEnv = vec3(envR.r, envG.g, envB.b);

  // Thin-film concentric dispersion rings for Liquid Lens
  float traffic = clamp(uTrafficIntensity, 0.0, 1.0);
  float lensRings = 0.0;
  if (isLens) {
    float rDist = sin(vUV.x * PI);
    float opd = rDist * 14.0 + invNdv * 6.5 - uTime * 0.35;
    lensRings = pow(max(0.5 + 0.5 * sin(opd), 0.0), 4.0) * smoothstep(0.18, 0.92, rDist) * 0.45;
  }

  // Subtle internal caustic ribbons modulated by curvature & live traffic
  float connectingMask = 1.0 - min(abs(uState - 1.0), 1.0);
  float causticArg = isLens
    ? (vUV.x * 18.0 - uTime * (0.42 + 0.30 * traffic))
    : (isMobius
      ? (vAngle * 2.0 + vUV.x * 12.5663706 - uTime * (0.45 + 0.35 * traffic))
      : (vAngle * 2.0 + vUV.x * 16.0 - uTime * (0.45 + 0.35 * traffic) + vPart * 2.1));
  float causticWave = pow(max(sin(causticArg) * 0.5 + 0.5, 0.0), 16.0);
  float causticThin = causticWave * smoothstep(0.35, 0.95, rimCoord) * (0.28 + 0.35 * vCurvature + (isAurora ? 0.38 * traffic : 0.0));

  // ── Tight wet studio specular highlights ──
  vec2 ptr = clamp(uPointer, -1.0, 1.0);
  vec3 L1 = normalize(vec3(-0.34 + ptr.x * 0.22, 0.84 + ptr.y * 0.16, 0.54));
  vec3 L2 = normalize(vec3( 0.78 - ptr.x * 0.18, -0.26, 0.48));
  vec3 H1 = normalize(L1 + V);
  vec3 H2 = normalize(L2 + V);

  float spec1 = pow(max(dot(N, H1), 0.0), 128.0);
  float spec2 = pow(max(dot(N, H2), 0.0), 96.0);

  // Anisotropic glint streaking lengthwise along glass crest
  float tdH = dot(T, H1);
  float sinTH = sqrt(max(0.0, 1.0 - tdH * tdH));
  float aniso = pow(sinTH, 26.0) * pow(max(dot(N, H1), 0.0), 14.0) * (isLens ? 0.54 : 0.42);

  // ── State choreography ──
  float energy = clamp(uEnergy, 0.0, 1.0);
  float stateLum = mix(0.40, 1.0, smoothstep(0.10, 0.95, energy)) * uBrightness;
  if (isAurora) {
    stateLum *= (0.86 + 0.34 * traffic);
  }

  float surgePos = fract(uTime * 0.44 + vPart * 0.33);
  float surgeDist = min(abs(vUV.x - surgePos), 1.0 - abs(vUV.x - surgePos));
  float surgeBand = exp(-surgeDist * surgeDist * 58.0) * connectingMask;

  // ── Chromatic dispersion & user color tint ──
  vec3 cPearl = vec3(0.96, 0.975, 0.99);
  vec3 cIce = vec3(0.62, 0.89, 0.98);
  vec3 cViolet = vec3(0.81, 0.70, 0.99);

  float dispPhase = sin(invNdv * 4.2 + vUV.x * 6.0 + vCurvature * 2.5);
  vec3 prismPalette = mix(
    vec3(0.55, 0.88, 1.0),
    mix(vec3(0.96, 0.97, 1.0), vec3(0.84, 0.72, 1.0), 0.5 + 0.5 * sin(vUV.x * 12.0 + uTime * 0.4)),
    0.5 + 0.5 * dispPhase
  );

  // Rich pearl -> ice-cyan -> soft violet thin-film interference for Liquid Lens
  float filmShift = 0.5 + 0.5 * sin(rimCoord * 10.5 + invNdv * 5.2 - uTime * 0.28);
  vec3 lensPalette = mix(
    mix(cPearl, cIce, smoothstep(0.0, 0.62, filmShift)),
    cViolet,
    smoothstep(0.48, 1.0, filmShift) * 0.78
  );

  // Delicate per-arc aurora tint shift driven gently by traffic
  vec3 auroraPalette = vPart < 0.5
    ? mix(cPearl, cIce, 0.52 + 0.25 * traffic)
    : (vPart < 1.5
      ? mix(cIce, cViolet, 0.36 + 0.28 * sin(uTime * 0.3 + vUV.x * 4.0) * 0.5 + 0.2)
      : mix(cPearl, cViolet, 0.34 + 0.28 * traffic));

  vec3 baseDisp = isLens
    ? lensPalette
    : (isPrism
      ? prismPalette
      : (isAurora ? auroraPalette : mix(cPearl, cIce, 0.25 + 0.35 * fresnel)));
  vec3 rimColor = mix(baseDisp, uTintColor, clamp(uTintStrength, 0.0, 1.0));
  vec3 highlightColor = mix(cPearl, uTintColor, clamp(uTintStrength * 0.42, 0.0, 0.65));

  // Depth separation keeps rear loops receding gracefully
  float depthAtten = mix(0.62, 1.06, smoothstep(-0.65, 0.48, vDepth));

  // ── Clean Framing & Connect Orb Breathing Space ──
  float mask = 1.0;
  if (isKnotOrRing || isLens || isMobius) {
    float orbKeep = smoothstep(0.28, 0.48, length(vec2(vClipUV.x * 0.70, vClipUV.y + 0.44)));
    mask = orbKeep;
  } else if (isAurora) {
    float orbClear = smoothstep(0.28, 0.48, length(vec2(vClipUV.x * 0.72, vClipUV.y + 0.44)));
    float headerSoft = 1.0 - 0.22 * smoothstep(0.84, 1.0, vClipUV.y);
    float uFade = smoothstep(0.0, 0.14, vUV.x) * (1.0 - smoothstep(0.86, 1.0, vUV.x));
    mask = orbClear * headerSoft * uFade;
  } else {
    float lowerFade = smoothstep(-0.36, -0.05, vClipUV.y);
    vec2 orbDelta = vec2(vClipUV.x * 0.72, vClipUV.y + 0.44);
    float orbClear = smoothstep(0.30, 0.50, length(orbDelta));
    float headerSoft = 1.0 - 0.26 * smoothstep(0.84, 1.0, vClipUV.y);
    float uFade = abs(uHeroMode - 5.0) < 0.5
      ? smoothstep(0.0, 0.08, vUV.x) * (1.0 - smoothstep(0.92, 1.0, vUV.x))
      : smoothstep(0.0, 0.03, vUV.x) * (1.0 - smoothstep(0.97, 1.0, vUV.x));
    mask = lowerFade * orbClear * headerSoft * uFade;
  }

  // ── Compose Optical Glass vs Chrome Silk vs Light Mode ──
  vec3 col;
  float alpha;

  if (isChrome) {
    vec3 chromeBase = mix(uBgColor * 0.8 + vec3(0.025), rimColor * 0.14, 0.35 + 0.65 * fresnel);
    vec3 chromeEnv = mix(studioEnv, studioEnv * rimColor, 0.35 + 0.65 * uTintStrength);
    col = chromeBase
      + chromeEnv * (0.72 + 0.48 * fresnel) * stateLum
      + highlightColor * (spec1 * 1.45 + spec2 * 0.72 + aniso * 0.85) * stateLum
      + rimColor * (rimOuter * 0.78 + rimRazor * 0.55) * stateLum
      + rimColor * (surgeBand * 0.65 + vPulseWave * 0.85);
    col = col / (1.0 + col * 0.65);
    alpha = clamp(0.94 * mask, 0.0, 1.0);
  } else if (isMobius) {
    // Double-sided seamless transparent blown glass (single pass, no face culling)
    vec3 envColor = mix(studioEnv, studioEnv * rimColor, 0.24 + 0.76 * uTintStrength);
    vec3 glassReflect =
      envColor * (0.16 + 0.76 * fresnel) +
      rimColor * (fresnel * 0.40 + sharpFresnel * 0.62) +
      rimColor * (rimOuter * 0.88 + rimInner * 0.46 + rimRazor * 0.82) +
      highlightColor * (spec1 * 1.50 + spec2 * 0.76 + aniso * 0.88) +
      rimColor * causticThin * (0.44 + 0.28 * traffic);

    col = glassReflect * stateLum * depthAtten * 0.90;
    col += mix(cPearl, rimColor, 0.4) * (surgeBand * (0.32 + 0.60 * fresnel + 0.42 * rimOuter));
    col += mix(cPearl, rimColor, 0.3) * (vPulseWave * (0.28 + 0.68 * fresnel + 0.58 * rimOuter));
    col = col / (1.0 + col * 0.78);

    float envLum = dot(studioEnv, vec3(0.299, 0.587, 0.114));
    float specLum = clamp(spec1 * 0.72 + spec2 * 0.42 + aniso * 0.32, 0.0, 1.0);
    float rawAlpha =
      0.018 +
      fresnel * 0.32 +
      sharpFresnel * 0.26 +
      rimOuter * 0.42 +
      rimInner * 0.18 +
      rimRazor * 0.24 +
      envLum * 0.36 +
      specLum * 0.44 +
      causticThin * 0.16 +
      (surgeBand + vPulseWave) * 0.24;
    alpha = clamp(rawAlpha, 0.0, 0.76) * mask;
  } else if (isBack) {
    vec3 refracted = rimColor * (fresnel * 0.28 + rimOuter * 0.48 + rimRazor * 0.32 + causticThin * 0.38 + lensRings * 0.42)
      + studioEnv * rimColor * (0.20 + 0.35 * fresnel);
    col = refracted * 0.58 * stateLum * depthAtten;
    col += rimColor * (surgeBand * 0.22 + vPulseWave * 0.30);
    col = col / (1.0 + col * 0.90);

    float rawAlpha = 0.012 + fresnel * 0.14 + rimOuter * 0.20 + causticThin * 0.16 + lensRings * 0.14 + dot(studioEnv, vec3(0.33)) * 0.14;
    alpha = clamp(rawAlpha, 0.0, 0.28) * mask;
  } else {
    vec3 envColor = mix(studioEnv, studioEnv * rimColor, isLens ? (0.42 + 0.58 * uTintStrength) : (0.22 + 0.78 * uTintStrength));
    vec3 glassReflect =
      envColor * (0.18 + 0.82 * fresnel) * (0.95 + 0.22 * float(isPrism || isLens)) +
      rimColor * (fresnel * 0.42 + sharpFresnel * 0.68 + lensRings * 0.52) +
      rimColor * (rimOuter * 0.95 + rimInner * 0.50 + rimRazor * 0.90) +
      highlightColor * (spec1 * 1.65 + spec2 * 0.82 + aniso * 0.95) +
      rimColor * causticThin * (0.48 + 0.30 * traffic);

    col = glassReflect * stateLum * depthAtten;
    col += mix(cPearl, rimColor, 0.4) * (surgeBand * (0.35 + 0.65 * fresnel + 0.45 * rimOuter));
    col += mix(cPearl, rimColor, 0.3) * (vPulseWave * (0.30 + 0.75 * fresnel + 0.65 * rimOuter));
    col = col / (1.0 + col * 0.72);

    float envLum = dot(studioEnv, vec3(0.299, 0.587, 0.114));
    float specLum = clamp(spec1 * 0.75 + spec2 * 0.45 + aniso * 0.35, 0.0, 1.0);
    float rawAlpha =
      0.022 +
      fresnel * 0.38 +
      sharpFresnel * 0.30 +
      rimOuter * 0.48 +
      rimInner * 0.20 +
      rimRazor * 0.28 +
      envLum * 0.42 +
      specLum * 0.52 +
      causticThin * 0.18 +
      lensRings * 0.22 +
      (surgeBand + vPulseWave) * 0.28;
    alpha = clamp(rawAlpha, 0.0, 0.90) * mask;
  }

  // ── Light theme adaptation ──
  if (uIsLight > 0.5) {
    vec3 slateRim = mix(vec3(0.11, 0.14, 0.20), uTintColor * 0.55, uTintStrength);
    vec3 slateSpec = mix(vec3(0.96, 0.98, 1.0), vec3(0.75, 0.82, 0.92), 0.3);
    float lightRimWeight = clamp(fresnel * 0.65 + rimOuter * 0.85 + rimInner * 0.38 + causticThin * 0.25 + lensRings * 0.30, 0.0, 1.0);
    float lightSpecWeight = clamp((spec1 * 1.1 + spec2 * 0.55 + dot(studioEnv, vec3(0.33)) * 0.55), 0.0, 1.0);
    vec3 lightColor = mix(slateRim, slateSpec, lightSpecWeight * 0.68);
    float lightAlpha = clamp((isBack ? 0.22 : (isMobius ? 0.56 : 0.74)) * (0.04 + lightRimWeight * 0.82 + lightSpecWeight * 0.45) * stateLum * mask, 0.0, 0.82) * edgeAA;
    fragColor = vec4(lightColor, lightAlpha);
    return;
  }

  // Dark theme: premultiplied alpha output (gl.ONE, gl.ONE_MINUS_SRC_ALPHA) with smooth silhouette AA
  float dither = (hash12(gl_FragCoord.xy + fract(uTime) * 37.0) - 0.5) / 255.0;
  float finalAlpha = alpha * edgeAA;
  vec3 premul = max(col * mask * edgeAA + dither * mask * edgeAA, vec3(0.0));
  fragColor = vec4(premul, finalAlpha);
}
