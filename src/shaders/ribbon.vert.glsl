#version 300 es
precision highp float;

// Closed 3D lenticular cross-section mesh:
// u in [0, 1] lengthwise (or around closed loop for knot / rings / mobius / polar for lens)
// v in [0, 1] mapped to angle in [0, 2*PI]
// aPart in {0.0, 1.0, 2.0} (multi-part used by orbital rings & traffic aurora)
layout(location = 0) in vec2 aUV;
layout(location = 1) in float aPart;

uniform float uTime;
uniform vec2 uResolution;
uniform vec2 uPointer;           // [-1, 1]
uniform float uState;            // 0.0 disconnected, 1.0 connecting, 2.0 connected
uniform float uEnergy;           // [0.0, 1.0]
uniform float uTrafficIntensity; // [0.0, 1.0]
uniform float uPulse;            // [0.0, 1.0] shockwave from Connect Orb
uniform float uHeroMode;         // 0=glass, 1=chrome, 2=prism, 3=knot, 4=rings, 5=horizon, 6=lens, 7=mobius, 8=aurora

out vec2 vUV;
out float vAngle;
out float vPart;
out vec3 vWorldPos;
out vec3 vTangent;
out vec3 vNormal;
out vec3 vViewDir;
out float vPulseWave;
out float vCurvature;
out float vDepth;
out vec2 vClipUV;

const float PI = 3.14159265359;
const float TAU = 6.28318530718;
const float REF_ASPECT = 380.0 / 580.0;

// ── Lightweight smooth 3D value noise for organic liquid motion ──
float hash31(vec3 p) {
  p = fract(p * 0.1031);
  p += dot(p, p.zyx + 31.32);
  return fract((p.x + p.y) * p.z);
}

float vnoise(vec3 p) {
  vec3 i = floor(p);
  vec3 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);

  float n000 = hash31(i + vec3(0.0, 0.0, 0.0));
  float n100 = hash31(i + vec3(1.0, 0.0, 0.0));
  float n010 = hash31(i + vec3(0.0, 1.0, 0.0));
  float n110 = hash31(i + vec3(1.0, 1.0, 0.0));
  float n001 = hash31(i + vec3(0.0, 0.0, 1.0));
  float n101 = hash31(i + vec3(1.0, 0.0, 1.0));
  float n011 = hash31(i + vec3(0.0, 1.0, 1.0));
  float n111 = hash31(i + vec3(1.0, 1.0, 1.0));

  float nx00 = mix(n000, n100, f.x);
  float nx10 = mix(n010, n110, f.x);
  float nx01 = mix(n001, n101, f.x);
  float nx11 = mix(n011, n111, f.x);
  return mix(mix(nx00, nx10, f.y), mix(nx01, nx11, f.y), f.z);
}

vec3 curlDrift(vec3 p) {
  float e = 0.08;
  return vec3(
    vnoise(p + vec3(0.0, e, 0.0)) - vnoise(p - vec3(0.0, e, 0.0)),
    vnoise(p + vec3(0.0, 0.0, e)) - vnoise(p - vec3(0.0, 0.0, e)),
    vnoise(p + vec3(e, 0.0, 0.0)) - vnoise(p - vec3(e, 0.0, 0.0))
  ) * 0.5;
}

mat3 rotX(float a) {
  float c = cos(a);
  float s = sin(a);
  return mat3(1.0, 0.0, 0.0, 0.0, c, -s, 0.0, s, c);
}

mat3 rotY(float a) {
  float c = cos(a);
  float s = sin(a);
  return mat3(c, 0.0, s, 0.0, 1.0, 0.0, -s, 0.0, c);
}

mat3 rotZ(float a) {
  float c = cos(a);
  float s = sin(a);
  return mat3(c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0);
}

// ── Lush sweeping blown-glass S-ribbon (mathematically proven fold-free: min dot > 0.83) ──
vec3 ribbonBaseSpine(float u) {
  float x = -1.36 + 2.72 * u + 0.18 * sin(u * PI * 2.0 + 0.35);
  float y = 0.02 + 0.96 * u + 0.29 * sin(u * PI * 2.15 - 0.12);
  float z = 0.20 * sin(u * PI * 2.60 + 0.45);
  return vec3(x, y, z);
}

float computePulseWave(vec2 xyNorm) {
  if (uPulse <= 0.001) return 0.0;
  vec2 orbCenter = vec2(0.0, -0.44);
  vec2 delta = vec2((xyNorm.x - orbCenter.x) * REF_ASPECT, xyNorm.y - orbCenter.y);
  float dist = length(delta);
  float radius = uPulse * 1.52;
  float d = (dist - radius) * 5.6;
  float ring = exp(-d * d);
  float env = smoothstep(0.0, 0.08, uPulse) * pow(max(1.0 - uPulse, 1e-4), 1.3);
  return ring * env;
}

vec3 evalSpine(float u, float part, float mode, float time) {
  float energy = clamp(uEnergy, 0.0, 1.0);
  float traffic = clamp(uTrafficIntensity, 0.0, 1.0);
  vec2 ptr = clamp(uPointer, -1.0, 1.0);
  float stateAmp = mix(0.65, 1.0, energy);

  // Mode 3: Iconic 3D Blown-Glass Trefoil Knot
  if (abs(mode - 3.0) < 0.5) {
    float t = u * TAU;
    vec3 k = vec3(
      sin(t) + 2.0 * sin(2.0 * t),
      cos(t) - 2.0 * cos(2.0 * t),
      -sin(3.0 * t)
    ) * 0.145;

    float breathe = 1.0 + 0.024 * sin(time * 0.7) + 0.018 * traffic * sin(time * 1.5);
    mat3 m = rotY(sin(time * 0.24) * 0.34 + ptr.x * 0.40)
           * rotX(0.18 + cos(time * 0.19) * 0.16 - ptr.y * 0.32)
           * rotZ(time * 0.09);
    return m * (k * breathe) + vec3(0.0, 0.34, 0.0);
  }

  // Mode 4: Concentric Optical Gyroscope Rings
  if (abs(mode - 4.0) < 0.5) {
    float t = u * TAU;
    float r = part < 0.5 ? 0.44 : (part < 1.5 ? 0.33 : 0.22);
    vec3 ring = vec3(cos(t) * r, sin(t) * r, 0.0);

    float ax = part < 0.5 ? (1.02 + 0.16 * sin(time * 0.26)) : (part < 1.5 ? (0.48 + time * 0.16) : (-0.72 + time * 0.22));
    float ay = part < 0.5 ? (time * 0.12) : (part < 1.5 ? (-0.36 + 0.18 * cos(time * 0.20)) : (time * -0.24));
    float az = part < 0.5 ? (0.35) : (part < 1.5 ? (-0.52) : (0.18 + time * 0.10));

    mat3 m = rotY(ay + ptr.x * 0.30) * rotX(ax - ptr.y * 0.24) * rotZ(az);
    return m * ring + vec3(0.0, 0.33, 0.0);
  }

  // Mode 5: Tranquil Glass Horizon Wave
  if (abs(mode - 5.0) < 0.5) {
    float x = mix(-1.46, 1.46, u);
    float y = 0.32
      + 0.15 * sin(u * PI * 2.0 - time * 0.48)
      + 0.05 * cos(u * PI * 4.0 + time * 0.32) * stateAmp;
    float z = 0.18 * cos(u * PI * 2.0 - time * 0.42)
      + 0.05 * sin(u * PI * 3.0 + time * 0.26);
    y += ptr.y * 0.045 * sin(u * PI);
    x += ptr.x * 0.05;
    return vec3(x * REF_ASPECT, y, z);
  }

  // Mode 7: Seamless Mobius Glass Ribbon (circular spine, unclamped analytic u)
  if (abs(mode - 7.0) < 0.5) {
    float t = u * TAU;
    float r = 0.33 + 0.014 * sin(time * 0.65) + 0.016 * traffic * sin(t * 2.0 - time * 1.4);
    vec3 ring = vec3(cos(t) * r, sin(t) * r, 0.055 * sin(t * 2.0 + time * 0.30));

    mat3 m = rotY(sin(time * 0.23) * 0.36 + ptr.x * 0.42)
           * rotX(0.62 + cos(time * 0.18) * 0.18 - ptr.y * 0.32)
           * rotZ(time * 0.11);
    return m * ring + vec3(0.0, 0.34, 0.0);
  }

  // Mode 8: Traffic Aurora (3 concentric sweeping glass arcs)
  if (abs(mode - 8.0) < 0.5) {
    float baseR = part < 0.5 ? 0.52 : (part < 1.5 ? 0.39 : 0.26);
    float rExpand = traffic * (part < 0.5 ? 0.090 : (part < 1.5 ? 0.068 : 0.048));
    float waveAmp = (0.018 + 0.045 * traffic) * stateAmp;
    float phase = u * PI * 3.0 - time * (0.62 + 0.58 * traffic) + part * 1.45;
    float r = baseR + rExpand + waveAmp * sin(phase);

    float span = (part < 0.5 ? 2.24 : (part < 1.5 ? 1.98 : 1.72)) + 0.18 * traffic;
    float theta = PI * 0.5 + (u - 0.5) * span;

    vec3 arc = vec3(
      cos(theta) * r,
      sin(theta) * r - 0.06,
      (0.055 + 0.055 * traffic) * sin(u * PI * 2.0 + time * 0.48 + part * 1.15)
        + (part - 1.0) * 0.075
    );

    float breatheY = 0.020 * sin(time * 0.55 + part * 0.9);
    mat3 m = rotY(sin(time * 0.19) * 0.22 + ptr.x * 0.26)
           * rotX(0.20 + cos(time * 0.15) * 0.12 - ptr.y * 0.20);
    return m * arc + vec3(0.0, 0.10 + breatheY, 0.0);
  }

  // Modes 0, 1, 2: Hero Diagonal Blown-Glass Ribbon
  vec3 sp = ribbonBaseSpine(u);
  float connectingMask = 1.0 - min(abs(uState - 1.0), 1.0);
  float speedBoost = 1.0 + 0.18 * traffic + 0.24 * connectingMask;

  vec3 noiseCoord = vec3(u * 1.35 + time * 0.12 * speedBoost, 0.5 + time * 0.06, u * 0.9 - time * 0.08);
  vec3 drift = curlDrift(noiseCoord) * (0.048 * stateAmp);
  drift.y += sin(u * 4.0 - time * 0.52 * speedBoost) * 0.032 * stateAmp;
  drift.z += cos(u * 3.6 - time * 0.40 * speedBoost) * 0.042 * stateAmp;

  sp += drift;

  vec2 spToPtr = vec2((sp.x - ptr.x) * REF_ASPECT, sp.y - ptr.y);
  float ptrDist = length(spToPtr);
  float ptrInfluence = exp(-ptrDist * ptrDist * 3.2);
  sp.x += ptr.x * 0.045;
  sp.y += ptr.y * 0.040 + ptrInfluence * 0.032 * sin(ptrDist * 7.0 - time * 2.0) * length(ptr);
  sp.z += ptrInfluence * 0.070;

  float pw = computePulseWave(sp.xy);
  sp.y += pw * 0.032;
  sp.z += pw * 0.080;

  return vec3(sp.x * REF_ASPECT, sp.y, sp.z);
}

// Mode 6: Floating Biconvex Optical Glass Lens (smooth polar-spherical surface)
vec3 evalLensSurface(float u, float angle, float time, out float outPw) {
  float traffic = clamp(uTrafficIntensity, 0.0, 1.0);
  vec2 ptr = clamp(uPointer, -1.0, 1.0);

  // Keep theta infinitesimally away from poles so cross(dU, dA) is always non-zero & outward
  float theta = mix(0.003, PI - 0.003, clamp(u, 0.0, 1.0));
  float s = sin(theta);
  float c = cos(theta);

  float breathe = 1.0 + 0.032 * sin(time * 0.68) + 0.022 * traffic * sin(time * 1.45);
  float pw = computePulseWave(vec2(0.0, 0.34));
  outPw = pw;

  float radius = 0.365 * breathe * (1.0 + pw * 0.09);
  // Crisp biconvex optical profile with gently curved faces and beveled rim
  float thick = 0.112 * (1.0 + 0.06 * sin(time * 0.92)) * (1.0 + pw * 0.14);

  // Slight organic liquid shimmer along rim driven by traffic & time
  float rimRipple = 1.0 + (0.008 + 0.012 * traffic) * s * sin(angle * 3.0 + time * 0.9) * sin(time * 0.6);

  float rXY = radius * s * (0.96 + 0.04 * s * s) * rimRipple;
  float zLocal = thick * c * (1.36 - 0.36 * c * c);

  vec3 local = vec3(rXY * cos(angle), rXY * sin(angle), zLocal);

  // Gentle sculptural tilt floating toward viewer
  mat3 m = rotY(sin(time * 0.25) * 0.38 + ptr.x * 0.44)
         * rotX(0.22 + cos(time * 0.20) * 0.20 - ptr.y * 0.34)
         * rotZ(sin(time * 0.14) * 0.12);

  return m * local + vec3(0.0, 0.34 + 0.014 * sin(time * 0.55), 0.0);
}

vec3 evalSurface(float u, float angle, float part, float mode, float time, out float outPw) {
  if (abs(mode - 6.0) < 0.5) {
    return evalLensSurface(u, angle, time, outPw);
  }

  bool isClosedLoop = (abs(mode - 3.0) < 0.5) || (abs(mode - 4.0) < 0.5);
  bool isMobius = abs(mode - 7.0) < 0.5;
  bool isAurora = abs(mode - 8.0) < 0.5;

  float eps = 0.004;
  // Mobius uses unclamped analytic u so finite diffs across u=0 / u=1 never jump to the flipped edge
  float uPrev = isMobius ? (u - eps) : (isClosedLoop ? fract(u - eps + 1.0) : max(u - eps, 0.0));
  float uNext = isMobius ? (u + eps) : (isClosedLoop ? fract(u + eps) : min(u + eps, 1.0));

  vec3 c = evalSpine(u, part, mode, time);
  vec3 cPrev = evalSpine(uPrev, part, mode, time);
  vec3 cNext = evalSpine(uNext, part, mode, time);
  vec3 T = normalize(cNext - cPrev);

  vec3 refUp;
  if (abs(mode - 3.0) < 0.5 || isMobius) {
    vec3 radial = c - vec3(0.0, 0.34, 0.0);
    refUp = length(radial) > 1e-4 ? normalize(radial) : vec3(0.0, 0.0, 1.0);
  } else if (abs(mode - 4.0) < 0.5) {
    vec3 radial = c - vec3(0.0, 0.33, 0.0);
    refUp = length(radial) > 1e-4 ? normalize(radial) : vec3(0.0, 0.0, 1.0);
  } else {
    refUp = vec3(0.0, 0.0, 1.0);
  }

  vec3 baseB = normalize(cross(T, refUp));
  vec3 baseN = normalize(cross(baseB, T));

  float pw = computePulseWave(vec2(c.x / REF_ASPECT, c.y));
  outPw = pw;

  float traffic = clamp(uTrafficIntensity, 0.0, 1.0);
  float connectingMask = 1.0 - min(abs(uState - 1.0), 1.0);
  float halfWidth;
  float halfThick;
  float twist;
  float cup = 0.0;

  if (abs(mode - 3.0) < 0.5) {
    halfWidth = 0.082 * (1.0 + pw * 0.08);
    halfThick = 0.017;
    twist = 0.55 + sin(u * TAU * 3.0) * 0.22 + sin(time * 0.35) * 0.12;
  } else if (abs(mode - 4.0) < 0.5) {
    halfWidth = (part < 0.5 ? 0.032 : (part < 1.5 ? 0.025 : 0.018)) * (1.0 + pw * 0.10);
    halfThick = part < 0.5 ? 0.010 : 0.008;
    twist = part * 0.7 + sin(u * TAU * 2.0 + time * 0.25) * 0.25;
  } else if (abs(mode - 5.0) < 0.5) {
    float taper = 0.65 + 0.35 * sin(u * PI);
    halfWidth = 0.155 * taper * (1.0 + pw * 0.10);
    halfThick = 0.024 * taper;
    twist = 0.32 + u * 3.2 + sin(u * 4.2 - time * 0.28) * 0.45 + time * 0.08;
  } else if (isMobius) {
    // True single half-twist (PI radians over u in [0, 1]) -> seamless closed Mobius band
    float breath = 1.0 + 0.04 * sin(time * 0.62) + 0.03 * traffic;
    halfWidth = 0.095 * breath * (1.0 + pw * 0.09);
    halfThick = 0.0145;
    twist = u * PI + 0.35 + sin(time * 0.24) * 0.14;
  } else if (isAurora) {
    // 3 concentric sweeping aurora arcs tapering smoothly into glowing glass tips
    float taper = pow(max(sin(u * PI), 1e-4), 0.48);
    float partWidth = part < 0.5 ? 0.068 : (part < 1.5 ? 0.056 : 0.044);
    halfWidth = partWidth * taper * (1.0 + 0.28 * traffic + pw * 0.12);
    halfThick = (part < 0.5 ? 0.015 : (part < 1.5 ? 0.013 : 0.011)) * taper;
    twist = 0.28 + (u - 0.5) * 1.15 + 0.22 * sin(u * PI * 2.0 - time * 0.38 + part * 1.2);
  } else {
    float waist = 0.80 + 0.20 * sin(u * TAU * 1.15 - 0.45) + 0.04 * cos(u * 5.0 + time * 0.24);
    float breath = 1.0 + 0.03 * sin(time * 0.62 + u * 3.4);
    halfWidth = 0.162 * waist * breath * (1.0 + pw * 0.10);
    halfThick = 0.026 * waist;
    twist =
      0.42
      + u * 4.20
      + sin(u * 3.1 - time * 0.24) * 0.38
      + time * (0.08 + 0.05 * connectingMask)
      + uPointer.x * 0.16 * sin(u * PI)
      + pw * 0.28;
  }

  float ct = cos(twist);
  float st = sin(twist);
  vec3 B = normalize(baseB * ct + baseN * st);
  vec3 N = normalize(-baseB * st + baseN * ct);

  float ca = cos(angle);
  float sa = sin(angle);
  float localB = ca * halfWidth;
  float lensProfile = sa * pow(max(1.0 - 0.28 * ca * ca, 0.0), 0.35);
  float localN = lensProfile * halfThick + (ca * ca - 0.42) * cup;

  return c + B * localB + N * localN;
}

void main() {
  float mode = uHeroMode;
  bool usesMultiPart = (abs(mode - 4.0) < 0.5) || (abs(mode - 8.0) < 0.5);

  if (!usesMultiPart && aPart > 0.5) {
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
    vUV = aUV;
    vAngle = 0.0;
    vPart = aPart;
    vWorldPos = vec3(0.0);
    vTangent = vec3(1.0, 0.0, 0.0);
    vNormal = vec3(0.0, 0.0, 1.0);
    vViewDir = vec3(0.0, 0.0, 1.0);
    vPulseWave = 0.0;
    vCurvature = 0.0;
    vDepth = 0.0;
    vClipUV = vec2(2.0);
    return;
  }

  float angle = aUV.y * TAU;
  bool isClosedLoop = (abs(mode - 3.0) < 0.5) || (abs(mode - 4.0) < 0.5);
  bool isMobius = abs(mode - 7.0) < 0.5;

  float du = 0.004;
  float da = 0.025;
  float u1 = isMobius ? (aUV.x + du) : (isClosedLoop ? fract(aUV.x + du) : min(aUV.x + du, 1.0));
  float u0 = isMobius ? (aUV.x - du) : (isClosedLoop ? fract(aUV.x - du + 1.0) : max(aUV.x - du, 0.0));

  float pwC = 0.0, pwU1 = 0.0, pwU0 = 0.0, pwA1 = 0.0, pwA0 = 0.0;
  vec3 pos = evalSurface(aUV.x, angle, aPart, mode, uTime, pwC);
  vec3 posU1 = evalSurface(u1, angle, aPart, mode, uTime, pwU1);
  vec3 posU0 = evalSurface(u0, angle, aPart, mode, uTime, pwU0);
  vec3 posA1 = evalSurface(aUV.x, angle + da, aPart, mode, uTime, pwA1);
  vec3 posA0 = evalSurface(aUV.x, angle - da, aPart, mode, uTime, pwA0);

  vec3 rawU = posU1 - posU0;
  vec3 rawA = posA1 - posA0;
  vec3 dU = normalize(length(rawU) > 1e-5 ? rawU : vec3(1.0, 0.0, 0.0));
  vec3 dA = normalize(length(rawA) > 1e-5 ? rawA : vec3(0.0, 1.0, 0.0));

  vec3 nRaw = cross(dU, dA);
  vec3 N = normalize(length(nRaw) > 1e-5 ? nRaw : vec3(0.0, 0.0, 1.0));

  vec3 rawFwd = posU1 - pos;
  vec3 rawBack = pos - posU0;
  vec3 tFwd = length(rawFwd) > 1e-5 ? normalize(rawFwd) : dU;
  vec3 tBack = length(rawBack) > 1e-5 ? normalize(rawBack) : dU;
  vCurvature = clamp(length(tFwd - tBack) * 14.0, 0.0, 1.0);

  vUV = aUV;
  vAngle = angle;
  vPart = aPart;
  vWorldPos = pos;
  vTangent = dU;
  vNormal = N;
  vPulseWave = pwC;

  vec3 camPos = vec3(0.0, 0.08, 2.55);
  vViewDir = normalize(camPos - pos);
  vDepth = pos.z;

  float persp = 2.55 / max(0.75, 2.55 - pos.z);
  float xMetric = pos.x * persp;
  float yMetric = (pos.y - 0.08) * persp + 0.08;

  float aspect = uResolution.x / max(uResolution.y, 1.0);
  float xDenom = mix(REF_ASPECT, max(aspect, REF_ASPECT), 0.35);
  vec2 clip = vec2(xMetric / xDenom, yMetric);

  vClipUV = clip;
  gl_Position = vec4(clip, clamp(-pos.z * 0.45, -0.95, 0.95), 1.0);
}
